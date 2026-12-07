// รายการตัวเลือกสำหรับแบบฟอร์มออนไลน์ — ให้ผู้กรอก "เลือก/ติ๊ก" แทนพิมพ์
//   แหล่งข้อมูลในระบบ (อ่านอย่างเดียว): dept แผนก · employee พนักงาน · supplier ผู้ขาย · equipment เครื่องมือวัด · document เอกสารในทะเบียน · qc_source แหล่งที่มา QC
//   รายการที่ผู้ดูแลจัดการเอง (list:<key>): สินค้า เครื่องจักร ลูกค้า หน่วยนับ ฯลฯ — ค่าเริ่มต้นจาก data/eform/_lists.json (ใส่ครั้งแรกเท่านั้น ไม่ทับที่ผู้ดูแลแก้)
use crate::eform::{self, AuthUser};
use crate::{err, now_iso, S};
use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS form_list_meta(
  list_key TEXT PRIMARY KEY,
  label TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  updated_at TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS form_list_items(
  list_key TEXT NOT NULL,
  item TEXT NOT NULL,
  sort BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY(list_key, item));
-- แผนกของบริษัท: ค่าเริ่มต้น 9 แผนก (DEPTS) · ผู้ดูแลระบบเพิ่ม/เปลี่ยนชื่อได้จากหน้า ผู้ใช้และสิทธิ์
CREATE TABLE IF NOT EXISTS departments(
  code TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  sort BIGINT NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT '');
";

/// แผนกเริ่มต้น (ใส่ลงตาราง departments ตอนเริ่มระบบ) — รายการจริงอ่านจาก dept_list()
pub const DEPTS: [(&str, &str); 9] = [
    ("MR", "QMR ฝ่ายบริหารคุณภาพ"), ("DCC", "DCC ควบคุมเอกสาร"), ("SA", "SALES ขายและการตลาด"), ("PU", "PU จัดซื้อ"), ("HR", "HR ทรัพยากรมนุษย์"),
    ("PD", "PD ผลิต"), ("QC", "QC ควบคุมคุณภาพ"), ("MN", "MN ซ่อมบำรุง"), ("WH", "WH คลังสินค้า"),
];
const BUILTIN: [(&str, &str); 6] = [
    ("dept", "แผนก"), ("employee", "พนักงาน"), ("supplier", "ผู้ขาย / ผู้ให้บริการ"), ("equipment", "เครื่องมือวัด (ทะเบียนสอบเทียบ)"),
    ("document", "เอกสารในทะเบียน"), ("qc_source", "สายการผลิต / แหล่งที่มา QC"),
];

fn db_err() -> Response { err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") }
fn valid_key(k: &str) -> bool { !k.is_empty() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') }
fn item(v: &str, extra: Value) -> Value { let mut o = json!({ "value": v, "label": v }); if let Value::Object(m) = extra { for (k, x) in m { o[k] = x; } } o }

/// รายการค่าเริ่มต้นจาก data/eform/_lists.json — เพิ่มรายการที่ยังไม่มี (รายการที่มีแล้ว ผู้ดูแลแก้ไขเอง ไม่ทับ)
pub async fn seed(pool: &deadpool_postgres::Pool, docs_root: &std::path::Path) {
    if let Ok(c) = pool.get().await {
        for (i, (code, name)) in DEPTS.iter().enumerate() {
            let _ = c.execute("INSERT INTO departments(code,name,sort,created_at) VALUES($1,$2,$3,'') ON CONFLICT DO NOTHING", &[code, name, &(i as i64)]).await;
        }
    }
    let Ok(text) = std::fs::read_to_string(docs_root.join("eform").join("_lists.json")) else { return };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { eprintln!("  ⚠ _lists.json เสียหาย"); return };
    let Ok(c) = pool.get().await else { return };
    for l in v["lists"].as_array().cloned().unwrap_or_default() {
        let key = l["key"].as_str().unwrap_or("").to_string();
        if !valid_key(&key) { continue; }
        let exists = c.query_opt("SELECT 1 FROM form_list_meta WHERE list_key=$1", &[&key]).await.ok().flatten().is_some();
        // มีอยู่แล้ว: เติมให้เฉพาะรายการที่ยังว่าง (ผู้ดูแลยังไม่ได้ใส่) — ไม่ทับรายการที่ผู้ดูแลแก้แล้ว
        let empty = custom_items(&c, &key).await.is_empty();
        if exists && !empty { continue; }
        let label = l["label"].as_str().unwrap_or(&key).to_string();
        let note = l["note"].as_str().unwrap_or("").to_string();
        if !exists { let _ = c.execute("INSERT INTO form_list_meta(list_key,label,note,updated_at) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING", &[&key, &label, &note, &now_iso()]).await; }
        for (i, it) in l["items"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let t = it.as_str().unwrap_or("").trim().to_string();
            if t.is_empty() { continue; }
            let _ = c.execute("INSERT INTO form_list_items(list_key,item,sort) VALUES($1,$2,$3) ON CONFLICT DO NOTHING", &[&key, &t, &(i as i64)]).await;
        }
    }
}

/// แผนกทั้งหมด (รหัส, ชื่อ) ตามลำดับ
pub async fn dept_list(c: &impl deadpool_postgres::GenericClient) -> Vec<(String, String)> {
    let rows = c.query("SELECT code,name FROM departments ORDER BY sort, code", &[]).await.unwrap_or_default();
    if rows.is_empty() { return DEPTS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(); }
    rows.iter().map(|r| (r.get(0), r.get(1))).collect()
}

/// GET /api/departments — รายการแผนก [{code,name}]
pub async fn departments(State(st): State<S>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let list: Vec<Value> = dept_list(&c).await.into_iter().map(|(code, name)| json!({ "code": code, "name": name })).collect();
    Json(json!({ "items": list })).into_response()
}

#[derive(Deserialize)]
pub struct DeptReq { code: String, name: String }

/// POST /api/departments — ผู้ดูแลระบบเพิ่มแผนกใหม่ หรือเปลี่ยนชื่อแผนกที่มีอยู่ (รหัสเปลี่ยนไม่ได้ เพราะเอกสาร/ผู้ใช้อ้างรหัส)
pub async fn department_save(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<DeptReq>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "เพิ่ม/แก้แผนกได้เฉพาะผู้ดูแลระบบ"); }
    let code = b.code.trim().to_uppercase();
    if code.is_empty() || code.len() > 10 || !code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return err(StatusCode::BAD_REQUEST, "รหัสแผนกต้องเป็นอักษรอังกฤษ/ตัวเลข ไม่เกิน 10 ตัว เช่น IT, ACC");
    }
    let name = b.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { return err(StatusCode::BAD_REQUEST, "กรุณากรอกชื่อแผนก"); }
    if name.chars().count() > 80 { return err(StatusCode::BAD_REQUEST, "ชื่อแผนกยาวเกินไป (ไม่เกิน 80 ตัวอักษร)"); }
    let Ok(c) = st.db.get().await else { return db_err() };
    let old: Option<String> = c.query_opt("SELECT name FROM departments WHERE code=$1", &[&code]).await.ok().flatten().map(|r| r.get(0));
    let res = match &old {
        Some(_) => c.execute("UPDATE departments SET name=$2 WHERE code=$1", &[&code, &name]).await,
        None => c.execute("INSERT INTO departments(code,name,sort,created_at) VALUES($1,$2,(SELECT COALESCE(MAX(sort),0)+1 FROM departments),$3)", &[&code, &name, &now_iso()]).await,
    };
    if let Err(e) = res { return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")); }
    let (act, detail) = match old { Some(o) => ("dept_rename", format!("{code}: {o} → {name}")), None => ("dept_add", format!("{code} {name}")) };
    let _ = eform::audit(&c, &u, act, "department", &code, &detail).await;
    departments(State(st)).await
}

async fn custom_items(c: &impl deadpool_postgres::GenericClient, key: &str) -> Vec<String> {
    c.query("SELECT item FROM form_list_items WHERE list_key=$1 ORDER BY sort, item", &[&key.to_string()]).await
        .map(|rs| rs.iter().map(|r| r.get(0)).collect()).unwrap_or_default()
}

/// ตัวเลือกของแหล่งข้อมูลหนึ่ง: [{value,label,…ข้อมูลเสริม}] — value = ข้อความที่พิมพ์ลงแบบฟอร์ม
pub async fn items_of(st: &S, c: &impl deadpool_postgres::GenericClient, source: &str) -> Result<Vec<Value>, String> {
    Ok(match source {
        "dept" => dept_list(c).await.iter().map(|(code, name)| item(name, json!({ "code": code }))).collect(),
        "employee" => { let depts = dept_list(c).await; c.query("SELECT emp_code,name_th,position,dept FROM employees WHERE status='active' ORDER BY name_th", &[]).await.map_err(|e| e.to_string())?
            .iter().map(|r| {
                let dept: String = r.get(3);
                let dname = depts.iter().find(|(k, _)| *k == dept).map(|(_, n)| n.clone()).unwrap_or(dept.clone());
                item(&r.get::<_, String>(1), json!({ "code": r.get::<_, String>(0), "position": r.get::<_, String>(2), "dept": dname, "label": format!("{} · {}", r.get::<_, String>(1), r.get::<_, String>(0)) }))
            }).collect() },
        "supplier" => c.query("SELECT code,name,vendor_code FROM suppliers WHERE status<>'blocked' ORDER BY name", &[]).await.map_err(|e| e.to_string())?
            .iter().map(|r| item(&r.get::<_, String>(1), json!({ "code": r.get::<_, String>(0), "vendorCode": r.get::<_, String>(2) }))).collect(),
        "equipment" => c.query("SELECT code,name,serial_no,maker,location,range_text,accuracy FROM equipment WHERE status<>'retired' ORDER BY code", &[]).await.map_err(|e| e.to_string())?
            .iter().map(|r| {
                let g = |k: usize| r.get::<_, String>(k);
                item(&g(1), json!({ "code": g(0), "serial": g(2), "maker": g(3), "location": g(4), "range": g(5), "accuracy": g(6), "label": format!("{} {}", g(0), g(1)) }))
            }).collect(),
        "document" => st.manifest.iter().filter_map(|d| {
            let code = d["code"].as_str()?;
            Some(item(code, json!({ "name": d["name"], "rev": d["rev"], "label": format!("{} {}", code, d["name"].as_str().unwrap_or("")) })))
        }).collect(),
        "qc_source" => c.query("SELECT name FROM qc_sources WHERE active ORDER BY id", &[]).await.map_err(|e| e.to_string())?
            .iter().map(|r| item(&r.get::<_, String>(0), json!({}))).collect(),
        s => {
            let key = s.strip_prefix("list:").ok_or_else(|| format!("ไม่รู้จักแหล่งรายการ {s}"))?;
            custom_items(c, key).await.iter().map(|t| item(t, json!({}))).collect()
        }
    })
}

/// GET /api/forms/lookup?sources=dept,employee,list:product — ตัวเลือกหลายแหล่งในคำขอเดียว (ทุกคนที่ login)
pub async fn lookup(Query(q): Query<HashMap<String, String>>, State(st): State<S>, Extension(_u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let mut out = serde_json::Map::new();
    for s in q.get("sources").map(|x| x.as_str()).unwrap_or("").split(',').map(str::trim).filter(|x| !x.is_empty()).take(20) {
        match items_of(&st, &c, s).await {
            Ok(v) => { out.insert(s.to_string(), json!(v)); }
            Err(e) => return err(StatusCode::BAD_REQUEST, &e),
        }
    }
    Json(Value::Object(out)).into_response()
}

/// GET /api/forms/lists — รายการทั้งหมด (แหล่งในระบบ + รายการที่ผู้ดูแลจัดการ)
pub async fn lists(State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let mut out: Vec<Value> = BUILTIN.iter().map(|(k, l)| json!({ "key": k, "source": k, "label": l, "builtin": true })).collect();
    let rows = c.query("SELECT list_key,label,note,updated_at FROM form_list_meta ORDER BY label", &[]).await.unwrap_or_default();
    for r in rows {
        let key: String = r.get(0);
        let items = custom_items(&c, &key).await;
        out.push(json!({ "key": key, "source": format!("list:{key}"), "label": r.get::<_, String>(1), "note": r.get::<_, String>(2),
            "updatedAt": r.get::<_, String>(3), "builtin": false, "items": items }));
    }
    Json(json!({ "lists": out, "canEdit": eform::is_admin(&u.role) })).into_response()
}

#[derive(Deserialize)]
pub struct SaveReq { label: Option<String>, note: Option<String>, items: Vec<String> }

/// PUT /api/forms/lists/:key — ผู้ดูแลระบบแทนที่รายการทั้งชุด (ลำดับตามที่ส่ง · ตัดค่าซ้ำ/ว่าง) — ใบที่กรอกแล้วเก็บข้อความไว้ ไม่เปลี่ยนตาม
pub async fn save(Path(key): Path<String>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<SaveReq>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "เฉพาะผู้ดูแลระบบ"); }
    if !valid_key(&key) { return err(StatusCode::BAD_REQUEST, "รหัสรายการใช้ได้เฉพาะ a-z 0-9 _"); }
    if BUILTIN.iter().any(|(k, _)| *k == key) { return err(StatusCode::BAD_REQUEST, "รายการนี้มาจากข้อมูลในระบบ แก้ที่เมนูของข้อมูลนั้น"); }
    let mut items: Vec<String> = vec![];
    for t in &b.items {
        let t: String = t.trim().chars().filter(|c| !c.is_control()).take(200).collect();
        if !t.is_empty() && !items.contains(&t) { items.push(t); }
    }
    if items.len() > 2000 { return err(StatusCode::BAD_REQUEST, "รายการมากเกินไป (สูงสุด 2000)"); }
    let Ok(mut c) = st.db.get().await else { return db_err() };
    let label = b.label.unwrap_or_default().trim().chars().take(100).collect::<String>();
    let Ok(tx) = c.transaction().await else { return db_err() };
    let cur: Option<String> = tx.query_opt("SELECT label FROM form_list_meta WHERE list_key=$1", &[&key]).await.ok().flatten().map(|r| r.get(0));
    let label = if label.is_empty() { cur.clone().unwrap_or_else(|| key.clone()) } else { label };
    let note = b.note.unwrap_or_default();
    if tx.execute("INSERT INTO form_list_meta(list_key,label,note,updated_at) VALUES($1,$2,$3,$4) ON CONFLICT(list_key) DO UPDATE SET label=$2,note=$3,updated_at=$4",
        &[&key, &label, &note, &now_iso()]).await.is_err() { return db_err(); }
    if tx.execute("DELETE FROM form_list_items WHERE list_key=$1", &[&key]).await.is_err() { return db_err(); }
    for (i, t) in items.iter().enumerate() {
        if tx.execute("INSERT INTO form_list_items(list_key,item,sort) VALUES($1,$2,$3)", &[&key, t, &(i as i64)]).await.is_err() { return db_err(); }
    }
    if tx.commit().await.is_err() { return db_err(); }
    let c = &c;
    let _ = eform::audit(c, &u, "form_list_save", "form_list", &key, &format!("{label} · {} รายการ", items.len())).await;
    lists(State(st), Extension(u)).await
}
