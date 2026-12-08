//! สต็อก/สถานะการสั่งผลิต — ดึงจาก Google Sheets (แชร์แบบใครมีลิงก์ดูได้) มาแสดงในระบบแบบอ่านอย่างเดียว
//! แก้ข้อมูลที่ชีตเหมือนเดิม ระบบดึงใหม่ทุก 5 นาที (หรือกด "ดึงใหม่") — ไม่เก็บลงฐานข้อมูล
//! ชีตตั้งได้ด้วย env PRODUCTION_SHEET_ID (ค่าเริ่มต้น = "รายงานสถานะการสั่งผลิต")
use crate::eform::{self, AuthUser};
use crate::{err, now_iso, S};
use axum::{extract::{Query, State}, http::StatusCode, response::{IntoResponse, Response}, Extension, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const DEFAULT_SHEET: &str = "1_7qqZCkTQI13ljPfIqOpra1KnUx2KfGGuDDczQXoRMU";
/// ผู้เห็นเมนู: ผู้ดูแลระบบ + แผนกคลังสินค้า (WH) เห็นเสมอ · แผนก/บุคคลอื่นผู้ดูแลกำหนดเพิ่ม (kind = dept | user)
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS prodsheet_access(
  kind TEXT NOT NULL,
  value TEXT NOT NULL,
  PRIMARY KEY(kind, value));
";
const ALWAYS_DEPT: &str = "WH";

pub async fn can_view(c: &impl deadpool_postgres::GenericClient, u: &AuthUser) -> bool {
    if eform::is_admin(&u.role) || u.dept == ALWAYS_DEPT { return true; }
    c.query_opt("SELECT 1 FROM prodsheet_access WHERE (kind='dept' AND value=$1) OR (kind='user' AND value=$2) LIMIT 1", &[&u.dept, &u.emp_code])
        .await.ok().flatten().is_some()
}

const TTL: Duration = Duration::from_secs(300);

fn sheet_id() -> String {
    std::env::var("PRODUCTION_SHEET_ID").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| DEFAULT_SHEET.into())
}

struct Cache { at: Instant, fetched: String, data: Value }
fn cache() -> &'static Mutex<Option<Cache>> { static C: OnceLock<Mutex<Option<Cache>>> = OnceLock::new(); C.get_or_init(|| Mutex::new(None)) }

/// แยก CSV (รองรับเครื่องหมายคำพูด และขึ้นบรรทัดใหม่ในช่อง)
pub(crate) fn parse_csv(s: &str) -> Vec<Vec<String>> {
    let mut rows = vec![];
    let mut row = vec![];
    let mut cell = String::new();
    let mut q = false;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if q {
            if c == '"' { if it.peek() == Some(&'"') { cell.push('"'); it.next(); } else { q = false; } } else { cell.push(c); }
            continue;
        }
        match c {
            '"' => q = true,
            ',' => row.push(std::mem::take(&mut cell)),
            '\r' => {}
            '\n' => { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); rows.push(row); }
    rows
}

fn clean(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

/// แปลงตารางหนึ่งแท็บ → { title, updated, notes[], columns[], rows:[{cells[], group}] }
/// หัวตาราง = แถวแรกที่ช่องแรกเป็น "ลำดับ" หรือ "รายการสินค้า" · คอลัมน์ที่หัวว่างตัดทิ้ง (ข้อความในนั้นเก็บเป็นหมายเหตุ)
/// หัว "เริ่ม/เสร็จ" เติมชื่อขั้นตอนจากแถวบน (เช่น "ขั้นตอน การตัด · เริ่ม") · แถวที่มีแค่ช่องแรก = หัวกลุ่ม
pub(crate) fn shape(name: &str, rows: &[Vec<String>]) -> Value {
    let Some(h) = rows.iter().position(|r| r.first().map(|c| { let c = clean(c); c == "ลำดับ" || c.starts_with("รายการสินค้า") }).unwrap_or(false)) else {
        return json!({ "title": name, "updated": "", "notes": [], "columns": [], "rows": [] });
    };
    let pre = &rows[..h];
    let head: Vec<String> = rows[h].iter().map(|c| clean(c)).collect();
    let mut notes: Vec<String> = vec![];
    let mut updated = String::new();
    let mut title = String::new();
    for r in pre {
        let cells: Vec<String> = r.iter().map(|c| clean(c)).filter(|c| !c.is_empty()).collect();
        if let Some(i) = cells.iter().position(|c| c.starts_with("อัพเดท") || c.starts_with("อัปเดต")) {
            if updated.is_empty() { updated = cells[i..].iter().take(2).cloned().collect::<Vec<_>>().join(" "); }
        } else if title.is_empty() && cells.len() == 1 && cells[0].chars().count() > 8 {
            title = cells[0].clone();
        }
    }
    // ชื่อขั้นตอนจากแถวก่อนหัวตาราง (เฉพาะคอลัมน์ที่หัวเป็น เริ่ม/เสร็จ)
    let stage_row: Vec<String> = pre.last().map(|r| r.iter().map(|c| clean(c)).collect()).unwrap_or_default();
    let mut cols: Vec<(usize, String)> = vec![];
    for (i, hd) in head.iter().enumerate() {
        if hd.is_empty() { continue; }
        let mut label = hd.clone();
        if hd == "เริ่ม" || hd == "เสร็จ" {
            if let Some(st) = (0..=i).rev().filter_map(|j| stage_row.get(j)).find(|s| !s.is_empty() && !s.starts_with("อัพเดท") && !s.chars().any(|c| c.is_ascii_digit())) {
                label = format!("{} · {}", st.trim_start_matches("ขั้นตอน").trim(), hd);
            }
        }
        cols.push((i, label));
    }
    let mut out = vec![];
    for r in &rows[h + 1..] {
        for (i, c) in r.iter().enumerate() {
            let c = clean(c);
            if !c.is_empty() && head.get(i).map(|x| x.is_empty()).unwrap_or(true) && !notes.contains(&c) { notes.push(c); }
        }
        let cells: Vec<String> = cols.iter().map(|(i, _)| r.get(*i).map(|c| c.trim().to_string()).unwrap_or_default()).collect();
        let filled = cells.iter().filter(|c| !c.is_empty()).count();
        if filled == 0 { continue; }
        let group = filled == 1 && !cells[0].is_empty() && cols.len() > 2;
        out.push(json!({ "cells": cells, "group": group }));
    }
    json!({ "title": if title.is_empty() { name.trim().to_string() } else { title }, "updated": updated, "notes": notes,
            "columns": cols.into_iter().map(|(_, l)| l).collect::<Vec<_>>(), "rows": out })
}

/// รายชื่อแท็บ (ชื่อ, gid) จากหน้า htmlview ของชีต
fn tab_list(html: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = html;
    while let Some(p) = rest.find("items.push({name: \"") {
        rest = &rest[p + 19..];
        let Some(e) = rest.find('"') else { break };
        let name = rest[..e].replace("\\/", "/");
        let name = unescape_js(&name);
        let Some(g) = rest.find("gid: \"") else { break };
        let after = &rest[g + 6..];
        let Some(ge) = after.find('"') else { break };
        out.push((name, after[..ge].to_string()));
        rest = &after[ge..];
    }
    out
}

fn unescape_js(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' && it.peek() == Some(&'u') {
            it.next();
            let hex: String = (0..4).filter_map(|_| it.next()).collect();
            if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) { o.push(ch); continue; }
            o.push_str(&hex);
        } else { o.push(c); }
    }
    o
}

async fn fetch_all() -> Result<Value, String> {
    let id = sheet_id();
    let cl = reqwest::Client::builder().timeout(Duration::from_secs(30)).build().map_err(|e| e.to_string())?;
    let base = format!("https://docs.google.com/spreadsheets/d/{id}");
    let html = cl.get(format!("{base}/htmlview")).send().await.map_err(|e| format!("เชื่อมต่อ Google Sheets ไม่ได้: {e}"))?;
    if !html.status().is_success() { return Err(format!("เปิดชีตไม่ได้ (HTTP {}) — ตรวจว่าแชร์แบบ \"ทุกคนที่มีลิงก์ดูได้\"", html.status().as_u16())); }
    let html = html.text().await.map_err(|e| e.to_string())?;
    let mut tabs = tab_list(&html);
    if tabs.is_empty() { tabs.push(("ชีต".into(), "0".into())); }
    let sheet_title = html.split("<title>").nth(1).and_then(|s| s.split("</title>").next())
        .map(|t| { let t = t.trim(); t.rsplit_once(" - Google").map(|(a, _)| a).unwrap_or(t).trim().to_string() }).unwrap_or_default();
    let mut out = vec![];
    for (name, gid) in tabs {
        let r = cl.get(format!("{base}/export?format=csv&gid={gid}")).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() { continue; }
        let body = r.text().await.map_err(|e| e.to_string())?;
        let mut t = shape(&name, &parse_csv(&body));
        t["name"] = json!(name.trim());
        t["gid"] = json!(gid);
        out.push(t);
    }
    Ok(json!({ "title": sheet_title, "url": format!("{base}/edit"), "tabs": out }))
}

#[derive(Deserialize)]
pub struct Q { refresh: Option<String> }

/// GET /api/production-sheet[?refresh=1] — ทุกคนที่ login ดูได้ · เก็บไว้ 5 นาที · ดึงไม่ได้ส่งข้อมูลรอบก่อนพร้อมคำเตือน
pub async fn get_sheet(State(st): State<S>, Extension(u): Extension<AuthUser>, Query(q): Query<Q>) -> Response {
    let Ok(db) = st.db.get().await else { return err(StatusCode::SERVICE_UNAVAILABLE, "ฐานข้อมูลไม่พร้อม") };
    if !can_view(&db, &u).await { return err(StatusCode::FORBIDDEN, "ยังไม่มีสิทธิ์ดูสต็อก/สั่งผลิต — ติดต่อผู้ดูแลระบบ"); }
    drop(db);
    let force = q.refresh.is_some();
    let mut c = cache().lock().await;
    if let Some(ca) = c.as_ref() {
        if !force && ca.at.elapsed() < TTL { return Json(json!({ "fetchedAt": ca.fetched, "data": ca.data })).into_response(); }
        // กดดึงใหม่ถี่ ๆ ไม่ต้องยิง Google ซ้ำภายใน 15 วินาที
        if force && ca.at.elapsed() < Duration::from_secs(15) { return Json(json!({ "fetchedAt": ca.fetched, "data": ca.data })).into_response(); }
    }
    match fetch_all().await {
        Ok(data) => {
            let fetched = now_iso();
            *c = Some(Cache { at: Instant::now(), fetched: fetched.clone(), data: data.clone() });
            Json(json!({ "fetchedAt": fetched, "data": data })).into_response()
        }
        Err(e) => match c.as_ref() {
            Some(ca) => Json(json!({ "fetchedAt": ca.fetched, "data": ca.data, "warning": format!("ดึงข้อมูลล่าสุดไม่ได้ แสดงข้อมูลรอบก่อน — {e}") })).into_response(),
            None => err(StatusCode::BAD_GATEWAY, &e),
        },
    }
}

/// GET /api/production-sheet/access — ผู้ดูแลระบบ: แผนก/บุคคลที่ให้สิทธิ์เห็นเพิ่ม
pub async fn access_get(State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "กำหนดสิทธิ์ได้เฉพาะผู้ดูแลระบบ"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::SERVICE_UNAVAILABLE, "ฐานข้อมูลไม่พร้อม") };
    let rows = c.query("SELECT a.kind, a.value, COALESCE(e.name_th,''), COALESCE(e.dept,'') FROM prodsheet_access a LEFT JOIN employees e ON a.kind='user' AND e.emp_code=a.value ORDER BY a.kind, a.value", &[]).await.unwrap_or_default();
    let depts: Vec<String> = rows.iter().filter(|r| r.get::<_, String>(0) == "dept").map(|r| r.get(1)).collect();
    let users: Vec<Value> = rows.iter().filter(|r| r.get::<_, String>(0) == "user")
        .map(|r| json!({ "empCode": r.get::<_, String>(1), "name": r.get::<_, String>(2), "dept": r.get::<_, String>(3) })).collect();
    Json(json!({ "always": ALWAYS_DEPT, "depts": depts, "users": users })).into_response()
}

#[derive(Deserialize)]
pub struct AccessReq { depts: Vec<String>, users: Vec<String> }

/// PUT /api/production-sheet/access — ผู้ดูแลระบบบันทึกรายการสิทธิ์ทั้งชุด
pub async fn access_save(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<AccessReq>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "กำหนดสิทธิ์ได้เฉพาะผู้ดูแลระบบ"); }
    let Ok(mut c) = st.db.get().await else { return err(StatusCode::SERVICE_UNAVAILABLE, "ฐานข้อมูลไม่พร้อม") };
    let mut depts: Vec<String> = b.depts.iter().map(|d| d.trim().to_uppercase()).filter(|d| !d.is_empty() && d != ALWAYS_DEPT).collect();
    let mut users: Vec<String> = b.users.iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    depts.sort(); depts.dedup(); users.sort(); users.dedup();
    let Ok(tx) = c.transaction().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่ได้") };
    let _ = tx.execute("DELETE FROM prodsheet_access", &[]).await;
    for d in &depts { let _ = tx.execute("INSERT INTO prodsheet_access(kind,value) VALUES('dept',$1) ON CONFLICT DO NOTHING", &[d]).await; }
    for e in &users { let _ = tx.execute("INSERT INTO prodsheet_access(kind,value) VALUES('user',$1) ON CONFLICT DO NOTHING", &[e]).await; }
    let detail = format!("แผนก: {} · บุคคล: {}", if depts.is_empty() { "-".into() } else { depts.join(", ") }, if users.is_empty() { "-".into() } else { users.join(", ") });
    let _ = eform::audit(&tx, &u, "prodsheet_access", "prodsheet", "access", &detail).await;
    if tx.commit().await.is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่ได้"); }
    access_get(State(st), Extension(u)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_stock_and_order_tabs() {
        let stock = "รายการสินค้า,คงเหลือสุทธิ,จำนวนสั่งผลิต,วันสั่งผลิต,,\n,,,,พี่ปอน,ผู้รับผิดชอบ\nV-Shape ลวด 6 มม.,,,, update 30-11-69,\nV-Shape 2.4x2.4 ม. (6 มม.),74,,,,\n";
        let v = shape("Stock", &parse_csv(stock));
        assert_eq!(v["columns"].as_array().unwrap().len(), 4);
        assert_eq!(v["rows"][0]["group"], true);
        assert_eq!(v["rows"][1]["cells"][1], "74");
        assert!(v["notes"].as_array().unwrap().iter().any(|n| n == "update 30-11-69"));
        let order = "วันที่ ,,,,,,\n ,,อัพเดท 16:00น.,\"Dec 8, 2026\",ขั้นตอน การตัด,,\nลำดับ,เลขที่,สถานะ,\"จำนวน\nสั่งผลิต\",เริ่ม,เสร็จ,\n1,ข.5,สำเร็จ,100,1/1,2/1,\n";
        let v = shape("order", &parse_csv(order));
        assert_eq!(v["updated"], "อัพเดท 16:00น. Dec 8, 2026");
        assert_eq!(v["columns"][3], "จำนวน สั่งผลิต");
        assert_eq!(v["columns"][4], "การตัด · เริ่ม");
        assert_eq!(v["columns"][5], "การตัด · เสร็จ");
        assert_eq!(v["rows"][0]["group"], false);
    }
}
