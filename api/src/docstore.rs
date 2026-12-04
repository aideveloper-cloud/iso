// ไฟล์ของแผนก (เดิม "คลังไฟล์") — ที่เก็บไฟล์ของแต่ละแผนก อัปโหลดแล้วเก็บเลย ไม่สร้างเวอร์ชัน · 1 ไฟล์ = 1 รายการ
//   dept ว่าง = ส่วนกลาง (ทุกคนเห็น) · ไฟล์ของแผนกเห็นเฉพาะพนักงานแผนกนั้น + DCC + ผู้ดูแล (+ ผู้ที่เพิ่มเอง)
//   อัปโหลดได้: พนักงานแผนกนั้น (ยกเว้นบัญชีอ่านอย่างเดียว) · DCC/ผู้ดูแลอัปให้ทุกแผนกได้
//   kind=controlled = เอกสารควบคุมที่เสนอขึ้นทะเบียน (รหัสที่เสนอใน prop_code) — เก็บทันทีแบบ "รอขึ้นทะเบียน"
//     ผู้อนุมัติของแผนกนั้น/ผู้ดูแลกด "ขึ้นทะเบียน" (PIN) → ใช้ขั้นตอนเดียวกับขึ้นทะเบียนจากหน้าทะเบียน (register::add) หรือ "ตีกลับ" พร้อมเหตุผล
//   ไฟล์เก็บที่ storage/store/<id>/<ชื่อไฟล์> · ไฟล์เนื้อหาเดียวกัน (sha256) ในแผนกเดียวกันเก็บซ้ำไม่ได้
use crate::{decode_upload_bytes, eform::AuthUser, err, mime_of, now_iso, pct, pdfview, preview_abs, sha256_hex, S};
use axum::{
    body::Body,
    extract::{Extension, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, fs};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS doc_store(
        id BIGSERIAL PRIMARY KEY,
        name TEXT NOT NULL, filename TEXT NOT NULL, path TEXT NOT NULL, ext TEXT NOT NULL DEFAULT '',
        size BIGINT NOT NULL DEFAULT 0, sha256 TEXT NOT NULL DEFAULT '',
        added_code TEXT NOT NULL DEFAULT '', added_by TEXT NOT NULL DEFAULT '', added_at TEXT NOT NULL,
        removed_at TEXT NOT NULL DEFAULT '', removed_by TEXT NOT NULL DEFAULT '');
     CREATE INDEX IF NOT EXISTS idx_store_sha ON doc_store(sha256);
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS dept TEXT NOT NULL DEFAULT '';
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS kind TEXT NOT NULL DEFAULT 'file';
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS prop_code TEXT NOT NULL DEFAULT '';
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS reg_code TEXT NOT NULL DEFAULT '';
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS reg_by TEXT NOT NULL DEFAULT '';
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS reg_at TEXT NOT NULL DEFAULT '';
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS return_note TEXT NOT NULL DEFAULT '';
     ALTER TABLE doc_store ADD COLUMN IF NOT EXISTS return_by TEXT NOT NULL DEFAULT '';";

fn is_manager(u: &AuthUser) -> bool { matches!(u.role.as_str(), "approver" | "admin") }
/// ผู้ดูแลและแผนก DCC (ผู้ควบคุมเอกสาร) เห็น/จัดการไฟล์ของทุกแผนก
fn sees_all(u: &AuthUser) -> bool { u.role == "admin" || u.dept == "DCC" }
fn can_see(u: &AuthUser, dept: &str, owner: &str) -> bool { sees_all(u) || dept.is_empty() || dept == u.dept || owner == u.emp_code }
fn can_upload(u: &AuthUser, dept: &str) -> bool { u.role != "viewer" && (sees_all(u) || dept.is_empty() || dept == u.dept) }
/// เปลี่ยนชื่อ/นำออก: ผู้เพิ่มเอง หรือผู้อนุมัติของแผนกนั้น (ส่วนกลาง = ผู้อนุมัติทุกคน) หรือ DCC ที่เป็นผู้อนุมัติ/ผู้ดูแล
fn can_manage(u: &AuthUser, dept: &str, owner: &str) -> bool {
    owner == u.emp_code || (is_manager(u) && (sees_all(u) || dept.is_empty() || dept == u.dept))
}
/// ขึ้นทะเบียน/ตีกลับเอกสารควบคุม: ผู้อนุมัติของแผนกนั้น หรือผู้อนุมัติแผนก DCC หรือผู้ดูแล
fn can_register(u: &AuthUser, dept: &str) -> bool { crate::eform::can_approve(&u.role) && (sees_all(u) || dept == u.dept) }

fn clean_dept(s: &str) -> Option<String> {
    let t = s.trim().to_ascii_uppercase();
    (t.len() <= 10 && t.chars().all(|c| c.is_ascii_alphanumeric())).then_some(t)
}
/// รหัสเอกสาร เช่น SD-HR-002, WI-PD-010 — ส่วนที่ 2 คือแผนก (เหมือนกติกาขึ้นทะเบียน)
fn clean_code(s: &str) -> Option<String> {
    let c = s.trim().to_ascii_uppercase();
    let parts: Vec<&str> = c.split('-').collect();
    let ok = c.len() <= 30 && parts.len() >= 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|ch| ch.is_ascii_alphanumeric()))
        && parts[0].chars().all(|ch| ch.is_ascii_alphabetic());
    ok.then_some(c)
}
fn code_dept(code: &str) -> &str { code.split('-').nth(1).unwrap_or("") }

fn clean_name(s: &str, max: usize) -> String {
    let t: String = s.chars().filter(|c| *c != '/' && *c != '\\' && !c.is_control()).collect();
    t.trim().trim_start_matches('.').chars().take(max).collect::<String>().trim().to_string()
}

fn row_json(r: &tokio_postgres::Row) -> Value {
    let ext: String = r.get(3);
    let kind: String = r.get(9);
    let reg_code: String = r.get(11);
    let return_note: String = r.get(14);
    // สถานะ: file = ไฟล์ทั่วไป · pending = รอขึ้นทะเบียน · returned = ถูกตีกลับ · registered = ขึ้นทะเบียนแล้ว
    let status = if kind != "controlled" { "file" } else if !reg_code.is_empty() { "registered" } else if !return_note.is_empty() { "returned" } else { "pending" };
    json!({
        "id": r.get::<_, i64>(0), "name": r.get::<_, String>(1), "filename": r.get::<_, String>(2), "ext": ext,
        "size": r.get::<_, i64>(4), "addedCode": r.get::<_, String>(5), "addedBy": r.get::<_, String>(6), "addedAt": r.get::<_, String>(7),
        "view": preview_abs(&ext)["kind"],
        "dept": r.get::<_, String>(8), "kind": kind, "status": status, "propCode": r.get::<_, String>(10),
        "regCode": reg_code, "regBy": r.get::<_, String>(12), "regAt": r.get::<_, String>(13),
        "returnNote": return_note, "returnBy": r.get::<_, String>(15),
    })
}
const COLS: &str = "id,name,filename,ext,size,added_code,added_by,added_at,dept,kind,prop_code,reg_code,reg_by,reg_at,return_note,return_by";

/// GET /api/store — ไฟล์ที่ผู้ใช้เห็นได้ (ส่วนกลาง + แผนกตนเอง · DCC/ผู้ดูแลเห็นทุกแผนก) เรียงตามชื่อ
pub async fn list(State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let rows = c.query(&format!("SELECT {COLS} FROM doc_store WHERE removed_at='' AND ($1 OR dept='' OR dept=$2 OR added_code=$3) ORDER BY lower(name), id"),
        &[&sees_all(&u), &u.dept, &u.emp_code]).await.unwrap_or_default();
    let mut items: Vec<Value> = rows.iter().map(row_json).collect();
    // เรียงแบบคนอ่าน: FM-2 มาก่อน FM-10 (ตัวเลขในชื่อเทียบเป็นตัวเลข)
    items.sort_by(|a, b| natural_key(a["name"].as_str().unwrap_or("")).cmp(&natural_key(b["name"].as_str().unwrap_or(""))));
    // แผนกที่อัปโหลดได้ (หน้าจอใช้สร้างเมนูเลือกแผนก) — ว่าง = ส่วนกลาง
    Json(json!({ "items": items, "all": sees_all(&u), "myDept": u.dept, "canRegister": crate::eform::can_approve(&u.role) })).into_response()
}

fn natural_key(s: &str) -> Vec<(u8, u64, String)> {
    let mut out = vec![];
    let mut num = String::new();
    let mut txt = String::new();
    for ch in s.to_lowercase().chars() {
        if ch.is_ascii_digit() {
            if !txt.is_empty() { out.push((1, 0, std::mem::take(&mut txt))); }
            num.push(ch);
        } else {
            if !num.is_empty() { out.push((0, num.parse().unwrap_or(u64::MAX), std::mem::take(&mut num))); }
            txt.push(ch);
        }
    }
    if !txt.is_empty() { out.push((1, 0, txt)); }
    if !num.is_empty() { out.push((0, num.parse().unwrap_or(u64::MAX), num)); }
    out
}

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct AddReq { filename: Option<String>, dataBase64: Option<String>, dept: Option<String>, kind: Option<String>, code: Option<String>, name: Option<String> }

/// รหัสที่เสนอใช้ได้ไหม: ตรงแผนก · ยังไม่มีในทะเบียน · ไม่ซ้ำกับรายการอื่นที่รอขึ้นทะเบียน
async fn check_code(st: &S, c: &deadpool_postgres::Client, code: &str, dept: &str, except: i64) -> Result<(), Response> {
    if code_dept(code) != dept { return Err(err(StatusCode::BAD_REQUEST, &format!("รหัส {code} ไม่ใช่ของแผนก {dept} — ส่วนที่ 2 ของรหัสต้องเป็น {dept} เช่น SD-{dept}-001"))); }
    if st.by_code.contains_key(code) { return Err(err(StatusCode::CONFLICT, &format!("มีเอกสารรหัส {code} ในทะเบียนแล้ว — ถ้าจะออกฉบับใหม่ให้ใช้คำขอแก้ไข"))); }
    if c.query_opt("SELECT 1 FROM doc_store WHERE prop_code=$1 AND kind='controlled' AND reg_code='' AND return_note='' AND removed_at='' AND id<>$2 LIMIT 1", &[&code, &except]).await.ok().flatten().is_some() {
        return Err(err(StatusCode::CONFLICT, &format!("รหัส {code} มีผู้เสนอขึ้นทะเบียนไว้แล้ว รอผู้อนุมัติอยู่")));
    }
    Ok(())
}

/// POST /api/store — เพิ่มไฟล์ 1 ไฟล์เข้าแผนก (เนื้อหาเดียวกับไฟล์ที่มีอยู่แล้วในแผนกเดียวกัน → ไม่เก็บซ้ำ ตอบ duplicate)
///   kind=controlled + code + name = เอกสารควบคุมที่เสนอขึ้นทะเบียน (เก็บทันที สถานะรอขึ้นทะเบียน)
pub async fn add(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<AddReq>) -> Response {
    if u.role == "viewer" { return err(StatusCode::FORBIDDEN, "บัญชีผู้อ่านอย่างเดียวเพิ่มไฟล์ไม่ได้"); }
    let Some(dept) = clean_dept(b.dept.as_deref().unwrap_or("")) else { return err(StatusCode::BAD_REQUEST, "แผนกไม่ถูกต้อง") };
    if !can_upload(&u, &dept) { return err(StatusCode::FORBIDDEN, "เพิ่มไฟล์ได้เฉพาะแผนกของตนเอง (DCC และผู้ดูแลเพิ่มให้ทุกแผนกได้)"); }
    let controlled = b.kind.as_deref() == Some("controlled");
    let filename = clean_name(&b.filename.unwrap_or_default(), 200);
    let ext: String = filename.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    if filename.is_empty() || ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) || ext.len() > 8 {
        return err(StatusCode::BAD_REQUEST, "ชื่อไฟล์ต้องมีนามสกุล เช่น .docx .pdf");
    }
    let stem = filename.rsplit_once('.').map(|(s, _)| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| filename.clone());
    let name = b.name.as_deref().map(|s| clean_name(s, 200)).filter(|s| !s.is_empty()).unwrap_or(stem);
    let mut code = String::new();
    if controlled {
        if dept.is_empty() { return err(StatusCode::BAD_REQUEST, "เอกสารควบคุมต้องเลือกแผนกเจ้าของเอกสาร"); }
        let Some(cd) = clean_code(b.code.as_deref().unwrap_or("")) else { return err(StatusCode::BAD_REQUEST, "รหัสเอกสารไม่ถูกต้อง — ใช้รูปแบบเช่น SD-HR-002") };
        code = cd;
    }
    let bytes = match decode_upload_bytes(b.dataBase64) { Ok(x) => x, Err(r) => return r };
    let sha = sha256_hex(&bytes);
    let Ok(mut c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if controlled { if let Err(r) = check_code(&st, &c, &code, &dept, 0).await { return r; } }
    if let Ok(Some(r)) = c.query_opt(&format!("SELECT {COLS} FROM doc_store WHERE sha256=$1 AND dept=$2 AND removed_at='' LIMIT 1"), &[&sha, &dept]).await {
        return Json(json!({ "ok": true, "duplicate": true, "item": row_json(&r) })).into_response();
    }
    let Ok(tx) = c.transaction().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let now = now_iso();
    let kind = if controlled { "controlled" } else { "file" };
    let id: i64 = match tx.query_one(
        "INSERT INTO doc_store(name,filename,path,ext,size,sha256,added_code,added_by,added_at,dept,kind,prop_code) VALUES($1,$2,'',$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id",
        &[&name, &filename, &ext, &(bytes.len() as i64), &sha, &u.emp_code, &u.name, &now, &dept, &kind, &code],
    ).await { Ok(r) => r.get(0), Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")) };
    let rel = format!("storage/store/{id}/{filename}");
    let abs = st.docs_root.join(&rel);
    let ok = abs.parent().map(|d| fs::create_dir_all(d).is_ok()).unwrap_or(false) && fs::write(&abs, &bytes).is_ok();
    if !ok { return err(StatusCode::INTERNAL_SERVER_ERROR, "เขียนไฟล์ไม่ได้"); }
    if tx.execute("UPDATE doc_store SET path=$1 WHERE id=$2", &[&rel, &id]).await.is_err() || tx.commit().await.is_err() {
        let _ = fs::remove_file(&abs);
        return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ");
    }
    let what = if controlled { format!("{} · เสนอขึ้นทะเบียน {code}", filename) } else { filename.clone() };
    let what = if dept.is_empty() { what } else { format!("[{dept}] {what}") };
    let _ = crate::eform::audit(&c, &u, if controlled { "store_propose" } else { "store_add" }, "store_file", &id.to_string(), &what).await;
    let r = c.query_one(&format!("SELECT {COLS} FROM doc_store WHERE id=$1"), &[&id]).await;
    Json(json!({ "ok": true, "duplicate": false, "item": r.map(|r| row_json(&r)).unwrap_or(json!({ "id": id })) })).into_response()
}

struct Live { abs: std::path::PathBuf, ext: String, filename: String, name: String, owner: String, dept: String, kind: String, prop_code: String, reg_code: String, return_note: String }

/// ไฟล์ที่ยังอยู่ในคลังและผู้ใช้มีสิทธิ์เห็น (ไม่มีสิทธิ์ = ตอบไม่พบ ไม่บอกว่ามีไฟล์)
async fn live(st: &S, u: &AuthUser, id: i64) -> Result<Live, Response> {
    let c = st.db.get().await.map_err(|_| err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้"))?;
    let r = c.query_opt("SELECT path,ext,filename,name,added_code,dept,kind,prop_code,reg_code,return_note FROM doc_store WHERE id=$1 AND removed_at=''", &[&id]).await.ok().flatten()
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "ไม่พบไฟล์"))?;
    let rel: String = r.get(0);
    if rel.is_empty() || rel.contains("..") { return Err(err(StatusCode::NOT_FOUND, "ไม่พบไฟล์")); }
    let l = Live { abs: st.docs_root.join(rel), ext: r.get(1), filename: r.get(2), name: r.get(3), owner: r.get(4), dept: r.get(5), kind: r.get(6), prop_code: r.get(7), reg_code: r.get(8), return_note: r.get(9) };
    if !can_see(u, &l.dept, &l.owner) { return Err(err(StatusCode::NOT_FOUND, "ไม่พบไฟล์")); }
    Ok(l)
}

/// GET /api/store/:id/file?dl=1
pub async fn file(Path(id): Path<i64>, Query(q): Query<HashMap<String, String>>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Live { abs, ext, filename, .. } = match live(&st, &u, id).await { Ok(x) => x, Err(r) => return r };
    let Ok(bytes) = fs::read(&abs) else { return err(StatusCode::NOT_FOUND, "อ่านไฟล์ไม่ได้") };
    let disp = if q.get("dl").map(|s| s == "1").unwrap_or(false) { "attachment" } else { "inline" };
    Response::builder()
        .header(header::CONTENT_TYPE, mime_of(&ext))
        .header(header::CONTENT_DISPOSITION, format!("{disp}; filename*=UTF-8''{}", pct(&filename)))
        .body(Body::from(bytes))
        .unwrap()
}

/// GET /api/store/:id/pdf — Word/Excel/PowerPoint แปลงเป็น PDF เพื่อเปิดอ่านบนเว็บ
pub async fn pdf(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Live { abs, ext, filename, name, .. } = match live(&st, &u, id).await { Ok(x) => x, Err(r) => return r };
    if ext == "pdf" {
        return match fs::read(&abs) { Ok(b) => pdfview::pdf_response(b, &filename), Err(_) => err(StatusCode::NOT_FOUND, "อ่านไฟล์ไม่ได้") };
    }
    if !pdfview::convertible(&ext) { return err(StatusCode::BAD_REQUEST, "ไฟล์ชนิดนี้เปิดอ่านบนหน้าเว็บไม่ได้"); }
    match pdfview::pdf_bytes(&st, &abs, &ext, &name).await {
        Ok(p) => pdfview::pdf_response(p, &filename),
        Err(e) => err(StatusCode::BAD_GATEWAY, &e),
    }
}

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct RenameReq { name: Option<String>, action: Option<String>, code: Option<String>, note: Option<String>, rev: Option<String>, eff: Option<String>, pin: Option<String> }

/// PUT /api/store/:id
///   (ไม่มี action) เปลี่ยนชื่อที่แสดง / รหัสที่เสนอ — ผู้เพิ่มเองหรือผู้อนุมัติของแผนก
///   action=register  ขึ้นทะเบียนเอกสารควบคุม (PIN) — ผู้อนุมัติของแผนกนั้น/DCC/ผู้ดูแล · มีผลทันทีเหมือนขึ้นทะเบียนจากหน้าทะเบียน
///   action=return    ตีกลับพร้อมเหตุผล · action=resubmit ผู้เพิ่มแก้แล้วส่งใหม่
pub async fn rename(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<RenameReq>) -> Response {
    let l = match live(&st, &u, id).await { Ok(x) => x, Err(r) => return r };
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let action = b.action.as_deref().unwrap_or("");
    let controlled = l.kind == "controlled";
    if matches!(action, "register" | "return" | "resubmit") && (!controlled || !l.reg_code.is_empty()) {
        return err(StatusCode::BAD_REQUEST, if controlled { "เอกสารนี้ขึ้นทะเบียนแล้ว" } else { "ไฟล์ทั่วไปไม่ต้องขึ้นทะเบียน" });
    }
    match action {
        "register" => {
            if !can_register(&u, &l.dept) { return err(StatusCode::FORBIDDEN, "ขึ้นทะเบียนได้เฉพาะผู้อนุมัติของแผนกนี้ หรือ DCC/ผู้ดูแล"); }
            let Some(code) = clean_code(b.code.as_deref().unwrap_or(&l.prop_code)) else { return err(StatusCode::BAD_REQUEST, "รหัสเอกสารไม่ถูกต้อง — ใช้รูปแบบเช่น SD-HR-002") };
            if code_dept(&code) != l.dept { return err(StatusCode::BAD_REQUEST, &format!("รหัส {code} ไม่ใช่ของแผนก {}", l.dept)); }
            let name = b.name.as_deref().map(|s| clean_name(s, 200)).filter(|s| !s.is_empty()).unwrap_or_else(|| l.name.clone());
            let Ok(bytes) = fs::read(&l.abs) else { return err(StatusCode::NOT_FOUND, "อ่านไฟล์ไม่ได้") };
            use base64::Engine;
            let req = json!({
                "code": code, "name": name, "rev": b.rev.unwrap_or_default(), "eff": b.eff.unwrap_or_default(),
                "filename": l.filename, "dataBase64": base64::engine::general_purpose::STANDARD.encode(&bytes),
                "note": format!("ขึ้นทะเบียนจากไฟล์ของแผนก {}", l.dept), "pin": b.pin.unwrap_or_default(),
            });
            let Ok(req) = serde_json::from_value::<crate::register::AddReq>(req) else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เตรียมข้อมูลขึ้นทะเบียนไม่ได้") };
            let res = crate::register::add(State(st.clone()), Extension(u.clone()), Json(req)).await;
            if !res.status().is_success() { return res; }
            let _ = c.execute("UPDATE doc_store SET reg_code=$1, reg_by=$2, reg_at=$3, prop_code=$1, name=$4, return_note='', return_by='' WHERE id=$5",
                &[&code, &u.name, &now_iso(), &name, &id]).await;
            let _ = crate::eform::audit(&c, &u, "store_register", "store_file", &id.to_string(), &format!("[{}] {} → {code}", l.dept, l.filename)).await;
            Json(json!({ "ok": true, "code": code })).into_response()
        }
        "return" => {
            if !can_register(&u, &l.dept) { return err(StatusCode::FORBIDDEN, "ตีกลับได้เฉพาะผู้อนุมัติของแผนกนี้ หรือ DCC/ผู้ดูแล"); }
            let note = clean_name(b.note.as_deref().unwrap_or(""), 500);
            if note.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณาระบุเหตุผลที่ตีกลับ"); }
            let _ = c.execute("UPDATE doc_store SET return_note=$1, return_by=$2 WHERE id=$3", &[&note, &u.name, &id]).await;
            let _ = crate::eform::audit(&c, &u, "store_return", "store_file", &id.to_string(), &format!("[{}] {} — {note}", l.dept, l.filename)).await;
            Json(json!({ "ok": true })).into_response()
        }
        "resubmit" => {
            if !can_manage(&u, &l.dept, &l.owner) { return err(StatusCode::FORBIDDEN, "ส่งใหม่ได้เฉพาะผู้ที่เพิ่มไฟล์หรือผู้อนุมัติ"); }
            if l.return_note.is_empty() { return err(StatusCode::BAD_REQUEST, "รายการนี้รอขึ้นทะเบียนอยู่แล้ว"); }
            if let Err(r) = check_code(&st, &c, &l.prop_code, &l.dept, id).await { return r; }
            let _ = c.execute("UPDATE doc_store SET return_note='', return_by='' WHERE id=$1", &[&id]).await;
            let _ = crate::eform::audit(&c, &u, "store_resubmit", "store_file", &id.to_string(), &format!("[{}] {}", l.dept, l.filename)).await;
            Json(json!({ "ok": true })).into_response()
        }
        "" => {
            if !can_manage(&u, &l.dept, &l.owner) { return err(StatusCode::FORBIDDEN, "แก้ไขได้เฉพาะผู้ที่เพิ่มไฟล์หรือผู้อนุมัติของแผนก"); }
            let name = clean_name(&b.name.unwrap_or_default(), 200);
            if name.is_empty() { return err(StatusCode::BAD_REQUEST, "ระบุชื่อเอกสาร"); }
            let mut code = l.prop_code.clone();
            if let Some(raw) = b.code.as_deref().filter(|_| controlled && l.reg_code.is_empty()) {
                let Some(cd) = clean_code(raw) else { return err(StatusCode::BAD_REQUEST, "รหัสเอกสารไม่ถูกต้อง — ใช้รูปแบบเช่น SD-HR-002") };
                if cd != l.prop_code { if let Err(r) = check_code(&st, &c, &cd, &l.dept, id).await { return r; } }
                code = cd;
            }
            let _ = c.execute("UPDATE doc_store SET name=$1, prop_code=$2 WHERE id=$3", &[&name, &code, &id]).await;
            let _ = crate::eform::audit(&c, &u, "store_rename", "store_file", &id.to_string(), &if code.is_empty() { name } else { format!("{code} {name}") }).await;
            Json(json!({ "ok": true })).into_response()
        }
        _ => err(StatusCode::BAD_REQUEST, "คำสั่งไม่ถูกต้อง"),
    }
}

/// DELETE /api/store/:id — นำออกจากคลัง (ไฟล์ยังเก็บไว้บน server เผื่อกู้คืน)
pub async fn remove(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let l = match live(&st, &u, id).await { Ok(x) => x, Err(r) => return r };
    if !can_manage(&u, &l.dept, &l.owner) { return err(StatusCode::FORBIDDEN, "นำออกได้เฉพาะผู้ที่เพิ่มไฟล์หรือผู้อนุมัติของแผนก"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let _ = c.execute("UPDATE doc_store SET removed_at=$1, removed_by=$2 WHERE id=$3", &[&now_iso(), &u.name, &id]).await;
    let _ = crate::eform::audit(&c, &u, "store_remove", "store_file", &id.to_string(), &l.filename).await;
    Json(json!({ "ok": true })).into_response()
}
