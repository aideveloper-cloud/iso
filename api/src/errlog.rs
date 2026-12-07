// บันทึก error ของ API — ทุกคำตอบที่ status >= 400 และเหตุขัดข้องที่ตอบ 200 แต่ล้มเหลว (เช่น callback ตัวแก้ไขเอกสาร)
//   เขียน 1 บรรทัด JSON ต่อเหตุการณ์ ลง stderr (docker logs) และไฟล์ <DOCS_ROOT>/logs/api-errors-YYYY-MM.log
//   ไฟล์อยู่ในโฟลเดอร์ข้อมูล จึงไม่หายตอน deploy ใหม่ · ไม่เก็บเนื้อหาคำขอ (กัน PIN/ไฟล์หลุดลง log)
use crate::{eform::AuthUser, S};
use axum::{body::Body, extract::{Request, State}, middleware::Next, response::Response};
use serde_json::{json, Value};
use std::io::Write;

/// ส่งต่อผู้ใช้ที่ login แล้วจากชั้นใน (หลัง require_auth) ออกมาให้ชั้นนอกรู้ว่าใครเรียก
pub async fn tag_user(req: Request, next: Next) -> Response {
    let u = req.extensions().get::<AuthUser>().map(|u| (u.emp_code.clone(), u.name.clone()));
    let mut res = next.run(req).await;
    if let Some(u) = u { res.extensions_mut().insert(Who(u.0, u.1)); }
    res
}
#[derive(Clone)]
struct Who(String, String);

/// ชั้นนอกสุด: เห็นทุกคำตอบ รวม 401 จากการตรวจ login
pub async fn log_errors(State(st): State<S>, req: Request, next: Next) -> Response {
    let method = req.method().to_string();
    let path = redact(req.uri().path(), req.uri().query());
    let t0 = std::time::Instant::now();
    let res = next.run(req).await;
    let status = res.status().as_u16();
    if status < 400 { return res; }
    let ms = t0.elapsed().as_millis() as u64;
    let who = res.extensions().get::<Who>().cloned();
    // อ่านข้อความ error จาก JSON {"error": "..."} (ตัวเล็กเท่านั้น) แล้วประกอบคำตอบคืนเหมือนเดิม
    let small = res.headers().get("content-type").and_then(|v| v.to_str().ok()).map(|c| c.contains("json") || c.starts_with("text/")).unwrap_or(false);
    let (res, msg) = if small {
        let (parts, body) = res.into_parts();
        match axum::body::to_bytes(body, 16 * 1024).await {
            Ok(b) => {
                let msg = serde_json::from_slice::<Value>(&b).ok().and_then(|v| v["error"].as_str().map(String::from))
                    .unwrap_or_else(|| String::from_utf8_lossy(&b).chars().take(300).collect());
                (Response::from_parts(parts, Body::from(b)), msg)
            }
            Err(_) => (Response::from_parts(parts, Body::from("")), "(อ่านข้อความไม่ได้)".into()),
        }
    } else { (res, String::new()) };
    write(&st, json!({
        "status": status, "method": method, "path": path, "ms": ms, "error": msg,
        "user": who.as_ref().map(|w| format!("{} {}", w.0, w.1)).unwrap_or_default(),
    }));
    res
}

/// เหตุขัดข้องที่ไม่ได้ตอบเป็น status error (เช่น ONLYOFFICE callback ตอบ {"error":1})
pub fn note(st: &S, source: &str, msg: &str) {
    write(st, json!({ "status": 0, "source": source, "error": msg }));
}

fn write(st: &S, mut v: Value) {
    let now = chrono::Local::now();
    v["at"] = json!(now.format("%Y-%m-%d %H:%M:%S").to_string());
    let line = v.to_string();
    eprintln!("  ⚠ API {line}");
    let dir = st.docs_root.join("logs");
    if std::fs::create_dir_all(&dir).is_err() { return; }
    let file = dir.join(format!("api-errors-{}.log", now.format("%Y-%m")));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) { let _ = writeln!(f, "{line}"); }
}

/// ตัดโทเคนลับออกจาก path (/api/public/<ชนิด>/<โทเคน>) และค่าใน query ที่อาจเป็นความลับ
fn redact(path: &str, query: Option<&str>) -> String {
    let mut p = path.to_string();
    if let Some(rest) = path.strip_prefix("/api/public/") {
        if let Some((kind, _)) = rest.split_once('/') { p = format!("/api/public/{kind}/…"); }
    }
    let p: String = p.chars().take(300).collect();
    match query {
        Some(q) if !q.is_empty() => {
            let q: Vec<String> = q.split('&').map(|kv| match kv.split_once('=') {
                Some((k, _)) if matches!(k.to_lowercase().as_str(), "token" | "pin" | "key" | "secret" | "code_verifier" | "access_token") => format!("{k}=…"),
                _ => kv.to_string(),
            }).collect();
            format!("{p}?{}", q.join("&").chars().take(300).collect::<String>())
        }
        _ => p,
    }
}

#[cfg(test)]
mod tests {
    use super::redact;
    #[test]
    fn hides_tokens() {
        assert_eq!(redact("/api/public/edit/abc123", None), "/api/public/edit/…");
        assert_eq!(redact("/api/overview/pdf", Some("path=x.pdf&token=s3cret")), "/api/overview/pdf?path=x.pdf&token=…");
        assert_eq!(redact("/api/docs/QP-01/pdf", Some("v=2")), "/api/docs/QP-01/pdf?v=2");
    }
}
