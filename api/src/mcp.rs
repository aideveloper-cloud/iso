// ช่องทางสั่งงานจาก ChatGPT / OpenAI Dots — MCP server (Streamable HTTP, JSON-RPC) + OAuth 2.1 (PKCE, Dynamic Client Registration)
//   ChatGPT → Plugins → Add custom MCP server → https://iso.kgarden.co.th/mcp → ผู้ใช้ล็อกอินด้วยรหัสพนักงาน + PIN ของตนเอง
//   เครื่องมือชุดเดียวกับแชทในระบบ (aichat::run_tool) ด้วยสิทธิ์ของผู้ใช้คนนั้น · การแก้ไขข้อมูลเป็นแบบ "เสนอ" เท่านั้น
//   ผู้ใช้ต้องเปิดลิงก์มายืนยันในระบบ ISO เอง (aiact.rs) — Dots ที่ทำงานเบื้องหลังจึงบันทึกข้อมูลเองไม่ได้
use crate::eform::{self, AuthUser};
use crate::{now_iso, sha256_hex, S};
use axum::{
    extract::{Form, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    Json,
};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS oauth_clients(
  client_id TEXT PRIMARY KEY,
  name TEXT NOT NULL DEFAULT '',
  redirect_uris TEXT NOT NULL,
  created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS oauth_codes(
  code_hash TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  emp_code TEXT NOT NULL,
  redirect_uri TEXT NOT NULL,
  challenge TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  used BOOLEAN NOT NULL DEFAULT false);
CREATE TABLE IF NOT EXISTS oauth_tokens(
  token_hash TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  client_id TEXT NOT NULL,
  emp_code TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  revoked BOOLEAN NOT NULL DEFAULT false,
  created_at TEXT NOT NULL,
  last_used TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS idx_oauth_tok_emp ON oauth_tokens(emp_code, kind);
";

const ACCESS_SECS: i64 = 3600;
const REFRESH_DAYS: i64 = 30;
const CODE_SECS: i64 = 300;

fn base() -> String {
    std::env::var("APP_URL").ok().map(|u| u.trim().trim_end_matches('/').to_string()).filter(|u| !u.is_empty()).unwrap_or_else(|| "https://iso.kgarden.co.th".into())
}
fn hash(t: &str) -> String { sha256_hex(format!("iso-oauth:{t}").as_bytes()) }
fn after(secs: i64) -> String { (chrono::Utc::now() + chrono::Duration::seconds(secs)).to_rfc3339() }
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;") }
fn oerr(code: StatusCode, e: &str, desc: &str) -> Response { (code, Json(json!({ "error": e, "error_description": desc }))).into_response() }

// ---------- OAuth metadata ----------

/// GET /.well-known/oauth-protected-resource[/mcp] (RFC 9728)
pub async fn resource_meta() -> Response {
    let b = base();
    Json(json!({ "resource": format!("{b}/mcp"), "authorization_servers": [b], "scopes_supported": ["iso"], "bearer_methods_supported": ["header"],
        "resource_name": "ระบบควบคุมเอกสาร ISO 9001 (K Garden)" })).into_response()
}

/// GET /.well-known/oauth-authorization-server (RFC 8414)
pub async fn auth_meta() -> Response {
    let b = base();
    Json(json!({
        "issuer": b, "authorization_endpoint": format!("{b}/oauth/authorize"), "token_endpoint": format!("{b}/oauth/token"),
        "registration_endpoint": format!("{b}/oauth/register"), "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"], "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"], "scopes_supported": ["iso"],
    })).into_response()
}

fn redirect_ok(u: &str) -> bool {
    u.starts_with("https://") || u.starts_with("http://localhost") || u.starts_with("http://127.0.0.1")
}

/// POST /oauth/register — Dynamic Client Registration (RFC 7591) · public client (PKCE, ไม่มี secret)
pub async fn register(State(st): State<S>, Json(b): Json<Value>) -> Response {
    let uris: Vec<String> = b["redirect_uris"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str()).map(|x| x.to_string()).collect();
    if uris.is_empty() || uris.len() > 10 || !uris.iter().all(|u| redirect_ok(u) && u.len() < 500) {
        return oerr(StatusCode::BAD_REQUEST, "invalid_redirect_uri", "redirect_uris ต้องเป็น https");
    }
    let name: String = b["client_name"].as_str().unwrap_or("ChatGPT").chars().take(80).collect();
    let id = format!("iso-{}", &eform::new_token("oauth-client")[..24]);
    let Ok(c) = st.db.get().await else { return oerr(StatusCode::INTERNAL_SERVER_ERROR, "server_error", "db") };
    if c.execute("INSERT INTO oauth_clients(client_id,name,redirect_uris,created_at) VALUES($1,$2,$3,$4)", &[&id, &name, &json!(uris).to_string(), &now_iso()]).await.is_err() {
        return oerr(StatusCode::INTERNAL_SERVER_ERROR, "server_error", "db");
    }
    (StatusCode::CREATED, Json(json!({ "client_id": id, "client_name": name, "redirect_uris": uris, "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"], "token_endpoint_auth_method": "none", "client_id_issued_at": chrono::Utc::now().timestamp() }))).into_response()
}

async fn client(st: &S, id: &str) -> Option<(String, Vec<String>)> {
    let c = st.db.get().await.ok()?;
    let r = c.query_opt("SELECT name,redirect_uris FROM oauth_clients WHERE client_id=$1", &[&id]).await.ok()??;
    Some((r.get(0), serde_json::from_str(&r.get::<_, String>(1)).unwrap_or_default()))
}

#[derive(Deserialize, Default)]
pub struct AuthQ {
    #[serde(default)] response_type: String, #[serde(default)] client_id: String, #[serde(default)] redirect_uri: String,
    #[serde(default)] state: String, #[serde(default)] code_challenge: String, #[serde(default)] code_challenge_method: String,
    #[serde(default)] scope: String, #[serde(default)] resource: String,
    #[serde(default)] emp_code: String, #[serde(default)] pin: String,
}

fn page(q: &AuthQ, client_name: &str, error: &str) -> Response {
    let host = q.redirect_uri.split('/').nth(2).unwrap_or("");
    let hidden: String = [("response_type", &q.response_type), ("client_id", &q.client_id), ("redirect_uri", &q.redirect_uri), ("state", &q.state),
        ("code_challenge", &q.code_challenge), ("code_challenge_method", &q.code_challenge_method), ("scope", &q.scope), ("resource", &q.resource)]
        .iter().map(|(k, v)| format!("<input type=\"hidden\" name=\"{k}\" value=\"{}\">", esc(v))).collect();
    let html = format!(r#"<!doctype html><html lang="th"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>เชื่อมต่อระบบ ISO</title><style>
body{{font-family:-apple-system,"Segoe UI",Tahoma,sans-serif;background:#f3f5f9;margin:0;display:flex;min-height:100vh;align-items:center;justify-content:center;color:#1c2434}}
.box{{background:#fff;border:1px solid #dfe4ec;border-radius:12px;padding:28px;width:min(400px,calc(100vw - 32px));box-shadow:0 8px 30px rgba(20,40,80,.08)}}
h1{{font-size:19px;margin:0 0 6px}}p{{font-size:14px;line-height:1.6;color:#4a5568;margin:8px 0}}ul{{font-size:13.5px;line-height:1.7;color:#4a5568;padding-left:20px}}
label{{display:block;font-size:13px;font-weight:600;margin:14px 0 4px}}input[type=text],input[type=password]{{width:100%;box-sizing:border-box;padding:10px;border:1px solid #cfd6e2;border-radius:8px;font-size:15px}}
button{{margin-top:18px;width:100%;padding:11px;border:0;border-radius:8px;background:#163a70;color:#fff;font-size:15px;font-weight:600;cursor:pointer}}
.err{{background:#fdecec;color:#a61b1b;padding:8px 10px;border-radius:8px;font-size:13.5px;margin-top:10px}}.mut{{font-size:12px;color:#718096}}
</style></head><body><form class="box" method="post" action="/oauth/authorize">
<h1>เชื่อมต่อระบบควบคุมเอกสาร ISO</h1>
<p><b>{name}</b> ({host}) ขอเข้าใช้ระบบ ISO ในนามของคุณ:</p>
<ul><li>อ่านเอกสาร งานค้าง และข้อมูลที่คุณมีสิทธิ์เห็น</li><li>เสนอการแก้ไขข้อมูล — <b>ยังไม่บันทึก</b> จนกว่าคุณเปิดลิงก์มากด "ยืนยันบันทึก" ในระบบ ISO เอง</li><li>ทำแทนไม่ได้: อนุมัติ ลงนาม รับทราบเอกสาร</li></ul>
{err}{hidden}
<label for="u">รหัสพนักงาน</label><input id="u" type="text" name="emp_code" value="{emp}" autocomplete="username" required>
<label for="p">PIN 6 หลัก</label><input id="p" type="password" name="pin" inputmode="numeric" maxlength="6" autocomplete="current-password" required>
<button type="submit">อนุญาตและเชื่อมต่อ</button>
<p class="mut">ยกเลิกการเชื่อมต่อได้ทุกเมื่อในระบบ ISO · ทุกคำสั่งถูกบันทึกในบันทึกการใช้งาน</p>
</form></body></html>"#,
        name = esc(client_name), host = esc(host), err = if error.is_empty() { String::new() } else { format!("<div class=\"err\">{}</div>", esc(error)) },
        emp = esc(&q.emp_code), hidden = hidden);
    ([(header::X_FRAME_OPTIONS, "DENY"), (header::CACHE_CONTROL, "no-store")], Html(html)).into_response()
}

/// ตรวจคำขอ authorize ก่อนแสดงหน้า/ออก code — ผิด client/redirect ห้าม redirect กลับ (กัน open redirect)
async fn check_req(st: &S, q: &AuthQ) -> Result<String, Response> {
    let bad = |m: &str| (StatusCode::BAD_REQUEST, Html(format!("<p style=\"font-family:sans-serif;padding:20px\">คำขอเชื่อมต่อไม่ถูกต้อง: {}</p>", esc(m)))).into_response();
    let Some((name, uris)) = client(st, &q.client_id).await else { return Err(bad("ไม่รู้จัก client_id — ให้ลบแล้วเพิ่มการเชื่อมต่อใหม่")) };
    if !uris.contains(&q.redirect_uri) { return Err(bad("redirect_uri ไม่ตรงกับที่ลงทะเบียน")); }
    if q.response_type != "code" { return Err(bad("รองรับเฉพาะ response_type=code")); }
    if q.code_challenge.len() < 43 || q.code_challenge_method != "S256" { return Err(bad("ต้องใช้ PKCE (S256)")); }
    Ok(name)
}

/// GET /oauth/authorize — หน้าเข้าสู่ระบบเพื่ออนุญาต
pub async fn authorize_page(State(st): State<S>, Query(q): Query<AuthQ>) -> Response {
    match check_req(&st, &q).await { Ok(name) => page(&q, &name, ""), Err(r) => r }
}

/// POST /oauth/authorize — ตรวจรหัสพนักงาน + PIN แล้วส่ง code กลับไปที่ redirect_uri
pub async fn authorize_submit(State(st): State<S>, Form(q): Form<AuthQ>) -> Response {
    let name = match check_req(&st, &q).await { Ok(n) => n, Err(r) => return r };
    let code = q.emp_code.trim().to_string();
    if eform::limited(&st, &code) { return page(&q, &name, "ลองเข้าสู่ระบบบ่อยเกินไป รอสักครู่"); }
    let Ok(c) = st.db.get().await else { return page(&q, &name, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let pin = q.pin.trim();
    if pin.len() != 6 || !pin.chars().all(|x| x.is_ascii_digit()) || !eform::check_pin(&c, &code, pin).await {
        eform::mark_fail(&st, &code);
        return page(&q, &name, "รหัสพนักงานหรือ PIN ไม่ถูกต้อง");
    }
    let ok = c.query_opt("SELECT must_change_pin FROM employees WHERE emp_code=$1 AND status='active'", &[&code]).await.ok().flatten();
    match ok {
        None => return page(&q, &name, "บัญชีนี้ไม่ได้ใช้งานแล้ว"),
        Some(r) if r.get::<_, bool>(0) => return page(&q, &name, "กรุณาเข้าระบบ ISO บนเว็บเพื่อเปลี่ยน PIN ครั้งแรกก่อน"),
        _ => {}
    }
    eform::clear_fails(&st, &code);
    let grant = eform::new_token("oauth-code");
    if c.execute("INSERT INTO oauth_codes(code_hash,client_id,emp_code,redirect_uri,challenge,expires_at) VALUES($1,$2,$3,$4,$5,$6)",
        &[&hash(&grant), &q.client_id, &code, &q.redirect_uri, &q.code_challenge, &after(CODE_SECS)]).await.is_err() {
        return page(&q, &name, "บันทึกการอนุญาตไม่สำเร็จ");
    }
    if let Ok(Some(r)) = c.query_opt("SELECT emp_code,name_th,position,dept,role FROM employees WHERE emp_code=$1", &[&code]).await {
        let u = AuthUser { emp_code: r.get(0), name: r.get(1), position: r.get(2), dept: r.get(3), role: r.get(4), must_change_pin: false };
        let _ = eform::audit(&c, &u, "mcp_connect", "oauth", &q.client_id, &format!("อนุญาตให้ {name} เชื่อมต่อ ({})", q.redirect_uri.split('/').nth(2).unwrap_or(""))).await;
    }
    let sep = if q.redirect_uri.contains('?') { '&' } else { '?' };
    let enc = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    let mut url = format!("{}{sep}code={}", q.redirect_uri, enc(&grant));
    if !q.state.is_empty() { url.push_str(&format!("&state={}", enc(&q.state))); }
    Redirect::to(&url).into_response()
}

#[derive(Deserialize, Default)]
pub struct TokenReq {
    #[serde(default)] grant_type: String, #[serde(default)] code: String, #[serde(default)] redirect_uri: String,
    #[serde(default)] client_id: String, #[serde(default)] code_verifier: String, #[serde(default)] refresh_token: String,
}

async fn issue(c: &impl deadpool_postgres::GenericClient, client_id: &str, emp: &str) -> Response {
    let (access, refresh) = (eform::new_token("oauth-access"), eform::new_token("oauth-refresh"));
    let now = now_iso();
    let a = c.execute("INSERT INTO oauth_tokens(token_hash,kind,client_id,emp_code,expires_at,created_at) VALUES($1,'access',$2,$3,$4,$5)", &[&hash(&access), &client_id, &emp, &after(ACCESS_SECS), &now]).await;
    let r = c.execute("INSERT INTO oauth_tokens(token_hash,kind,client_id,emp_code,expires_at,created_at) VALUES($1,'refresh',$2,$3,$4,$5)", &[&hash(&refresh), &client_id, &emp, &after(REFRESH_DAYS * 86400), &now]).await;
    if a.is_err() || r.is_err() { return oerr(StatusCode::INTERNAL_SERVER_ERROR, "server_error", "db"); }
    ([(header::CACHE_CONTROL, "no-store")], Json(json!({ "access_token": access, "token_type": "Bearer", "expires_in": ACCESS_SECS, "refresh_token": refresh, "scope": "iso" }))).into_response()
}

/// POST /oauth/token — แลก code (ตรวจ PKCE) หรือ refresh token (หมุนเวียนทุกครั้ง)
pub async fn token(State(st): State<S>, Form(b): Form<TokenReq>) -> Response {
    let Ok(c) = st.db.get().await else { return oerr(StatusCode::INTERNAL_SERVER_ERROR, "server_error", "db") };
    let now = now_iso();
    match b.grant_type.as_str() {
        "authorization_code" => {
            let Ok(Some(r)) = c.query_opt("UPDATE oauth_codes SET used=true WHERE code_hash=$1 AND used=false AND expires_at>$2 RETURNING client_id,emp_code,redirect_uri,challenge",
                &[&hash(&b.code), &now]).await else { return oerr(StatusCode::BAD_REQUEST, "invalid_grant", "code ไม่ถูกต้องหรือหมดอายุ") };
            let (cid, emp, ruri, challenge): (String, String, String, String) = (r.get(0), r.get(1), r.get(2), r.get(3));
            if (!b.client_id.is_empty() && b.client_id != cid) || b.redirect_uri != ruri { return oerr(StatusCode::BAD_REQUEST, "invalid_grant", "client/redirect ไม่ตรง"); }
            use sha2::Digest;
            let calc = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(b.code_verifier.as_bytes()));
            if b.code_verifier.len() < 43 || calc != challenge { return oerr(StatusCode::BAD_REQUEST, "invalid_grant", "PKCE ไม่ผ่าน"); }
            issue(&c, &cid, &emp).await
        }
        "refresh_token" => {
            let Ok(Some(r)) = c.query_opt("UPDATE oauth_tokens SET revoked=true WHERE token_hash=$1 AND kind='refresh' AND revoked=false AND expires_at>$2 RETURNING client_id,emp_code",
                &[&hash(&b.refresh_token), &now]).await else { return oerr(StatusCode::BAD_REQUEST, "invalid_grant", "refresh token ไม่ถูกต้อง ถูกยกเลิก หรือหมดอายุ") };
            let (cid, emp): (String, String) = (r.get(0), r.get(1));
            if !b.client_id.is_empty() && b.client_id != cid { return oerr(StatusCode::BAD_REQUEST, "invalid_grant", "client ไม่ตรง"); }
            let active = c.query_opt("SELECT 1 FROM employees WHERE emp_code=$1 AND status='active'", &[&emp]).await.ok().flatten().is_some();
            if !active { return oerr(StatusCode::BAD_REQUEST, "invalid_grant", "บัญชีไม่ได้ใช้งานแล้ว"); }
            issue(&c, &cid, &emp).await
        }
        _ => oerr(StatusCode::BAD_REQUEST, "unsupported_grant_type", "รองรับ authorization_code และ refresh_token"),
    }
}

/// ผู้ใช้จาก access token ของ OAuth (ไม่ใช่ session ของหน้าเว็บ)
async fn user_of(st: &S, headers: &HeaderMap) -> Option<(AuthUser, String)> {
    let t = headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")?.trim().to_string();
    let c = st.db.get().await.ok()?;
    let r = c.query_opt("SELECT e.emp_code,e.name_th,e.position,e.dept,e.role,t.client_id FROM oauth_tokens t JOIN employees e ON e.emp_code=t.emp_code
        WHERE t.token_hash=$1 AND t.kind='access' AND NOT t.revoked AND t.expires_at>$2 AND e.status='active' AND NOT e.must_change_pin", &[&hash(&t), &now_iso()]).await.ok()??;
    let _ = c.execute("UPDATE oauth_tokens SET last_used=$2 WHERE token_hash=$1", &[&hash(&t), &now_iso()]).await;
    Some((AuthUser { emp_code: r.get(0), name: r.get(1), position: r.get(2), dept: r.get(3), role: r.get(4), must_change_pin: false }, r.get(5)))
}

// ---------- การเชื่อมต่อของผู้ใช้ (หน้าเว็บ ISO) ----------

/// GET /api/connections — แอปภายนอก (ChatGPT/Dots) ที่ผู้ใช้อนุญาตไว้
pub async fn connections(State(st): State<S>, axum::Extension(u): axum::Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return crate::err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let rows = c.query("SELECT t.client_id, COALESCE(MAX(cl.name),''), MIN(t.created_at), NULLIF(MAX(t.last_used),'') FROM oauth_tokens t LEFT JOIN oauth_clients cl ON cl.client_id=t.client_id
        WHERE t.emp_code=$1 AND t.client_id IN (SELECT client_id FROM oauth_tokens WHERE emp_code=$1 AND kind='refresh' AND NOT revoked AND expires_at>$2)
        GROUP BY t.client_id ORDER BY 3 DESC", &[&u.emp_code, &now_iso()]).await.unwrap_or_default();
    Json(json!({ "items": rows.iter().map(|r| json!({ "clientId": r.get::<_, String>(0), "name": r.get::<_, String>(1), "since": r.get::<_, String>(2), "lastUsed": r.get::<_, Option<String>>(3).unwrap_or_default() })).collect::<Vec<_>>(),
        "mcpUrl": format!("{}/mcp", base()) })).into_response()
}

#[derive(Deserialize)]
pub struct RevokeReq { #[serde(rename = "clientId")] client_id: Option<String> }

/// POST /api/connections/revoke — ยกเลิกการเชื่อมต่อ (ทั้งหมด หรือเฉพาะ client)
pub async fn revoke(State(st): State<S>, axum::Extension(u): axum::Extension<AuthUser>, Json(b): Json<RevokeReq>) -> Response {
    let Ok(c) = st.db.get().await else { return crate::err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let cid = b.client_id.unwrap_or_default();
    let n = c.execute("UPDATE oauth_tokens SET revoked=true WHERE emp_code=$1 AND ($2='' OR client_id=$2) AND NOT revoked", &[&u.emp_code, &cid]).await.unwrap_or(0);
    let _ = eform::audit(&c, &u, "mcp_revoke", "oauth", &cid, "ยกเลิกการเชื่อมต่อแอปภายนอก").await;
    Json(json!({ "ok": true, "revoked": n })).into_response()
}

// ---------- MCP (JSON-RPC 2.0 ผ่าน HTTP POST) ----------

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn tool(name: &str, title: &str, desc: &str, read_only: bool, props: Value, required: &[&str]) -> Value {
    json!({ "name": name, "title": title, "description": desc,
        "inputSchema": { "type": "object", "properties": props, "required": required, "additionalProperties": false },
        "annotations": { "readOnlyHint": read_only, "destructiveHint": false, "idempotentHint": read_only, "openWorldHint": false } })
}

fn tools() -> Value {
    let q = |d: &str| json!({ "query": { "type": "string", "description": d } });
    json!([
        tool("find_documents", "หาเอกสาร", "หาเอกสาร/ไฟล์จากชื่อ รหัส หรือแผนก บอกว่าอยู่เมนูไหนในระบบ ISO", true, q("ชื่อ รหัส หรือคำสำคัญ"), &["query"]),
        tool("search_documents", "ค้นเนื้อหาเอกสาร", "ค้นเนื้อหาในเอกสารควบคุม (QM/QP/WI/FM) คู่มือระบบ และข้อกำหนด ISO 9001 ตามความหมาย", true, q("สิ่งที่ต้องการค้น"), &["query"]),
        tool("document_info", "รายละเอียดเอกสาร", "รายละเอียดเอกสารหนึ่งฉบับ: ฉบับ สถานะ ความหมายของป้าย (นอกทะเบียน ฯลฯ) ใครเห็น/ต้องรับทราบ ประวัติ DCR ใบที่กรอกแล้ว", true,
            json!({ "code": { "type": "string", "description": "รหัสเอกสาร เช่น QP-DCC-001" } }), &["code"]),
        tool("my_tasks", "งานของฉัน", "งานที่รอผู้ใช้คนนี้ (อนุมัติ รับทราบ CAR KPI สอบเทียบ ฯลฯ) พร้อมกำหนด", true, json!({}), &[]),
        tool("list_records", "รายการในโมดูล", "รายการล่าสุดในโมดูลของระบบ ISO", true, json!({
            "module": { "type": "string", "enum": ["dcr", "capa", "kpi", "risk", "calibration", "supplier", "internal_audit", "training", "management_review", "documents", "form_records", "store", "qc"] },
            "only_open": { "type": "boolean", "description": "true = เฉพาะที่ยังไม่ปิด" },
            "form_code": { "type": "string", "description": "เฉพาะ form_records: รหัสแบบฟอร์ม · ว่าง = ทุกฟอร์ม" } }), &["module"]),
        tool("propose_change", "เสนอการแก้ไขข้อมูล", &format!("{}\nผลลัพธ์คือลิงก์ยืนยัน — ข้อมูลยังไม่เปลี่ยนจนกว่าผู้ใช้เปิดลิงก์และกดยืนยันในระบบ ISO เอง ให้ส่งลิงก์นั้นให้ผู้ใช้เสมอ และห้ามบอกว่าแก้เสร็จแล้ว", crate::aiact::tool_help()), false, json!({
            "kind": { "type": "string", "enum": ["update", "kpi_result", "risk_status", "supplier_status", "doc_share"] },
            "module": { "type": "string", "enum": ["capa", "kpi", "risk", "supplier", "equipment", ""] },
            "ref": { "type": "string" }, "changes": { "type": "object" },
            "request": { "type": "string", "description": "ข้อความคำสั่งของผู้ใช้ตามที่พิมพ์ (เก็บเป็นประวัติ)" } }), &["kind", "ref", "changes"]),
        tool("get_change_status", "สถานะคำสั่งแก้ไข", "ดูว่ารายการที่เสนอไว้ ผู้ใช้ยืนยันแล้วหรือยัง และผลบันทึก", true,
            json!({ "id": { "type": "integer", "description": "เลขรายการจาก propose_change" } }), &["id"]),
    ])
}

fn rpc_ok(id: &Value, result: Value) -> Response { Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response() }
fn rpc_err(id: &Value, code: i64, msg: &str) -> Response { Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })).into_response() }
fn text(t: String, is_error: bool) -> Value { json!({ "content": [{ "type": "text", "text": t }], "isError": is_error }) }

fn unauthorized() -> Response {
    let meta = format!("{}/.well-known/oauth-protected-resource", base());
    (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, format!("Bearer resource_metadata=\"{meta}\", scope=\"iso\""))],
        Json(json!({ "error": "invalid_token", "error_description": "ต้องเชื่อมต่อด้วยบัญชี ISO ก่อน" }))).into_response()
}

/// GET /mcp — ไม่เปิดสตรีม SSE (ตอบเป็น JSON ทีละคำขอ)
pub async fn mcp_get() -> Response { (StatusCode::METHOD_NOT_ALLOWED, [(header::ALLOW, "POST")]).into_response() }

/// POST /mcp — JSON-RPC: initialize · tools/list · tools/call · ping
pub async fn mcp_post(State(st): State<S>, headers: HeaderMap, Json(req): Json<Value>) -> Response {
    let Some((u, client_id)) = user_of(&st, &headers).await else { return unauthorized() };
    if req.is_array() { return rpc_err(&Value::Null, -32600, "ไม่รองรับ batch"); }
    let id = req["id"].clone();
    let method = req["method"].as_str().unwrap_or("");
    if id.is_null() { return StatusCode::ACCEPTED.into_response(); } // notification เช่น notifications/initialized
    match method {
        "initialize" => {
            let asked = req["params"]["protocolVersion"].as_str().unwrap_or("");
            let ver = if VERSIONS.contains(&asked) { asked } else { VERSIONS[1] };
            rpc_ok(&id, json!({ "protocolVersion": ver, "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "iso-kgarden", "title": "ระบบควบคุมเอกสาร ISO 9001", "version": env!("CARGO_PKG_VERSION") },
                "instructions": format!("ระบบควบคุมเอกสาร ISO 9001 ของบริษัท เค การ์เด้น แอนด์ เฟนซ์ — ผู้ใช้: {} ({}) บทบาท {}. ตอบจากข้อมูลที่เครื่องมือให้เท่านั้น. การแก้ไขข้อมูลใช้ propose_change แล้วส่งลิงก์ยืนยันให้ผู้ใช้ — ข้อมูลเปลี่ยนเมื่อผู้ใช้กดยืนยันในระบบ ISO เท่านั้น. งานที่ต้องลงนาม PIN (อนุมัติ รับทราบ ส่งทวนสอบ) ผู้ใช้ทำเองในเว็บ {}", u.name, u.dept, u.role, base()) }))
        }
        "ping" => rpc_ok(&id, json!({})),
        "tools/list" => rpc_ok(&id, json!({ "tools": tools() })),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("").to_string();
            let args = req["params"]["arguments"].clone();
            let args = if args.is_object() { args } else { json!({}) };
            if !tools().as_array().unwrap().iter().any(|t| t["name"] == json!(name)) { return rpc_err(&id, -32602, &format!("ไม่มีเครื่องมือ {name}")); }
            if name == "get_change_status" {
                let aid = args["id"].as_i64().unwrap_or(0);
                let Ok(c) = st.db.get().await else { return rpc_ok(&id, text("เชื่อมต่อฐานข้อมูลไม่ได้".into(), true)) };
                let r = c.query_opt("SELECT status,summary,result,created_at FROM ai_actions WHERE id=$1 AND emp_code=$2", &[&aid, &u.emp_code]).await.ok().flatten();
                return rpc_ok(&id, match r {
                    Some(r) => {
                        let status: String = r.get(0);
                        let old = chrono::DateTime::parse_from_rfc3339(&r.get::<_, String>(3)).map(|t| chrono::Utc::now().signed_duration_since(t).num_minutes() >= 30).unwrap_or(false);
                        let th = match status.as_str() { "proposed" if old => "หมดอายุ (ผู้ใช้ไม่ได้ยืนยันภายใน 30 นาที)", "proposed" => "รอผู้ใช้ยืนยันในระบบ ISO", "done" => "ผู้ใช้ยืนยันแล้ว บันทึกสำเร็จ", "failed" => "ผู้ใช้ยืนยันแล้ว แต่บันทึกไม่สำเร็จ", "cancelled" => "ผู้ใช้ยกเลิก", "running" => "กำลังบันทึก", x => x };
                        text(format!("#{aid} {}: {th}{}", r.get::<_, String>(1), { let x: String = r.get(2); if x.is_empty() { x } else { format!(" — {x}") } }), false)
                    }
                    None => text(format!("ไม่พบรายการ #{aid} ของคุณ"), true),
                });
            }
            let request = args["request"].as_str().unwrap_or("").to_string();
            let mut sources = vec![];
            let out = crate::aichat::run_for(&st, &u, &name, &args, &request, &format!("mcp:{client_id}"), &mut sources).await;
            let mut out = out;
            for s in sources.iter().filter(|s| s["source"] == json!("action")) {
                out.push_str(&format!("\nลิงก์ยืนยัน (ให้ผู้ใช้เปิดและกดยืนยันเอง): {}/#aiact={}", base(), s["ref"].as_str().unwrap_or("")));
            }
            let is_err = out.starts_with("สร้างรายการไม่ได้") || out.starts_with("ไม่มีเครื่องมือ");
            rpc_ok(&id, text(out, is_err))
        }
        m => rpc_err(&id, -32601, &format!("ไม่รองรับ {m}")),
    }
}

/// DELETE /mcp — ปิดเซสชัน (ไม่มีสถานะฝั่งเซิร์ฟเวอร์)
pub async fn mcp_delete() -> Response { StatusCode::NO_CONTENT.into_response() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redirect_rules() {
        assert!(redirect_ok("https://chatgpt.com/connector_platform_oauth_redirect"));
        assert!(redirect_ok("http://localhost:6274/oauth/callback"));
        assert!(!redirect_ok("http://evil.example/cb") && !redirect_ok("javascript:alert(1)"));
    }
    #[test]
    fn tools_have_schemas() {
        for t in tools().as_array().unwrap() { assert!(t["inputSchema"]["type"] == json!("object") && !t["description"].as_str().unwrap().is_empty()); }
        assert_eq!(esc("<a href=\"x\">"), "&lt;a href=&quot;x&quot;&gt;");
    }
}
