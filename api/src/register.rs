// ขึ้นทะเบียนเอกสารใหม่ (Master List) จากหน้าเว็บ — เฉพาะผู้มีสิทธิ์อนุมัติ มีผลทันทีโดยไม่ต้องรออนุมัติ
//   ทะเบียนเดิมมาจาก data/manifest.json (อ่านอย่างเดียว) + แถวในตาราง doc_registry ที่เพิ่มจากหน้าเว็บ
//   ไฟล์เก็บที่ storage/register/<รหัส>/<ชื่อไฟล์> และบันทึกเป็นเวอร์ชัน 1 พร้อม Rev./วันที่บังคับใช้/ผู้อนุมัติ
use crate::eform::{self, AuthUser};
use crate::{err, now_iso, NewVersion, S};
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::atomic::{AtomicPtr, Ordering};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS doc_registry(
  code TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  type TEXT NOT NULL,
  dept TEXT NOT NULL,
  dept_name TEXT NOT NULL,
  rev TEXT NOT NULL,
  eff TEXT NOT NULL,
  file TEXT NOT NULL,
  path TEXT NOT NULL,
  ext TEXT NOT NULL,
  added_by TEXT NOT NULL,
  added_name TEXT NOT NULL,
  added_at TEXT NOT NULL,
  removed_at TEXT NOT NULL DEFAULT '');
-- เอกสารที่ผู้ดูแลระบบลบออกจากทะเบียน (ไฟล์/เวอร์ชัน/ประวัติยังเก็บไว้ — ลบแถวนี้แล้วเริ่มระบบใหม่ = กู้คืน)
CREATE TABLE IF NOT EXISTS doc_deleted(
  code TEXT PRIMARY KEY,
  name TEXT NOT NULL DEFAULT '',
  reason TEXT NOT NULL DEFAULT '',
  by_code TEXT NOT NULL DEFAULT '',
  by_name TEXT NOT NULL DEFAULT '',
  at TEXT NOT NULL);
-- เวอร์ชันที่ผู้ดูแลระบบลบทีละฉบับ: เก็บแถวเดิม (versions + การรับทราบ/คำขอแก้ไข/ลิงก์ตรวจสอบของฉบับนั้น) เป็น JSON — ไฟล์ในคลังไม่ลบ
CREATE TABLE IF NOT EXISTS version_deleted(
  id BIGSERIAL PRIMARY KEY,
  doc_code TEXT NOT NULL,
  version BIGINT NOT NULL,
  rev TEXT NOT NULL DEFAULT '',
  reason TEXT NOT NULL DEFAULT '',
  by_code TEXT NOT NULL DEFAULT '',
  by_name TEXT NOT NULL DEFAULT '',
  at TEXT NOT NULL,
  data JSONB NOT NULL DEFAULT '{}');
-- ผู้ดูแลระบบแก้ข้อมูลเวอร์ชัน (เลข Rev./วันที่บังคับใช้/แทนที่ไฟล์): เก็บแถวก่อนแก้เป็น JSON — ไฟล์เดิมยังอยู่ในคลัง
CREATE TABLE IF NOT EXISTS version_amended(
  id BIGSERIAL PRIMARY KEY,
  doc_code TEXT NOT NULL,
  version BIGINT NOT NULL,
  reason TEXT NOT NULL DEFAULT '',
  by_code TEXT NOT NULL DEFAULT '',
  by_name TEXT NOT NULL DEFAULT '',
  at TEXT NOT NULL,
  before JSONB NOT NULL DEFAULT '{}');
";

/// ค่าที่อ่านได้ตลอดโดยไม่ต้องล็อก และเปลี่ยนทั้งก้อนได้ระหว่างระบบทำงาน
/// ค่าเก่าไม่ถูกคืนหน่วยความจำ (ผู้อ่านอาจถือ reference อยู่) — เปลี่ยนเฉพาะตอนขึ้นทะเบียน/ถอนเอกสาร ซึ่งนานๆ ครั้ง
pub struct Live<T: 'static>(AtomicPtr<T>);
impl<T> Live<T> {
    pub fn new(v: T) -> Self { Self(AtomicPtr::new(Box::into_raw(Box::new(v)))) }
    fn set(&self, v: T) { self.0.store(Box::into_raw(Box::new(v)), Ordering::Release); }
}
impl<T> Deref for Live<T> {
    type Target = T;
    // ปลอดภัย: pointer มาจาก Box::into_raw และไม่เคยถูก free
    fn deref(&self) -> &T { unsafe { &*self.0.load(Ordering::Acquire) } }
}

/// กันสองคนขึ้นทะเบียนพร้อมกันแล้วรายการหนึ่งหาย (อ่าน-แก้-เขียนทะเบียนทั้งก้อน)
static WRITE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn publish(st: &S, manifest: Vec<Value>) {
    let by_code: HashMap<String, Value> = manifest.iter().filter_map(|d| d["code"].as_str().map(|c| (c.to_string(), d.clone()))).collect();
    st.by_code.set(by_code);
    st.manifest.set(manifest);
}

fn row_doc(r: &tokio_postgres::Row) -> Value {
    json!({
        "code": r.get::<_, String>(0), "name": r.get::<_, String>(1), "type": r.get::<_, String>(2),
        "dept": r.get::<_, String>(3), "deptName": r.get::<_, String>(4), "rev": r.get::<_, String>(5),
        "eff": r.get::<_, String>(6), "file": r.get::<_, String>(7), "path": r.get::<_, String>(8), "ext": r.get::<_, String>(9),
        "dup": 1, "unreg": false, "added": true, "addedBy": r.get::<_, String>(11), "addedCode": r.get::<_, String>(10), "addedAt": r.get::<_, String>(12),
    })
}
const COLS: &str = "code,name,type,dept,dept_name,rev,eff,file,path,ext,added_by,added_name,added_at";

/// ตอนเริ่มระบบ: ต่อเอกสารที่ขึ้นทะเบียนจากหน้าเว็บเข้ากับ manifest.json
pub async fn load(st: &S) {
    let Ok(c) = st.db.get().await else { return };
    let rows = c.query(&format!("SELECT {COLS} FROM doc_registry WHERE removed_at='' ORDER BY added_at"), &[]).await.unwrap_or_default();
    let deleted: std::collections::HashSet<String> = c.query("SELECT code FROM doc_deleted", &[]).await.unwrap_or_default()
        .iter().map(|r| r.get(0)).collect();
    if rows.is_empty() && deleted.is_empty() { return; }
    let mut m: Vec<Value> = st.manifest.clone();
    for r in &rows {
        let d = row_doc(r);
        if !st.by_code.contains_key(d["code"].as_str().unwrap_or("")) { m.push(d); }
    }
    m.retain(|d| !deleted.contains(d["code"].as_str().unwrap_or("")));
    publish(st, m);
    if !rows.is_empty() { println!("  📒 เอกสารที่ขึ้นทะเบียนจากหน้าเว็บ {} ฉบับ", rows.len()); }
    if !deleted.is_empty() { println!("  🗑  เอกสารที่ผู้ดูแลลบออกจากทะเบียน {} ฉบับ", deleted.len()); }
}

/// รหัสเอกสาร: ตัวอักษรอังกฤษ/ตัวเลข คั่นด้วย - อย่างน้อย 2 ส่วน เช่น SD-HR-002, WI-PD-010
fn clean_code(s: &str) -> Option<String> {
    let c = s.trim().to_ascii_uppercase();
    let parts: Vec<&str> = c.split('-').collect();
    let ok = c.len() <= 30 && parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|ch| ch.is_ascii_alphanumeric()))
        && parts[0].chars().all(|ch| ch.is_ascii_alphabetic());
    ok.then_some(c)
}

fn clean_name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && *c != '/' && *c != '\\').collect::<String>().trim().trim_start_matches('.').trim().to_string()
}

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct AddReq {
    code: String,
    name: String,
    deptName: Option<String>,
    rev: Option<String>,
    eff: Option<String>,
    filename: String,
    dataBase64: Option<String>,
    note: Option<String>,
    pin: Option<String>,
}

/// POST /api/docs/register — ขึ้นทะเบียนเอกสารใหม่ (มีผลทันที)
pub async fn add(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<AddReq>) -> Response {
    if !eform::can_approve(&u.role) { return err(StatusCode::FORBIDDEN, "ขึ้นทะเบียนเอกสารใหม่ได้เฉพาะผู้มีสิทธิ์อนุมัติ"); }
    let Some(code) = clean_code(&b.code) else { return err(StatusCode::BAD_REQUEST, "รหัสเอกสารไม่ถูกต้อง — ใช้รูปแบบเช่น SD-HR-002") };
    let name = b.name.trim().to_string();
    if name.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณาระบุชื่อเอกสาร"); }
    let filename = clean_name(&b.filename);
    let ext = filename.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if filename.is_empty() || ext.is_empty() || ext.len() > 8 || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        return err(StatusCode::BAD_REQUEST, "ชื่อไฟล์ต้องมีนามสกุล เช่น .docx .pdf");
    }
    let bytes = match crate::decode_upload_bytes(b.dataBase64) { Ok(x) => x, Err(r) => return r };
    let dept = code.split('-').nth(1).unwrap_or("").to_string();
    // ชื่อฝ่าย: ใช้ชื่อเดิมในทะเบียนถ้ามีเอกสารของฝ่ายนี้อยู่แล้ว
    let known_dept = st.manifest.iter().find(|d| d["dept"].as_str() == Some(dept.as_str())).and_then(|d| d["deptName"].as_str()).map(String::from);
    let dept_name = b.deptName.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).or(known_dept);
    let Some(dept_name) = dept_name else { return err(StatusCode::BAD_REQUEST, &format!("ยังไม่มีฝ่าย {dept} ในทะเบียน — กรุณาระบุชื่อฝ่าย")) };
    let Ok(client) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if let Err(r) = eform::verify_pin(&st, &client, &u, b.pin.as_deref().unwrap_or("")).await { return r; }
    match register_one(&st, &client, &u, &code, &name, &dept_name, b.rev.as_deref(), b.eff, &filename, &ext, &bytes, b.note).await {
        Ok((rev, eff)) => Json(json!({ "ok": true, "code": code, "rev": rev, "eff": eff })).into_response(),
        Err(r) => r,
    }
}

/// ขึ้นทะเบียนเอกสารใหม่ 1 ฉบับ (ใช้ทั้งหน้าเว็บและคำสั่ง import-docs) — ไฟล์ + doc_registry + เวอร์ชัน 1 + audit
#[allow(clippy::too_many_arguments)]
async fn register_one(st: &S, client: &deadpool_postgres::Object, u: &AuthUser, code: &str, name: &str, dept_name: &str,
    rev_in: Option<&str>, eff_in: Option<String>, filename: &str, ext: &str, bytes: &[u8], note: Option<String>) -> Result<(String, String), Response> {
    let parts: Vec<&str> = code.split('-').collect();
    let doc_type = parts[0].to_string();
    let dept = parts[1].to_string();
    let default_rev = if crate::revscan::uses_v(code) { "v1.0" } else { "Rev.00" };
    let rev = crate::revscan::to_doc_rev(code, rev_in.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(default_rev));
    let eff = eff_in.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(crate::doccontrol::today_th);
    let _guard = WRITE.lock().await;
    if st.by_code.contains_key(code) { return Err(err(StatusCode::CONFLICT, &format!("มีเอกสารรหัส {code} ในทะเบียนอยู่แล้ว — ถ้าจะออกฉบับใหม่ให้เปิดเอกสารนั้นแล้วกดแก้ไข"))); }
    // รหัสที่เคยใช้แล้วถอนออก ห้ามใช้ซ้ำ (มีประวัติเวอร์ชันค้างอยู่)
    if client.query_opt("SELECT 1 FROM versions WHERE doc_code=$1 LIMIT 1", &[&code]).await.ok().flatten().is_some() {
        return Err(err(StatusCode::CONFLICT, &format!("รหัส {code} เคยใช้ในระบบแล้ว — กรุณาใช้รหัสอื่น")));
    }
    let rel = format!("storage/register/{}/{}", code, filename);
    let abs = st.docs_root.join(&rel);
    if let Some(p) = abs.parent() { let _ = std::fs::create_dir_all(p); }
    if let Err(e) = std::fs::write(&abs, bytes) { return Err(err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไฟล์ไม่ได้: {e}"))); }
    let now = now_iso();
    let row = client.query_one(
        &format!("INSERT INTO doc_registry({COLS}) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
                  ON CONFLICT(code) DO UPDATE SET name=$2,type=$3,dept=$4,dept_name=$5,rev=$6,eff=$7,file=$8,path=$9,ext=$10,added_by=$11,added_name=$12,added_at=$13,removed_at=''
                  RETURNING {COLS}"),
        &[&code, &name, &doc_type, &dept, &dept_name, &rev, &eff, &filename, &rel, &ext, &u.emp_code, &u.name, &now],
    ).await;
    let row = match row { Ok(r) => r, Err(e) => { let _ = std::fs::remove_file(&abs); return Err(err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกทะเบียนไม่ได้: {e}"))); } };
    let note = note.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "ขึ้นทะเบียนเอกสารใหม่".into());
    let nv = NewVersion {
        code, filename, ext, source: "upload", note: &note,
        signer_code: &u.emp_code, signer_name: &u.name, signer_role: &u.position,
        rev: &rev, effective_date: &eff, change_id: 0, approved_by: &u.name, approved_at: &now,
    };
    if let Err(r) = crate::save_new_version(st, &nv, bytes, None).await {
        let _ = client.execute("DELETE FROM doc_registry WHERE code=$1", &[&code]).await;
        let _ = std::fs::remove_file(&abs);
        return Err(r);
    }
    let mut m: Vec<Value> = st.manifest.clone();
    m.push(row_doc(&row));
    publish(st, m);
    let _ = eform::audit(client, u, "doc_register", "document", code, &format!("{code} {name} {rev}")).await;
    crate::aichat::reindex_soon(st);
    Ok((rev, eff))
}

/// iso-api import-docs <โฟลเดอร์> [--dry-run] — ขึ้นทะเบียนเอกสารใหม่จากไฟล์ชื่อ "<รหัส> Rev.<เลข> <ชื่อเอกสาร>.<นามสกุล>"
///   ผลเหมือนขึ้นทะเบียนจากหน้าเว็บ (ผู้ขึ้นทะเบียน = ระบบ) · รหัสที่มีอยู่แล้ว/เคยใช้ ข้าม · วันที่บังคับใช้ = วันนี้
///   รันตอนระบบหยุด หรือรีสตาร์ต iso-api หลังรัน ให้หน้าเว็บเห็นเอกสารใหม่
pub async fn cli_import(st: &S, args: &[String]) -> i32 {
    let Some(dir) = args.first() else { eprintln!("ใช้: iso-api import-docs <โฟลเดอร์> [--dry-run]"); return 2 };
    let dry = args.iter().any(|a| a == "--dry-run");
    let Ok(client) = st.db.get().await else { eprintln!("เชื่อมต่อฐานข้อมูลไม่ได้"); return 1 };
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
    files.retain(|p| p.is_file() && !p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(true));
    files.sort();
    let sys = AuthUser { emp_code: "system".into(), name: "นำเข้าเอกสาร (ผู้ดูแลระบบ)".into(), position: "ผู้ดูแลระบบ".into(), dept: String::new(), role: "admin".into(), must_change_pin: false };
    let (mut ok, mut skip, mut bad) = (0, 0, 0);
    for f in files {
        let filename = clean_name(&f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        let Some((stem, ext)) = filename.rsplit_once('.') else { eprintln!("✖ {filename}: ไม่มีนามสกุลไฟล์"); bad += 1; continue };
        let ext = ext.to_ascii_lowercase();
        if !matches!(ext.as_str(), "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx") { eprintln!("✖ {filename}: ชนิดไฟล์ไม่รองรับ"); bad += 1; continue; }
        let (code_raw, rest) = stem.split_once(' ').unwrap_or((stem, ""));
        let Some(code) = clean_code(code_raw) else { eprintln!("✖ {filename}: ชื่อไฟล์ไม่ขึ้นต้นด้วยรหัสเอกสาร"); bad += 1; continue };
        let rest = rest.trim();
        let (rev, name) = match rest.split_once(' ') {
            Some((r, n)) if r.to_ascii_lowercase().starts_with("rev") || r.to_ascii_lowercase().starts_with('v') && r[1..].starts_with(|c: char| c.is_ascii_digit()) => (Some(r.to_string()), n.trim().to_string()),
            _ => (None, rest.to_string()),
        };
        if name.is_empty() { eprintln!("✖ {filename}: ไม่มีชื่อเอกสารในชื่อไฟล์"); bad += 1; continue; }
        if st.by_code.contains_key(&code) { println!("• ข้าม {code}: มีในทะเบียนอยู่แล้ว"); skip += 1; continue; }
        let dept = code.split('-').nth(1).unwrap_or("").to_string();
        let Some(dept_name) = st.manifest.iter().find(|d| d["dept"].as_str() == Some(dept.as_str())).and_then(|d| d["deptName"].as_str()).map(String::from) else {
            eprintln!("✖ {code}: ยังไม่มีฝ่าย {dept} ในทะเบียน"); bad += 1; continue;
        };
        let bytes = match std::fs::read(&f) { Ok(b) => b, Err(e) => { eprintln!("✖ {filename}: อ่านไฟล์ไม่ได้ ({e})"); bad += 1; continue } };
        if dry {
            let r = crate::revscan::to_doc_rev(&code, rev.as_deref().unwrap_or(if crate::revscan::uses_v(&code) { "v1.0" } else { "Rev.00" }));
            println!("• {code} {r} · {name} · {dept_name} · {filename} ({} KB)", bytes.len() / 1024); ok += 1; continue;
        }
        match register_one(st, &client, &sys, &code, &name, &dept_name, rev.as_deref(), None, &filename, &ext, &bytes, Some("ขึ้นทะเบียนเอกสารใหม่ (นำเข้าชุดไฟล์)".into())).await {
            Ok((r, e)) => { println!("✔ {code} {r} ({e}) · {name}"); ok += 1; }
            Err(_) => { eprintln!("✖ {code}: ขึ้นทะเบียนไม่ได้ (รหัสเคยใช้แล้ว หรือบันทึกไม่สำเร็จ)"); bad += 1; }
        }
    }
    println!("ขึ้นทะเบียน {ok} ฉบับ · ข้าม {skip} · ไม่สำเร็จ {bad}{}", if dry { " (ทดลอง ยังไม่บันทึก)" } else { "" });
    if bad > 0 { 1 } else { 0 }
}

#[derive(Deserialize)]
pub struct RemoveReq { reason: Option<String>, pin: Option<String> }

/// POST /api/docs/:code/versions/:v/delete — ผู้ดูแลระบบลบเวอร์ชันเดียว (เหตุผล + PIN)
///   เวอร์ชันถัดไปเลื่อนเลขลงมาแทน (ลบ Ver 1 → Ver 2 กลายเป็น Ver 1) พร้อมการรับทราบ/สำเนา/ลิงก์ตรวจสอบ/คำขอแก้ไขที่อ้างเลขเวอร์ชัน
///   ไม่ให้ลบ: เวอร์ชันเดียวที่เหลือ (ใช้ "ลบเอกสาร"), มีคำขอแก้ไขค้าง, มีสำเนาควบคุมที่ยังแจกอยู่ของฉบับนั้น
///   ข้อมูลเดิมเก็บใน version_deleted · ไฟล์ในคลังเวอร์ชันไม่ลบ · รอบแก้ไขที่เปิดค้างถูกยกเลิก
pub async fn version_delete(Path((code, v)): Path<(String, i64)>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<RemoveReq>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "ลบเวอร์ชันได้เฉพาะผู้ดูแลระบบ"); }
    let reason = b.reason.unwrap_or_default().trim().to_string();
    if reason.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณาระบุเหตุผล"); }
    let Ok(mut client) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if let Err(r) = eform::verify_pin(&st, &client, &u, b.pin.as_deref().unwrap_or("")).await { return r; }
    let _guard = WRITE.lock().await;
    if !st.by_code.contains_key(&code) { return err(StatusCode::NOT_FOUND, "ไม่พบเอกสารในทะเบียน"); }
    let (count, maxv): (i64, i64) = match client.query_one("SELECT COUNT(*), COALESCE(MAX(version),0) FROM versions WHERE doc_code=$1", &[&code]).await {
        Ok(r) => (r.get(0), r.get(1)),
        Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let Ok(Some(row)) = client.query_opt("SELECT rev FROM versions WHERE doc_code=$1 AND version=$2", &[&code, &v]).await else {
        return err(StatusCode::NOT_FOUND, "ไม่พบเวอร์ชันนี้");
    };
    let rev: Option<String> = row.get(0);
    let rev = rev.unwrap_or_default();
    if count <= 1 { return err(StatusCode::CONFLICT, "เหลือเวอร์ชันเดียว — ถ้าต้องการเอาออกทั้งหมดให้ใช้ \"ลบเอกสาร\""); }
    if let Ok(Some(r)) = client.query_opt("SELECT ref_no FROM doc_changes WHERE doc_code=$1 AND status IN ('review','approve','returned')", &[&code]).await {
        return err(StatusCode::CONFLICT, &format!("มีคำขอแก้ไข {} ค้างอยู่ — ยกเลิกคำขอก่อนจึงลบเวอร์ชันได้", r.get::<_, String>(0)));
    }
    if let Ok(r) = client.query_one("SELECT COUNT(*) FROM doc_copies WHERE doc_code=$1 AND version=$2 AND status='active'", &[&code, &v]).await {
        let n: i64 = r.get(0);
        if n > 0 { return err(StatusCode::CONFLICT, &format!("มีสำเนาควบคุมของเวอร์ชันนี้แจกอยู่ {n} ชุด — เรียกคืนสำเนาก่อนจึงลบได้")); }
    }
    let now = now_iso();
    let tx = match client.transaction().await { Ok(t) => t, Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()) };
    let res: Result<(), tokio_postgres::Error> = async {
        // เก็บข้อมูลเดิมไว้กู้
        tx.execute(
            "INSERT INTO version_deleted(doc_code,version,rev,reason,by_code,by_name,at,data) VALUES($1,$2,$3,$4,$5,$6,$7, jsonb_build_object(
               'version', (SELECT to_jsonb(x) FROM versions x WHERE doc_code=$1 AND version=$2),
               'acks', COALESCE((SELECT jsonb_agg(to_jsonb(x)) FROM doc_acks x WHERE doc_code=$1 AND version=$2), '[]'),
               'changes', COALESCE((SELECT jsonb_agg(to_jsonb(x)) FROM doc_changes x WHERE doc_code=$1 AND version=$2), '[]'),
               'verify', COALESCE((SELECT jsonb_agg(to_jsonb(x)) FROM doc_verify x WHERE doc_code=$1 AND version=$2), '[]')))",
            &[&code, &v, &rev, &reason, &u.emp_code, &u.name, &now],
        ).await?;
        for t in ["versions", "doc_acks", "doc_changes", "doc_verify"] {
            tx.execute(&format!("DELETE FROM {t} WHERE doc_code=$1 AND version=$2"), &[&code, &v]).await?;
        }
        // ลบฉบับล่าสุด → การรับทราบของฉบับก่อนหน้าที่ถูกแทนที่ระหว่างรอ กลับมารอรับทราบ
        if v == maxv {
            tx.execute("UPDATE doc_acks SET status='pending' WHERE doc_code=$1 AND status='superseded' AND version=(SELECT MAX(version) FROM versions WHERE doc_code=$1)", &[&code]).await?;
        }
        // เลื่อนเลขเวอร์ชันที่ใหม่กว่าลงมา 1 (ผ่านค่าติดลบ กันชนกับคีย์ซ้ำระหว่างอัปเดต)
        for t in ["versions", "doc_acks", "doc_copies", "doc_verify", "doc_changes"] {
            tx.execute(&format!("UPDATE {t} SET version=-version WHERE doc_code=$1 AND version>$2"), &[&code, &v]).await?;
            tx.execute(&format!("UPDATE {t} SET version=-version-1 WHERE doc_code=$1 AND version<0"), &[&code]).await?;
        }
        tx.execute("UPDATE doc_changes SET base_version=GREATEST(base_version-1,0) WHERE doc_code=$1 AND base_version>=$2", &[&code, &v]).await?;
        tx.execute("UPDATE edit_sessions SET status='cancelled' WHERE doc_code=$1 AND status='open'", &[&code]).await?;
        Ok(())
    }.await;
    if let Err(e) = res { return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("ลบเวอร์ชันไม่สำเร็จ: {e}")); }
    if let Err(e) = tx.commit().await { return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("ลบเวอร์ชันไม่สำเร็จ: {e}")); }
    let label = if rev.is_empty() { format!("Ver {v}") } else { format!("Ver {v} ({rev})") };
    let _ = eform::audit(&client, &u, "version_delete", "document", &code, &format!("{label} · {reason}")).await;
    crate::aichat::reindex_soon(&st);
    Json(json!({ "ok": true })).into_response()
}

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct AmendReq { rev: Option<String>, eff: Option<String>, reason: Option<String>, pin: Option<String>, dataBase64: Option<String>, ext: Option<String>, filename: Option<String> }

/// POST /api/docs/:code/versions/:v/amend — ผู้ดูแลระบบแก้เลข Rev. / วันที่บังคับใช้ และ (ถ้าแนบ) แทนที่ไฟล์ของเวอร์ชันนั้น (เหตุผล + PIN)
///   ไม่สร้างเวอร์ชันใหม่ · ไฟล์เดิมยังอยู่ในคลัง · ข้อมูลก่อนแก้เก็บใน version_amended · เลข Rev. ในการรับทราบ/สำเนาของเวอร์ชันนั้นแก้ตาม
pub async fn version_amend(Path((code, v)): Path<(String, i64)>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<AmendReq>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "แก้ไขเวอร์ชันได้เฉพาะผู้ดูแลระบบ"); }
    let reason = b.reason.clone().unwrap_or_default().trim().to_string();
    if reason.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณาระบุเหตุผล"); }
    let rev = b.rev.clone().unwrap_or_default().trim().to_string();
    if rev.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณาระบุเลข Rev."); }
    let eff = b.eff.clone().unwrap_or_default().trim().to_string();
    let date_ok = |d: &str| { let p: Vec<&str> = d.split('/').collect(); p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) && p[2].len() == 4 };
    if !eff.is_empty() && !date_ok(&eff) { return err(StatusCode::BAD_REQUEST, "วันที่บังคับใช้ต้องเป็นรูปแบบ วว/ดด/ปปปป (พ.ศ.)"); }
    let Ok(client) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if let Err(r) = eform::verify_pin(&st, &client, &u, b.pin.as_deref().unwrap_or("")).await { return r; }
    let _guard = WRITE.lock().await;
    if !st.by_code.contains_key(&code) { return err(StatusCode::NOT_FOUND, "ไม่พบเอกสารในทะเบียน"); }
    if client.query_opt("SELECT 1 FROM versions WHERE doc_code=$1 AND version=$2", &[&code, &v]).await.ok().flatten().is_none() {
        return err(StatusCode::NOT_FOUND, "ไม่พบเวอร์ชันนี้");
    }
    // ไฟล์ใหม่ (ถ้าแนบ)
    let file = if b.dataBase64.as_deref().map(|d| !d.is_empty()).unwrap_or(false) {
        let bytes = match crate::decode_upload_bytes(b.dataBase64.clone()) { Ok(x) => x, Err(r) => return r };
        let ext: String = b.ext.clone().unwrap_or_default().to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if !matches!(ext.as_str(), "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx") { return err(StatusCode::BAD_REQUEST, "รองรับไฟล์ PDF, Word, Excel, PowerPoint เท่านั้น"); }
        let filename = b.filename.clone().filter(|f| !f.trim().is_empty()).unwrap_or_else(|| format!("{code}.{ext}"));
        let stored = crate::unique_stored(&st, &format!("{}__v{v}", crate::safe_stem(&code)), &ext);
        if let Err(e) = std::fs::write(st.storage.join(&stored), &bytes) { return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไฟล์ไม่ได้: {e}")); }
        Some((bytes, ext, filename, stored))
    } else { None };
    let now = now_iso();
    let _ = client.execute(
        "INSERT INTO version_amended(doc_code,version,reason,by_code,by_name,at,before) VALUES($1,$2,$3,$4,$5,$6,(SELECT to_jsonb(x) FROM versions x WHERE doc_code=$1 AND version=$2))",
        &[&code, &v, &reason, &u.emp_code, &u.name, &now],
    ).await;
    let r = client.execute("UPDATE versions SET rev=$3, effective_date=$4 WHERE doc_code=$1 AND version=$2", &[&code, &v, &rev, &eff]).await;
    if let Err(e) = r { return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")); }
    if let Some((bytes, ext, filename, stored)) = &file {
        let size = bytes.len() as i64;
        let sha = crate::sha256_hex(bytes);
        if let Err(e) = client.execute(
            "UPDATE versions SET filename=$3, ext=$4, stored_name=$5, origin_path=NULL, size=$6, sha256=$7 WHERE doc_code=$1 AND version=$2",
            &[&code, &v, filename, ext, stored, &size, &sha],
        ).await { return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")); }
        let _ = client.execute("UPDATE edit_sessions SET status='cancelled' WHERE doc_code=$1 AND status='open'", &[&code]).await;
    }
    let _ = client.execute("UPDATE doc_acks SET rev=$3 WHERE doc_code=$1 AND version=$2", &[&code, &v, &rev]).await;
    let _ = client.execute("UPDATE doc_copies SET rev=$3 WHERE doc_code=$1 AND version=$2", &[&code, &v, &rev]).await;
    let what = match &file { Some((_, _, f, _)) => format!("Ver {v} → {rev}{} · แทนที่ไฟล์ {f}", if eff.is_empty() { String::new() } else { format!(" ({eff})") }), None => format!("Ver {v} → {rev}{}", if eff.is_empty() { String::new() } else { format!(" ({eff})") }) };
    let _ = eform::audit(&client, &u, "version_amend", "document", &code, &format!("{what} · {reason}")).await;
    crate::aichat::reindex_soon(&st);
    Json(json!({ "ok": true })).into_response()
}

/// POST /api/docs/:code/unregister — ถอนเอกสารที่ขึ้นทะเบียนผิด (เฉพาะที่เพิ่มจากหน้าเว็บ และยังไม่เคยออกฉบับใหม่)
/// เอกสารที่ใช้งานจริงแล้วให้ใช้ "ยกเลิกใช้ (Obsolete)" แทน เพื่อเก็บประวัติ
pub async fn remove(Path(code): Path<String>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<RemoveReq>) -> Response {
    if !eform::can_approve(&u.role) { return err(StatusCode::FORBIDDEN, "ถอนทะเบียนได้เฉพาะผู้มีสิทธิ์อนุมัติ"); }
    let reason = b.reason.unwrap_or_default().trim().to_string();
    if reason.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณาระบุเหตุผล"); }
    let Ok(client) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if let Err(r) = eform::verify_pin(&st, &client, &u, b.pin.as_deref().unwrap_or("")).await { return r; }
    let _guard = WRITE.lock().await;
    let added = st.by_code.get(&code).map(|d| d["added"] == json!(true)).unwrap_or(false);
    if !added { return err(StatusCode::BAD_REQUEST, "ถอนได้เฉพาะเอกสารที่ขึ้นทะเบียนจากหน้าเว็บ — เอกสารเดิมให้ใช้ยกเลิกใช้ (Obsolete)"); }
    let versions: i64 = client.query_one("SELECT COUNT(*) FROM versions WHERE doc_code=$1", &[&code]).await.map(|r| r.get(0)).unwrap_or(0);
    let changes: i64 = client.query_one("SELECT COUNT(*) FROM doc_changes WHERE doc_code=$1", &[&code]).await.map(|r| r.get(0)).unwrap_or(0);
    if versions > 1 || changes > 0 { return err(StatusCode::CONFLICT, "เอกสารนี้มีการออกฉบับใหม่หรือคำขอแก้ไขแล้ว — ใช้ยกเลิกใช้ (Obsolete) แทน"); }
    let _ = client.execute("UPDATE doc_registry SET removed_at=$2 WHERE code=$1", &[&code, &now_iso()]).await;
    // ปล่อยรหัสให้ขึ้นทะเบียนใหม่ได้ (เช่น แนบไฟล์ผิด) — ไฟล์เดิมยังอยู่ใน storage
    let _ = client.execute("DELETE FROM versions WHERE doc_code=$1", &[&code]).await;
    let m: Vec<Value> = st.manifest.iter().filter(|d| d["code"].as_str() != Some(code.as_str())).cloned().collect();
    publish(&st, m);
    let _ = eform::audit(&client, &u, "doc_unregister", "document", &code, &reason).await;
    crate::aichat::reindex_soon(&st);
    Json(json!({ "ok": true })).into_response()
}

/// POST /api/docs/:code/delete — ผู้ดูแลระบบลบเอกสารออกจากทะเบียน (ทุกฉบับ ทุกประเภท) · ต้องใส่ PIN และเหตุผล
///   ไม่ลบไฟล์ เวอร์ชัน และประวัติ (ตรวจย้อนหลังได้ · กู้คืนได้) · มีคำขอแก้ไขค้างอยู่ต้องยกเลิกคำขอก่อน
pub async fn delete(Path(code): Path<String>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<RemoveReq>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "ลบเอกสารได้เฉพาะผู้ดูแลระบบ"); }
    let reason = b.reason.unwrap_or_default().trim().to_string();
    if reason.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณาระบุเหตุผล"); }
    let Ok(client) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if let Err(r) = eform::verify_pin(&st, &client, &u, b.pin.as_deref().unwrap_or("")).await { return r; }
    let _guard = WRITE.lock().await;
    let Some(doc) = st.by_code.get(&code).cloned() else { return err(StatusCode::NOT_FOUND, "ไม่พบเอกสารในทะเบียน") };
    if let Ok(Some(r)) = client.query_opt("SELECT ref_no FROM doc_changes WHERE doc_code=$1 AND status IN ('review','approve','returned')", &[&code]).await {
        return err(StatusCode::CONFLICT, &format!("มีคำขอแก้ไข {} ค้างอยู่ — ยกเลิกคำขอก่อนจึงลบเอกสารได้", r.get::<_, String>(0)));
    }
    let name = doc["name"].as_str().unwrap_or("").to_string();
    let now = now_iso();
    if let Err(e) = client.execute(
        "INSERT INTO doc_deleted(code,name,reason,by_code,by_name,at) VALUES($1,$2,$3,$4,$5,$6)
         ON CONFLICT(code) DO UPDATE SET name=$2,reason=$3,by_code=$4,by_name=$5,at=$6",
        &[&code, &name, &reason, &u.emp_code, &u.name, &now],
    ).await { return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")); }
    let _ = client.execute("UPDATE doc_registry SET removed_at=$2 WHERE code=$1 AND removed_at=''", &[&code, &now]).await;
    let m: Vec<Value> = st.manifest.iter().filter(|d| d["code"].as_str() != Some(code.as_str())).cloned().collect();
    publish(&st, m);
    let _ = eform::audit(&client, &u, "doc_delete", "document", &code, &format!("{name} · {reason}")).await;
    crate::aichat::reindex_soon(&st);
    Json(json!({ "ok": true })).into_response()
}
