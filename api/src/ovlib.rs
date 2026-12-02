// คลังภาพรวมองค์กรที่ผู้ใช้เพิ่มเองได้ — รายการตั้งต้นมาจาก data/overview.json (ไม่แก้ไฟล์นั้น)
//   ไฟล์ที่เพิ่มเก็บใน storage/overview/<id>/<ชื่อไฟล์> แยกเป็นรายการละ 1 ไฟล์ (ไม่ใช่เวอร์ชันของไฟล์เดิม)
//   กลุ่มใหม่ = ชื่อกลุ่มที่ยังไม่มีในหมวด · ซ่อนรายการตั้งต้นเก็บใน overview_hidden
use crate::{eform::AuthUser, err, now_iso, resolve_overview_path, S};
use axum::{extract::{Extension, State}, http::StatusCode, response::{IntoResponse, Response}, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS overview_items(
        id BIGSERIAL PRIMARY KEY,
        section TEXT NOT NULL, grp TEXT NOT NULL,
        name TEXT NOT NULL, path TEXT NOT NULL UNIQUE, ext TEXT NOT NULL DEFAULT '', size BIGINT NOT NULL DEFAULT 0,
        added_code TEXT NOT NULL DEFAULT '', added_by TEXT NOT NULL DEFAULT '', added_at TEXT NOT NULL,
        removed_at TEXT NOT NULL DEFAULT '', removed_by TEXT NOT NULL DEFAULT '');
     CREATE INDEX IF NOT EXISTS idx_ovi_sec ON overview_items(section);
     CREATE TABLE IF NOT EXISTS overview_hidden(
        path TEXT PRIMARY KEY, hidden_by TEXT NOT NULL DEFAULT '', hidden_at TEXT NOT NULL);";

fn is_manager(u: &AuthUser) -> bool { matches!(u.role.as_str(), "approver" | "admin") }

fn kind_of(ext: &str) -> &'static str {
    match ext {
        "doc" | "docx" => "word",
        "xls" | "xlsx" => "excel",
        "ppt" | "pptx" => "powerpoint",
        "pdf" => "pdf",
        "jpg" | "jpeg" | "png" => "image",
        _ => "file",
    }
}

/// รายการภาพรวมที่ใช้จริง = overview.json − ที่ซ่อน + ที่ผู้ใช้เพิ่ม
pub async fn merged(st: &S) -> Value {
    let mut secs = st.overview.as_array().cloned().unwrap_or_default();
    let Ok(c) = st.db.get().await else { return Value::Array(secs) };
    let hidden: Vec<String> = c.query("SELECT path FROM overview_hidden", &[]).await
        .map(|rs| rs.iter().map(|r| r.get(0)).collect()).unwrap_or_default();
    let added = c.query(
        "SELECT id,section,grp,name,path,ext,size,added_by,added_at,added_code FROM overview_items WHERE removed_at='' ORDER BY id", &[],
    ).await.unwrap_or_default();
    for sec in secs.iter_mut() {
        let key = sec["key"].as_str().unwrap_or("").to_string();
        let mut groups = sec["groups"].as_array().cloned().unwrap_or_default();
        for g in groups.iter_mut() {
            let items: Vec<Value> = g["items"].as_array().cloned().unwrap_or_default().into_iter()
                .filter(|it| !hidden.iter().any(|h| Some(h.as_str()) == it["path"].as_str())).collect();
            g["items"] = json!(items);
        }
        for r in added.iter().filter(|r| r.get::<_, String>(1) == key) {
            let grp: String = r.get(2);
            let ext: String = r.get(5);
            let at: String = r.get(8);
            let item = json!({
                "name": r.get::<_, String>(3), "path": r.get::<_, String>(4), "kind": kind_of(&ext),
                "inline": matches!(ext.as_str(), "pdf" | "jpg" | "jpeg" | "png"), "size": r.get::<_, i64>(6),
                "mtime": at.get(..10).unwrap_or(""), "added": true, "id": r.get::<_, i64>(0),
                "addedBy": r.get::<_, String>(7), "addedCode": r.get::<_, String>(9), "addedAt": at,
            });
            match groups.iter_mut().find(|g| g["label"].as_str() == Some(grp.as_str())) {
                Some(g) => g["items"].as_array_mut().unwrap().push(item),
                None => groups.push(json!({ "label": grp, "items": [item], "added": true })),
            }
        }
        let n: usize = groups.iter().map(|g| g["items"].as_array().map(|a| a.len()).unwrap_or(0)).sum();
        sec["groups"] = json!(groups);
        sec["count"] = json!(n);
    }
    Value::Array(secs)
}

/// GET /api/overview
pub async fn list(State(st): State<S>) -> Json<Value> { Json(merged(&st).await) }

fn clean_name(s: &str, max: usize) -> String {
    let t: String = s.chars().filter(|c| *c != '/' && *c != '\\' && !c.is_control()).collect();
    t.trim().trim_start_matches('.').chars().take(max).collect::<String>().trim().to_string()
}

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct AddReq { section: Option<String>, group: Option<String>, filename: Option<String>, dataBase64: Option<String> }

/// POST /api/overview/add — เพิ่มไฟล์ 1 ไฟล์เป็นรายการใหม่ในกลุ่ม (กลุ่มที่ยังไม่มี = สร้างกลุ่มใหม่)
pub async fn add(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<AddReq>) -> Response {
    if u.role == "viewer" { return err(StatusCode::FORBIDDEN, "บัญชีผู้อ่านอย่างเดียวเพิ่มไฟล์ไม่ได้"); }
    let section = b.section.unwrap_or_default();
    if !st.overview.as_array().map(|a| a.iter().any(|s| s["key"].as_str() == Some(section.as_str()))).unwrap_or(false) {
        return err(StatusCode::BAD_REQUEST, "ไม่พบหมวดนี้");
    }
    let group = clean_name(&b.group.unwrap_or_default(), 120);
    if group.is_empty() { return err(StatusCode::BAD_REQUEST, "ระบุชื่อกลุ่ม"); }
    let filename = clean_name(&b.filename.unwrap_or_default(), 200);
    let ext: String = filename.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    if filename.is_empty() || ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) || ext.len() > 8 {
        return err(StatusCode::BAD_REQUEST, "ชื่อไฟล์ต้องมีนามสกุล เช่น .docx .pdf");
    }
    let bytes = match crate::decode_upload_bytes(b.dataBase64) { Ok(x) => x, Err(r) => return r };
    let Ok(mut c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let Ok(tx) = c.transaction().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let now = now_iso();
    // จองเลขก่อนเพื่อใช้เป็นโฟลเดอร์ (ชื่อไฟล์ซ้ำกันได้ คนละรายการ)
    let id: i64 = match tx.query_one(
        "INSERT INTO overview_items(section,grp,name,path,ext,size,added_code,added_by,added_at) VALUES($1,$2,$3,'tmp:'||md5(random()::text),$4,$5,$6,$7,$8) RETURNING id",
        &[&section, &group, &filename, &ext, &(bytes.len() as i64), &u.emp_code, &u.name, &now],
    ).await { Ok(r) => r.get(0), Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")) };
    let rel = format!("storage/overview/{id}/{filename}");
    let (abs, _, _) = match resolve_overview_path(&st, &rel) { Ok(x) => x, Err(r) => return r };
    if let Some(dir) = abs.parent() { if fs::create_dir_all(dir).is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR, "สร้างโฟลเดอร์ไม่ได้"); } }
    if fs::write(&abs, &bytes).is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR, "เขียนไฟล์ไม่ได้"); }
    if tx.execute("UPDATE overview_items SET path=$1 WHERE id=$2", &[&rel, &id]).await.is_err() || tx.commit().await.is_err() {
        let _ = fs::remove_file(&abs);
        return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ");
    }
    let _ = crate::eform::audit(&c, &u, "overview_add", "overview_file", &rel, &format!("{section} / {group}")).await;
    Json(json!({ "ok": true, "id": id, "path": rel, "name": filename })).into_response()
}

#[derive(Deserialize)]
pub struct PathReq { path: Option<String>, name: Option<String>, group: Option<String> }

/// POST /api/overview/remove — นำออกจากรายการ (ไฟล์และเวอร์ชันยังเก็บไว้)
///   ไฟล์ที่ผู้ใช้เพิ่ม: ผู้เพิ่มเองหรือผู้อนุมัติ/ผู้ดูแล · รายการตั้งต้น: ผู้อนุมัติ/ผู้ดูแลเท่านั้น
pub async fn remove(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<PathReq>) -> Response {
    let rel = b.path.unwrap_or_default();
    if rel.is_empty() { return err(StatusCode::BAD_REQUEST, "ไม่ระบุไฟล์"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let now = now_iso();
    if let Ok(Some(r)) = c.query_opt("SELECT added_code FROM overview_items WHERE path=$1 AND removed_at=''", &[&rel]).await {
        let owner: String = r.get(0);
        if owner != u.emp_code && !is_manager(&u) { return err(StatusCode::FORBIDDEN, "นำออกได้เฉพาะผู้ที่เพิ่มไฟล์หรือผู้อนุมัติ"); }
        let _ = c.execute("UPDATE overview_items SET removed_at=$1, removed_by=$2 WHERE path=$3", &[&now, &u.name, &rel]).await;
    } else {
        if !is_manager(&u) { return err(StatusCode::FORBIDDEN, "นำรายการตั้งต้นออกได้เฉพาะผู้อนุมัติ/ผู้ดูแล"); }
        let listed = st.overview.as_array().into_iter().flatten()
            .flat_map(|s| s["groups"].as_array().cloned().unwrap_or_default())
            .flat_map(|g| g["items"].as_array().cloned().unwrap_or_default())
            .any(|it| it["path"].as_str() == Some(rel.as_str()));
        if !listed { return err(StatusCode::NOT_FOUND, "ไม่พบไฟล์ในรายการ"); }
        let _ = c.execute("INSERT INTO overview_hidden(path,hidden_by,hidden_at) VALUES($1,$2,$3) ON CONFLICT (path) DO NOTHING", &[&rel, &u.name, &now]).await;
    }
    let _ = crate::eform::audit(&c, &u, "overview_remove", "overview_file", &rel, "").await;
    Json(json!({ "ok": true })).into_response()
}

/// POST /api/overview/rename — เปลี่ยนชื่อที่แสดง / ย้ายกลุ่ม (เฉพาะไฟล์ที่ผู้ใช้เพิ่ม)
pub async fn rename(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<PathReq>) -> Response {
    let rel = b.path.unwrap_or_default();
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let Ok(Some(r)) = c.query_opt("SELECT added_code,name,grp FROM overview_items WHERE path=$1 AND removed_at=''", &[&rel]).await else {
        return err(StatusCode::NOT_FOUND, "แก้ชื่อได้เฉพาะไฟล์ที่เพิ่มในระบบ");
    };
    if r.get::<_, String>(0) != u.emp_code && !is_manager(&u) { return err(StatusCode::FORBIDDEN, "แก้ได้เฉพาะผู้ที่เพิ่มไฟล์หรือผู้อนุมัติ"); }
    let name = b.name.map(|n| clean_name(&n, 200)).filter(|n| !n.is_empty()).unwrap_or_else(|| r.get(1));
    let grp = b.group.map(|n| clean_name(&n, 120)).filter(|n| !n.is_empty()).unwrap_or_else(|| r.get(2));
    let _ = c.execute("UPDATE overview_items SET name=$1, grp=$2 WHERE path=$3", &[&name, &grp, &rel]).await;
    let _ = crate::eform::audit(&c, &u, "overview_rename", "overview_file", &rel, &format!("{name} / {grp}")).await;
    Json(json!({ "ok": true })).into_response()
}

/// iso-api overview-add <หมวด> <ชื่อกลุ่ม> <ไฟล์...> — เพิ่มไฟล์เข้าคลังภาพรวมจากเครื่อง server (ผู้เพิ่ม = ระบบ)
pub async fn cli_add(pool: &deadpool_postgres::Pool, docs_root: &std::path::Path, args: &[String]) -> i32 {
    let [section, group, files @ ..] = args else { eprintln!("ใช้: iso-api overview-add <หมวด: profile|role|swot|general> <ชื่อกลุ่ม> <ไฟล์...>"); return 2 };
    if files.is_empty() { eprintln!("ไม่ระบุไฟล์"); return 2; }
    let ov: Value = fs::read_to_string(docs_root.join("overview.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!([]));
    if !ov.as_array().map(|a| a.iter().any(|s| s["key"].as_str() == Some(section.as_str()))).unwrap_or(false) { eprintln!("ไม่พบหมวด {section}"); return 2; }
    let group = clean_name(group, 120);
    let Ok(c) = pool.get().await else { eprintln!("เชื่อมต่อฐานข้อมูลไม่ได้"); return 1 };
    if c.batch_execute(SCHEMA).await.is_err() { eprintln!("สร้างตารางไม่ได้"); return 1; }
    let mut rc = 0;
    for f in files {
        let p = std::path::Path::new(f);
        let name = clean_name(&p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), 200);
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
        let Ok(bytes) = fs::read(p) else { eprintln!("✖ อ่านไม่ได้: {f}"); rc = 1; continue };
        let dup = c.query_opt("SELECT id FROM overview_items WHERE section=$1 AND grp=$2 AND name=$3 AND size=$4 AND removed_at=''",
            &[section, &group, &name, &(bytes.len() as i64)]).await.ok().flatten();
        if dup.is_some() { println!("• มีอยู่แล้ว ข้าม: {name}"); continue; }
        let id: i64 = match c.query_one(
            "INSERT INTO overview_items(section,grp,name,path,ext,size,added_code,added_by,added_at) VALUES($1,$2,$3,'tmp:'||md5(random()::text),$4,$5,'','ระบบ',$6) RETURNING id",
            &[section, &group, &name, &ext, &(bytes.len() as i64), &now_iso()],
        ).await { Ok(r) => r.get(0), Err(e) => { eprintln!("✖ {name}: {e}"); rc = 1; continue } };
        let rel = format!("storage/overview/{id}/{name}");
        let abs = docs_root.join(&rel);
        let ok = abs.parent().map(|d| fs::create_dir_all(d).is_ok()).unwrap_or(false) && fs::write(&abs, &bytes).is_ok();
        if !ok || c.execute("UPDATE overview_items SET path=$1 WHERE id=$2", &[&rel, &id]).await.is_err() {
            let _ = c.execute("DELETE FROM overview_items WHERE id=$1", &[&id]).await;
            eprintln!("✖ เขียนไฟล์ไม่ได้: {name}"); rc = 1; continue;
        }
        println!("✔ {section} / {group} / {name}");
    }
    rc
}
