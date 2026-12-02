// คลังเก็บเอกสาร — ที่เก็บไฟล์อ้างอิง/ไฟล์เก่า/เอกสารทั่วไปที่ไม่ต้องควบคุมฉบับ
//   อัปโหลดแล้วเก็บเลย ไม่สร้างเวอร์ชัน ไม่ผ่านคำขอแก้ไข/อนุมัติ · 1 ไฟล์ = 1 รายการ
//   ไฟล์เก็บที่ storage/store/<id>/<ชื่อไฟล์> · ไฟล์เนื้อหาเดียวกัน (sha256) เก็บซ้ำไม่ได้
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
     CREATE INDEX IF NOT EXISTS idx_store_sha ON doc_store(sha256);";

fn is_manager(u: &AuthUser) -> bool { matches!(u.role.as_str(), "approver" | "admin") }

fn clean_name(s: &str, max: usize) -> String {
    let t: String = s.chars().filter(|c| *c != '/' && *c != '\\' && !c.is_control()).collect();
    t.trim().trim_start_matches('.').chars().take(max).collect::<String>().trim().to_string()
}

fn row_json(r: &tokio_postgres::Row) -> Value {
    let ext: String = r.get(3);
    json!({
        "id": r.get::<_, i64>(0), "name": r.get::<_, String>(1), "filename": r.get::<_, String>(2), "ext": ext,
        "size": r.get::<_, i64>(4), "addedCode": r.get::<_, String>(5), "addedBy": r.get::<_, String>(6), "addedAt": r.get::<_, String>(7),
        "view": preview_abs(&ext)["kind"],
    })
}
const COLS: &str = "id,name,filename,ext,size,added_code,added_by,added_at";

/// GET /api/store — ทุกไฟล์ในคลัง เรียงตามชื่อ
pub async fn list(State(st): State<S>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let rows = c.query(&format!("SELECT {COLS} FROM doc_store WHERE removed_at='' ORDER BY lower(name), id"), &[]).await.unwrap_or_default();
    let mut items: Vec<Value> = rows.iter().map(row_json).collect();
    // เรียงแบบคนอ่าน: FM-2 มาก่อน FM-10 (ตัวเลขในชื่อเทียบเป็นตัวเลข)
    items.sort_by(|a, b| natural_key(a["name"].as_str().unwrap_or("")).cmp(&natural_key(b["name"].as_str().unwrap_or(""))));
    Json(json!({ "items": items })).into_response()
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
pub struct AddReq { filename: Option<String>, dataBase64: Option<String> }

/// POST /api/store — เพิ่มไฟล์ 1 ไฟล์ (เนื้อหาเดียวกับไฟล์ที่มีอยู่แล้ว → ไม่เก็บซ้ำ ตอบ duplicate)
pub async fn add(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<AddReq>) -> Response {
    if u.role == "viewer" { return err(StatusCode::FORBIDDEN, "บัญชีผู้อ่านอย่างเดียวเพิ่มไฟล์ไม่ได้"); }
    let filename = clean_name(&b.filename.unwrap_or_default(), 200);
    let ext: String = filename.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    if filename.is_empty() || ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) || ext.len() > 8 {
        return err(StatusCode::BAD_REQUEST, "ชื่อไฟล์ต้องมีนามสกุล เช่น .docx .pdf");
    }
    let bytes = match decode_upload_bytes(b.dataBase64) { Ok(x) => x, Err(r) => return r };
    let sha = sha256_hex(&bytes);
    let name = filename.rsplit_once('.').map(|(s, _)| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| filename.clone());
    let Ok(mut c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if let Ok(Some(r)) = c.query_opt(&format!("SELECT {COLS} FROM doc_store WHERE sha256=$1 AND removed_at='' LIMIT 1"), &[&sha]).await {
        return Json(json!({ "ok": true, "duplicate": true, "item": row_json(&r) })).into_response();
    }
    let Ok(tx) = c.transaction().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let now = now_iso();
    let id: i64 = match tx.query_one(
        "INSERT INTO doc_store(name,filename,path,ext,size,sha256,added_code,added_by,added_at) VALUES($1,$2,'',$3,$4,$5,$6,$7,$8) RETURNING id",
        &[&name, &filename, &ext, &(bytes.len() as i64), &sha, &u.emp_code, &u.name, &now],
    ).await { Ok(r) => r.get(0), Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")) };
    let rel = format!("storage/store/{id}/{filename}");
    let abs = st.docs_root.join(&rel);
    let ok = abs.parent().map(|d| fs::create_dir_all(d).is_ok()).unwrap_or(false) && fs::write(&abs, &bytes).is_ok();
    if !ok { return err(StatusCode::INTERNAL_SERVER_ERROR, "เขียนไฟล์ไม่ได้"); }
    if tx.execute("UPDATE doc_store SET path=$1 WHERE id=$2", &[&rel, &id]).await.is_err() || tx.commit().await.is_err() {
        let _ = fs::remove_file(&abs);
        return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ");
    }
    let _ = crate::eform::audit(&c, &u, "store_add", "store_file", &id.to_string(), &filename).await;
    let r = c.query_one(&format!("SELECT {COLS} FROM doc_store WHERE id=$1"), &[&id]).await;
    Json(json!({ "ok": true, "duplicate": false, "item": r.map(|r| row_json(&r)).unwrap_or(json!({ "id": id })) })).into_response()
}

async fn live(st: &S, id: i64) -> Result<(std::path::PathBuf, String, String, String, String), Response> {
    let c = st.db.get().await.map_err(|_| err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้"))?;
    let r = c.query_opt("SELECT path,ext,filename,name,added_code FROM doc_store WHERE id=$1 AND removed_at=''", &[&id]).await.ok().flatten()
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "ไม่พบไฟล์"))?;
    let rel: String = r.get(0);
    if rel.is_empty() || rel.contains("..") { return Err(err(StatusCode::NOT_FOUND, "ไม่พบไฟล์")); }
    Ok((st.docs_root.join(rel), r.get(1), r.get(2), r.get(3), r.get(4)))
}

/// GET /api/store/:id/file?dl=1
pub async fn file(Path(id): Path<i64>, Query(q): Query<HashMap<String, String>>, State(st): State<S>) -> Response {
    let (abs, ext, filename, _, _) = match live(&st, id).await { Ok(x) => x, Err(r) => return r };
    let Ok(bytes) = fs::read(&abs) else { return err(StatusCode::NOT_FOUND, "อ่านไฟล์ไม่ได้") };
    let disp = if q.get("dl").map(|s| s == "1").unwrap_or(false) { "attachment" } else { "inline" };
    Response::builder()
        .header(header::CONTENT_TYPE, mime_of(&ext))
        .header(header::CONTENT_DISPOSITION, format!("{disp}; filename*=UTF-8''{}", pct(&filename)))
        .body(Body::from(bytes))
        .unwrap()
}

/// GET /api/store/:id/pdf — Word/Excel/PowerPoint แปลงเป็น PDF เพื่อเปิดอ่านบนเว็บ
pub async fn pdf(Path(id): Path<i64>, State(st): State<S>) -> Response {
    let (abs, ext, filename, name, _) = match live(&st, id).await { Ok(x) => x, Err(r) => return r };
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
pub struct RenameReq { name: Option<String> }

/// PUT /api/store/:id — เปลี่ยนชื่อที่แสดง (ผู้เพิ่มเองหรือผู้อนุมัติ/ผู้ดูแล)
pub async fn rename(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<RenameReq>) -> Response {
    let (_, _, _, _, owner) = match live(&st, id).await { Ok(x) => x, Err(r) => return r };
    if owner != u.emp_code && !is_manager(&u) { return err(StatusCode::FORBIDDEN, "แก้ชื่อได้เฉพาะผู้ที่เพิ่มไฟล์หรือผู้อนุมัติ"); }
    let name = clean_name(&b.name.unwrap_or_default(), 200);
    if name.is_empty() { return err(StatusCode::BAD_REQUEST, "ระบุชื่อเอกสาร"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let _ = c.execute("UPDATE doc_store SET name=$1 WHERE id=$2", &[&name, &id]).await;
    let _ = crate::eform::audit(&c, &u, "store_rename", "store_file", &id.to_string(), &name).await;
    Json(json!({ "ok": true })).into_response()
}

/// DELETE /api/store/:id — นำออกจากคลัง (ไฟล์ยังเก็บไว้บน server เผื่อกู้คืน)
pub async fn remove(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let (_, _, filename, _, owner) = match live(&st, id).await { Ok(x) => x, Err(r) => return r };
    if owner != u.emp_code && !is_manager(&u) { return err(StatusCode::FORBIDDEN, "นำออกได้เฉพาะผู้ที่เพิ่มไฟล์หรือผู้อนุมัติ"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let _ = c.execute("UPDATE doc_store SET removed_at=$1, removed_by=$2 WHERE id=$3", &[&now_iso(), &u.name, &id]).await;
    let _ = crate::eform::audit(&c, &u, "store_remove", "store_file", &id.to_string(), &filename).await;
    Json(json!({ "ok": true })).into_response()
}
