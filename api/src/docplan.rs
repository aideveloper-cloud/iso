// เอกสารที่ต้องทำของแต่ละแผนก (แผนงาน) — ผู้อนุมัติ/ผู้ดูแลเพิ่มรายการที่ยังไม่ได้ขึ้นทะเบียน
//   แดชบอร์ดแสดงเป็น "ยังไม่ได้เริ่ม" จนกว่ารหัสนั้นจะขึ้นทะเบียน (manifest/ขึ้นทะเบียนจากเว็บ) แล้วนับเป็นเอกสารจริงเอง
use crate::{eform::AuthUser, err, now_iso, S};
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS doc_plans(
        id BIGSERIAL PRIMARY KEY, dept TEXT NOT NULL, code TEXT NOT NULL DEFAULT '', name TEXT NOT NULL,
        added_by TEXT NOT NULL DEFAULT '', added_at TEXT NOT NULL);";

fn is_manager(u: &AuthUser) -> bool { matches!(u.role.as_str(), "approver" | "admin") }

/// รหัสเอกสาร: ตัวพิมพ์ใหญ่ ตัวเลข - _ . เท่านั้น (ว่างได้ — ยังไม่ได้กำหนดรหัส)
pub(crate) fn clean_code(s: &str) -> Option<String> {
    let t = s.trim().to_uppercase();
    if t.len() > 40 || !t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) { return None; }
    Some(t)
}
fn clean_dept(s: &str) -> Option<String> {
    let t = s.trim().to_uppercase();
    if t.is_empty() || t.len() > 10 || !t.chars().all(|c| c.is_ascii_alphanumeric()) { return None; }
    Some(t)
}
fn clean_name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(200).collect::<String>().trim().to_string()
}

/// GET /api/doc-plans — รายการที่ยังไม่ขึ้นทะเบียน (ที่ขึ้นทะเบียนแล้วตัดออกอัตโนมัติ)
pub async fn list(State(st): State<S>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let rows = c.query("SELECT id,dept,code,name,added_by,added_at FROM doc_plans ORDER BY dept,code,id", &[]).await.unwrap_or_default();
    let items: Vec<Value> = rows.iter()
        .filter(|r| { let code: String = r.get(2); code.is_empty() || !st.by_code.contains_key(&code) })
        .map(|r| json!({ "id": r.get::<_, i64>(0), "dept": r.get::<_, String>(1), "code": r.get::<_, String>(2), "name": r.get::<_, String>(3),
            "addedBy": r.get::<_, String>(4), "addedAt": r.get::<_, String>(5) }))
        .collect();
    Json(json!({ "items": items })).into_response()
}

#[derive(Deserialize)]
pub struct AddReq { dept: Option<String>, code: Option<String>, name: Option<String> }

/// POST /api/doc-plans — เพิ่มเอกสารที่ต้องทำ
pub async fn add(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<AddReq>) -> Response {
    if !is_manager(&u) { return err(StatusCode::FORBIDDEN, "เฉพาะผู้อนุมัติหรือผู้ดูแลระบบ"); }
    let Some(dept) = clean_dept(b.dept.as_deref().unwrap_or("")) else { return err(StatusCode::BAD_REQUEST, "เลือกแผนก") };
    let Some(code) = clean_code(b.code.as_deref().unwrap_or("")) else { return err(StatusCode::BAD_REQUEST, "รหัสเอกสารใช้ได้เฉพาะ A-Z 0-9 - _ .") };
    let name = clean_name(b.name.as_deref().unwrap_or(""));
    if name.is_empty() { return err(StatusCode::BAD_REQUEST, "ระบุชื่อเอกสาร"); }
    if !code.is_empty() && st.by_code.contains_key(&code) { return err(StatusCode::CONFLICT, &format!("{code} ขึ้นทะเบียนแล้ว — นับในสถานะอยู่แล้ว")); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if !code.is_empty() {
        if let Ok(Some(_)) = c.query_opt("SELECT 1 FROM doc_plans WHERE code=$1", &[&code]).await {
            return err(StatusCode::CONFLICT, &format!("{code} อยู่ในรายการที่ต้องทำแล้ว"));
        }
    }
    let row = match c.query_one("INSERT INTO doc_plans(dept,code,name,added_by,added_at) VALUES($1,$2,$3,$4,$5) RETURNING id",
        &[&dept, &code, &name, &u.name, &now_iso()]).await { Ok(r) => r, Err(_) => return err(StatusCode::INTERNAL_SERVER_ERROR, "บันทึกไม่สำเร็จ") };
    let id: i64 = row.get(0);
    let _ = crate::eform::audit(&c, &u, "plan_add", "doc_plan", &id.to_string(), &format!("{dept} {code} {name}")).await;
    Json(json!({ "ok": true, "id": id })).into_response()
}

/// DELETE /api/doc-plans/:id
pub async fn remove(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    if !is_manager(&u) { return err(StatusCode::FORBIDDEN, "เฉพาะผู้อนุมัติหรือผู้ดูแลระบบ"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let Ok(Some(r)) = c.query_opt("DELETE FROM doc_plans WHERE id=$1 RETURNING dept,code,name", &[&id]).await else { return err(StatusCode::NOT_FOUND, "ไม่พบรายการ") };
    let detail = format!("{} {} {}", r.get::<_, String>(0), r.get::<_, String>(1), r.get::<_, String>(2));
    let _ = crate::eform::audit(&c, &u, "plan_remove", "doc_plan", &id.to_string(), &detail).await;
    Json(json!({ "ok": true })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn code_and_dept_rules() {
        assert_eq!(clean_code(" wi-pd-07 ").as_deref(), Some("WI-PD-07"));
        assert_eq!(clean_code("").as_deref(), Some(""));
        assert!(clean_code("FM PD 1").is_none());
        assert!(clean_code("FM/../x").is_none());
        assert_eq!(clean_dept("pd").as_deref(), Some("PD"));
        assert!(clean_dept("").is_none());
        assert!(clean_dept("P D").is_none());
    }
}
