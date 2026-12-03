// ลิงก์ภายนอกบนเมนู (เช่น Google Sheets ของคลังสินค้า) — ผู้ดูแลระบบวาง/แก้ URL เอง · ทุกคนที่เข้าระบบเห็นและเปิดในแท็บใหม่
use crate::{eform::AuthUser, err, now_iso, S};
use axum::{
    extract::{Extension, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS app_links(
        id BIGSERIAL PRIMARY KEY, title TEXT NOT NULL, url TEXT NOT NULL, sort INT NOT NULL DEFAULT 0,
        updated_by TEXT NOT NULL DEFAULT '', updated_at TEXT NOT NULL DEFAULT '');";

const MAX_LINKS: usize = 20;

/// GET /api/links
pub async fn list(State(st): State<S>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let rows = c.query("SELECT title,url FROM app_links ORDER BY sort,id", &[]).await.unwrap_or_default();
    let items: Vec<Value> = rows.iter().map(|r| json!({ "title": r.get::<_, String>(0), "url": r.get::<_, String>(1) })).collect();
    Json(json!({ "items": items })).into_response()
}

#[derive(Deserialize)]
pub struct LinkIn { title: Option<String>, url: Option<String> }
#[derive(Deserialize)]
pub struct SaveReq { items: Vec<LinkIn> }

/// ตรวจ URL: ต้องเป็น https:// เท่านั้น (กันลิงก์ javascript:/data: บนเมนู)
pub(crate) fn clean_url(s: &str) -> Option<String> {
    let t = s.trim();
    if t.len() > 2000 || t.chars().any(|c| c.is_whitespace() || c.is_control()) { return None; }
    let rest = t.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || !host.contains('.') { return None; }
    Some(t.to_string())
}

fn clean_title(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(80).collect::<String>().trim().to_string()
}

/// PUT /api/links — ผู้ดูแลระบบบันทึกรายการลิงก์ทั้งชุด (ลำดับตามที่ส่งมา)
pub async fn save(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<SaveReq>) -> Response {
    if !crate::eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "เฉพาะผู้ดูแลระบบ"); }
    if b.items.len() > MAX_LINKS { return err(StatusCode::BAD_REQUEST, "ลิงก์ได้ไม่เกิน 20 รายการ"); }
    let mut items = vec![];
    for (i, l) in b.items.iter().enumerate() {
        let title = clean_title(l.title.as_deref().unwrap_or(""));
        let raw = l.url.as_deref().unwrap_or("").trim();
        if title.is_empty() && raw.is_empty() { continue; }
        if title.is_empty() { return err(StatusCode::BAD_REQUEST, &format!("ลิงก์ที่ {} ยังไม่มีชื่อ", i + 1)); }
        let Some(url) = clean_url(raw) else { return err(StatusCode::BAD_REQUEST, &format!("ลิงก์ \"{title}\" ต้องขึ้นต้นด้วย https://")) };
        items.push((title, url));
    }
    let Ok(mut c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let Ok(tx) = c.transaction().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ") };
    let now = now_iso();
    if tx.execute("DELETE FROM app_links", &[]).await.is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ"); }
    for (i, (title, url)) in items.iter().enumerate() {
        let sort = i as i32;
        if tx.execute("INSERT INTO app_links(title,url,sort,updated_by,updated_at) VALUES($1,$2,$3,$4,$5)", &[title, url, &sort, &u.name, &now]).await.is_err() {
            return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ");
        }
    }
    let detail = items.iter().map(|(t, u)| format!("{t} → {u}")).collect::<Vec<_>>().join(" | ");
    let _ = crate::eform::audit(&tx, &u, "links_save", "app_links", "menu", &detail).await;
    if tx.commit().await.is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ"); }
    Json(json!({ "ok": true, "items": items.iter().map(|(t, u)| json!({ "title": t, "url": u })).collect::<Vec<_>>() })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn url_rules() {
        assert!(clean_url("https://docs.google.com/spreadsheets/d/abc/edit#gid=0").is_some());
        assert!(clean_url("  https://docs.google.com/x  ").is_some());
        assert!(clean_url("http://docs.google.com/x").is_none());
        assert!(clean_url("javascript:alert(1)").is_none());
        assert!(clean_url("https://").is_none());
        assert!(clean_url("https://localhost/x").is_none());
        assert!(clean_url("https://a.com/x y").is_none());
    }
}
