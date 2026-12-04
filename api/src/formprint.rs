// แสดง/พิมพ์บันทึกแบบฟอร์มบน "ไฟล์ต้นฉบับ" — กรอกบนเว็บแบบฟอร์มสำเร็จรูป แต่ผลลัพธ์เป็นเอกสารหน้าตาเดิม (Excel/Word ฉบับใช้งาน → PDF)
//   schema.template = { file: xlsx|docx, source: "original" | "<path ใต้ DOCS_ROOT>", sourceSha: sha256 ของต้นฉบับที่ใช้วางตำแหน่ง, map: [...] }
//   ต้นฉบับ .xls/.doc ใช้แม่แบบที่แปลงเป็น xlsx/docx ไว้แล้ว (source) — ตรวจ sourceSha กับต้นฉบับฉบับใช้งานทุกครั้ง
//   ถ้าแบบฟอร์มออกฉบับใหม่ (sha ไม่ตรง) จะไม่เติมลงไฟล์ใหม่โดยไม่ตรวจตำแหน่ง → แจ้งให้ผู้ดูแลปรับ template (ระหว่างนั้นใช้หน้าพิมพ์มาตรฐาน)
use crate::eform::{self, AuthUser};
use crate::{err, formfill, pdfview, S};
use axum::{
    body::Body,
    extract::{Extension, Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

fn sha(b: &[u8]) -> String { Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS form_template_ok(
  form_code TEXT NOT NULL,
  sha TEXT NOT NULL,
  accepted_code TEXT NOT NULL,
  accepted_name TEXT NOT NULL,
  at TEXT NOT NULL,
  PRIMARY KEY(form_code, sha));
";

/// ผู้ดูแลยืนยันแล้วว่าตำแหน่งช่องใช้กับต้นฉบับ sha นี้ได้ (ต้นฉบับบนเครื่องจริงต่างจากที่ใช้วางตำแหน่ง แต่โครงเดียวกัน)
async fn accepted(st: &S, code: &str, have: &str) -> bool {
    let Ok(c) = st.db.get().await else { return false };
    c.query_opt("SELECT 1 FROM form_template_ok WHERE form_code=$1 AND sha=$2", &[&code.to_string(), &have.to_string()]).await.ok().flatten().is_some()
}

/// ไฟล์ที่ใช้เติมค่า: (bytes, ext) — ตรวจว่าตรงกับต้นฉบับฉบับใช้งาน
pub(crate) async fn template_source(st: &S, code: &str, tpl: &Value) -> Result<Vec<u8>, String> {
    let (_, abs, ext, _) = crate::resolve(st, code, None).await.map_err(|_| format!("ไม่พบไฟล์ต้นฉบับของ {code}"))?;
    let original = std::fs::read(&abs).map_err(|e| format!("อ่านต้นฉบับไม่ได้: {e}"))?;
    let want = tpl["sourceSha"].as_str().unwrap_or("");
    let have = sha(&original);
    if !want.is_empty() && have != want && !accepted(st, code, &have).await {
        return Err(format!("{code}: ต้นฉบับฉบับใช้งานไม่ใช่ไฟล์ที่ใช้วางตำแหน่งช่อง — ผู้ดูแลต้องเปิดตัวอย่างตรวจตำแหน่ง แล้วกดยืนยันก่อน (แบบฟอร์ม → ตรวจแม่แบบ)"));
    }
    let kind = tpl["file"].as_str().unwrap_or("xlsx");
    match tpl["source"].as_str().unwrap_or("original") {
        "original" => {
            if ext.to_lowercase() != kind { return Err(format!("ต้นฉบับเป็น .{ext} ต้องมีแม่แบบ .{kind} ที่แปลงไว้")); }
            Ok(original)
        }
        rel => {
            if rel.contains("..") { return Err("path แม่แบบไม่ถูกต้อง".into()); }
            std::fs::read(st.docs_root.join(rel)).map_err(|_| format!("ไม่พบแม่แบบ {rel}"))
        }
    }
}

async fn to_pdf(st: &S, bytes: &[u8], kind: &str, title: &str) -> Result<Vec<u8>, String> {
    let dir = st.docs_root.join("pdfcache").join("fill");
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join(format!("{}.{kind}", sha(bytes)));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let r = pdfview::pdf_bytes(st, &tmp, kind, title).await;
    let _ = std::fs::remove_file(&tmp);
    r
}

fn pdf_resp(pdf: Vec<u8>, name: &str) -> Response {
    Response::builder()
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::CONTENT_DISPOSITION, format!("inline; filename*=UTF-8''{}", crate::pct(name)))
        .body(Body::from(pdf)).unwrap()
}
fn file_resp(bytes: Vec<u8>, kind: &str, name: &str) -> Response {
    let ct = if kind == "docx" { "application/vnd.openxmlformats-officedocument.wordprocessingml.document" } else { "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" };
    Response::builder().header(header::CONTENT_TYPE, ct)
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''{}", crate::pct(name)))
        .body(Body::from(bytes)).unwrap()
}

/// บันทึกแบบฟอร์ม → PDF บนต้นฉบับ (?format=xlsx|docx ได้ไฟล์ที่เติมแล้ว) — ต้อง login · ใบร่างพิมพ์ได้แต่ไม่ใช่เอกสารอนุมัติ
pub async fn record_original(Path(id): Path<i64>, Query(q): Query<HashMap<String, String>>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if !eform::can_view_record(&c, &u, id).await { return err(StatusCode::FORBIDDEN, "ไม่มีสิทธิ์ดูเอกสารนี้ — ดูได้เฉพาะแผนกเจ้าของแบบฟอร์ม"); }
    let Some(cur) = eform::load_row(&c, id).await else { return err(StatusCode::NOT_FOUND, "ไม่พบบันทึก") };
    let code = cur["formCode"].as_str().unwrap_or("").to_string();
    let schema = match eform::load_schema_rev(&c, &code, cur["formRev"].as_str().unwrap_or("")).await { Ok(s) => s, Err(e) => return err(StatusCode::NOT_FOUND, &e) };
    let tpl = &schema["template"];
    if !tpl.is_object() { return err(StatusCode::NOT_FOUND, "แบบฟอร์มนี้ยังไม่ได้วางตำแหน่งบนต้นฉบับ — ใช้หน้าพิมพ์มาตรฐาน"); }
    let steps: Vec<Value> = c.query("SELECT step,action,actor_name,actor_position,at,signature FROM form_steps WHERE record_id=$1 ORDER BY id", &[&id]).await.unwrap_or_default()
        .iter().map(|r| json!({ "step": r.get::<_, String>(0), "action": r.get::<_, String>(1), "actorName": r.get::<_, String>(2), "actorPosition": r.get::<_, String>(3), "at": r.get::<_, String>(4), "signature": r.get::<_, String>(5) })).collect();
    // ลายมือชื่อผู้จัดทำ = ของการส่งใบครั้งล่าสุด
    let last_submit = steps.iter().rev().find(|s| s["action"] == "submit");
    let prepared_sig = last_submit.map(|s| s["signature"].clone()).unwrap_or(json!(""));
    // วันที่ผู้จัดทำ = วันที่ลงนามส่งครั้งล่าสุด (ส่งใหม่หลังตีกลับ → วันที่ใหม่)
    let signed_at = last_submit.and_then(|s| s["at"].as_str()).filter(|s| !s.is_empty()).map(|s| json!(s)).unwrap_or(cur["submittedAt"].clone());
    let meta = json!({ "refNo": cur["refNo"], "formCode": code, "formRev": cur["formRev"], "preparedName": cur["preparedName"],
        "preparedPosition": cur["preparedPosition"], "preparedSignature": prepared_sig, "submittedAt": signed_at, "createdAt": cur["createdAt"], "steps": steps });
    let src = match template_source(&st, &code, tpl).await { Ok(b) => b, Err(e) => return err(StatusCode::CONFLICT, &e) };
    let kind = tpl["file"].as_str().unwrap_or("xlsx").to_string();
    let filled = match formfill::render(tpl, &schema, &cur["data"], &meta, &src) { Ok(b) => b, Err(e) => return err(StatusCode::UNPROCESSABLE_ENTITY, &format!("เติมค่าลงต้นฉบับไม่ได้: {e}")) };
    let name = format!("{}", cur["refNo"].as_str().unwrap_or(&code));
    if q.get("format").map(|f| f == &kind).unwrap_or(false) { return file_resp(filled, &kind, &format!("{name}.{kind}")); }
    match to_pdf(&st, &filled, &kind, &name).await {
        Ok(pdf) => pdf_resp(pdf, &format!("{name}.pdf")),
        Err(e) => err(StatusCode::BAD_GATEWAY, &e),
    }
}

/// ใบนี้แสดงบนต้นฉบับได้ไหม (ผู้ใช้ทุกคน) — หน้าเว็บใช้ตัดสินว่าจะฝัง PDF ต้นฉบับ หรือแสดงแบบฟอร์มมาตรฐานแทน
pub async fn record_original_status(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    if !eform::can_view_record(&c, &u, id).await { return err(StatusCode::FORBIDDEN, "ไม่มีสิทธิ์ดูเอกสารนี้ — ดูได้เฉพาะแผนกเจ้าของแบบฟอร์ม"); }
    let Some(cur) = eform::load_row(&c, id).await else { return err(StatusCode::NOT_FOUND, "ไม่พบบันทึก") };
    let code = cur["formCode"].as_str().unwrap_or("").to_string();
    let schema = match eform::load_schema_rev(&c, &code, cur["formRev"].as_str().unwrap_or("")).await { Ok(s) => s, Err(e) => return err(StatusCode::NOT_FOUND, &e) };
    let tpl = &schema["template"];
    if !tpl.is_object() { return axum::Json(json!({ "usable": false, "reason": "แบบฟอร์มนี้ยังไม่ได้วางตำแหน่งบนต้นฉบับ" })).into_response(); }
    match template_source(&st, &code, tpl).await {
        Ok(_) => axum::Json(json!({ "usable": true })).into_response(),
        Err(e) => axum::Json(json!({ "usable": false, "reason": e })).into_response(),
    }
}

/// สถานะแม่แบบของแบบฟอร์ม: ตรงกับต้นฉบับฉบับใช้งานหรือไม่ (ผู้ดูแล)
pub async fn template_status(Path(code): Path<String>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "เฉพาะผู้ดูแลระบบ"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let schema = match eform::load_schema_rev(&c, &code, "").await { Ok(s) => s, Err(e) => return err(StatusCode::NOT_FOUND, &e) };
    let tpl = &schema["template"];
    let have = match crate::resolve(&st, &code, None).await { Ok((_, abs, _, _)) => std::fs::read(&abs).map(|b| sha(&b)).unwrap_or_default(), Err(_) => String::new() };
    let want = tpl["sourceSha"].as_str().unwrap_or("").to_string();
    let ok = !have.is_empty() && (want.is_empty() || want == have || accepted(&st, &code, &have).await);
    axum::Json(json!({ "hasTemplate": tpl.is_object(), "match": want == have, "usable": tpl.is_object() && ok, "originalSha": have, "templateSha": want })).into_response()
}

/// ผู้ดูแลยืนยันใช้ตำแหน่งช่องกับต้นฉบับฉบับใช้งาน (หลังเปิดตัวอย่าง PDF ตรวจแล้ว) — บันทึกใน audit log
pub async fn template_accept(Path(code): Path<String>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "เฉพาะผู้ดูแลระบบ"); }
    let Ok((_, abs, _, _)) = crate::resolve(&st, &code, None).await else { return err(StatusCode::NOT_FOUND, "ไม่พบต้นฉบับ") };
    let have = std::fs::read(&abs).map(|b| sha(&b)).unwrap_or_default();
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let _ = c.execute("INSERT INTO form_template_ok(form_code,sha,accepted_code,accepted_name,at) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
        &[&code, &have, &u.emp_code, &u.name, &crate::now_iso()]).await;
    let _ = eform::audit(&c, &u, "form_template_accept", "form_schema", &code, &have).await;
    axum::Json(json!({ "ok": true, "originalSha": have })).into_response()
}

/// ผู้ดูแล: ทดลองเติมข้อมูลตัวอย่างลงต้นฉบับ (ตรวจตำแหน่งช่อง) — ใช้ sample ใน schema.template.sample
pub async fn template_preview(Path(code): Path<String>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    if !eform::is_admin(&u.role) { return err(StatusCode::FORBIDDEN, "เฉพาะผู้ดูแลระบบ"); }
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let schema = match eform::load_schema_rev(&c, &code, "").await { Ok(s) => s, Err(e) => return err(StatusCode::NOT_FOUND, &e) };
    let tpl = &schema["template"];
    if !tpl.is_object() { return err(StatusCode::NOT_FOUND, "ยังไม่มี template"); }
    // ตัวอย่างข้ามการตรวจ sha — เพื่อให้ผู้ดูแลดูตำแหน่งบนต้นฉบับฉบับใช้งานก่อนกดยืนยัน
    let mut loose = tpl.clone();
    loose["sourceSha"] = json!("");
    let src = match template_source(&st, &code, &loose).await { Ok(b) => b, Err(e) => return err(StatusCode::CONFLICT, &e) };
    let meta = sample_meta(&code, &schema, &crate::now_iso());
    let kind = tpl["file"].as_str().unwrap_or("xlsx").to_string();
    let filled = match formfill::render(tpl, &schema, &tpl["sample"], &meta, &src) { Ok(b) => b, Err(e) => return err(StatusCode::UNPROCESSABLE_ENTITY, &e) };
    match to_pdf(&st, &filled, &kind, &code).await { Ok(pdf) => pdf_resp(pdf, &format!("{code}-preview.pdf")), Err(e) => err(StatusCode::BAD_GATEWAY, &e) }
}

/// meta ตัวอย่าง (หน้าตัวอย่าง/ตรวจตำแหน่งแม่แบบ) — มีลายมือชื่อตัวอย่างเพื่อดูว่ารูปลงตรงช่องลงนาม
fn sample_meta(code: &str, schema: &Value, now: &str) -> Value {
    json!({ "refNo": format!("{code}-2569-0001"), "formCode": code, "formRev": schema["form_rev"], "preparedName": "ผู้จัดทำ ตัวอย่าง", "preparedPosition": "เจ้าหน้าที่",
        "preparedSignature": formfill::sample_signature(0), "submittedAt": now, "createdAt": now,
        "steps": [{ "step": "review", "action": "approve", "actorName": "ผู้ตรวจสอบ ตัวอย่าง", "actorPosition": "หัวหน้าแผนก", "at": now, "signature": formfill::sample_signature(1) },
                  { "step": "approve", "action": "approve", "actorName": "ผู้อนุมัติ ตัวอย่าง", "actorPosition": "ผู้จัดการ", "at": now, "signature": formfill::sample_signature(2) }] })
}

// ---------- เครื่องมือบรรทัดคำสั่ง: ทดลองเติมข้อมูลตัวอย่างลงต้นฉบับ → PDF (ใช้ตอนวางตำแหน่งช่อง ไม่ต้องมีฐานข้อมูล) ----------

/// ต้นฉบับตาม manifest (ถ้านามสกุลในทะเบียนไม่ตรงไฟล์จริง เช่น .docx/.doc ลองนามสกุลอื่น)
pub fn manifest_original(docs_root: &std::path::Path, code: &str) -> Option<std::path::PathBuf> {
    let m: Value = serde_json::from_str(&std::fs::read_to_string(docs_root.join("manifest.json")).ok()?).ok()?;
    let d = m.as_array()?.iter().find(|d| d["code"] == code)?;
    let p = docs_root.join(d["path"].as_str()?);
    if p.exists() { return Some(p); }
    for ext in ["doc", "docx", "xls", "xlsx", "pdf"] { let q = p.with_extension(ext); if q.exists() { return Some(q); } }
    None
}

pub async fn gotenberg_pdf(bytes: Vec<u8>, kind: &str) -> Result<Vec<u8>, String> {
    let url = std::env::var("GOTENBERG_URL").unwrap_or_else(|_| "http://127.0.0.1:3030".into());
    let mut form = reqwest::multipart::Form::new().part("files", reqwest::multipart::Part::bytes(bytes).file_name(format!("document.{kind}")));
    if kind == "xlsx" { form = form.text("singlePageSheets", "true"); }
    let res = reqwest::Client::new().post(format!("{url}/forms/libreoffice/convert")).multipart(form).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() { return Err(format!("Gotenberg {}", res.status())); }
    Ok(res.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

pub async fn cli_render(docs_root: &std::path::Path, args: &[String]) -> i32 {
    let Some(code) = args.first() else { eprintln!("ใช้: iso-api render-template <FM-code> [out.pdf]"); return 2 };
    let out = args.get(1).cloned().unwrap_or_else(|| format!("{code}-preview.pdf"));
    let schema: Value = match std::fs::read_to_string(docs_root.join("eform").join(format!("{code}.json"))).map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())) { Ok(v) => v, Err(e) => { eprintln!("อ่าน schema ไม่ได้: {e}"); return 1 } };
    let tpl = &schema["template"];
    let Some(orig) = manifest_original(docs_root, code) else { eprintln!("ไม่พบต้นฉบับของ {code} ใน data/docs"); return 1 };
    let orig_bytes = std::fs::read(&orig).unwrap_or_default();
    let want = tpl["sourceSha"].as_str().unwrap_or("");
    if want.is_empty() { eprintln!("⚠ ยังไม่มี sourceSha — ต้นฉบับปัจจุบัน sha256 = {}", sha(&orig_bytes)); }
    else if want != sha(&orig_bytes) { eprintln!("✖ sourceSha ไม่ตรงต้นฉบับ ({})", sha(&orig_bytes)); return 1; }
    let kind = tpl["file"].as_str().unwrap_or("xlsx");
    let src = match tpl["source"].as_str().unwrap_or("original") {
        "original" => orig_bytes,
        rel => match std::fs::read(docs_root.join(rel)) { Ok(b) => b, Err(_) => { eprintln!("ไม่พบแม่แบบ {rel}"); return 1 } },
    };
    let meta = sample_meta(code, &schema, &chrono::Utc::now().to_rfc3339());
    let filled = match formfill::render(tpl, &schema, &tpl["sample"], &meta, &src) { Ok(b) => b, Err(e) => { eprintln!("✖ เติมค่าไม่ได้: {e}"); return 1 } };
    let filled_path = std::path::Path::new(&out).with_extension(kind);
    let _ = std::fs::write(&filled_path, &filled);
    match gotenberg_pdf(filled, kind).await {
        Ok(pdf) => { let _ = std::fs::write(&out, pdf); println!("✓ {out} (ไฟล์ที่เติมแล้ว: {})", filled_path.display()); 0 }
        Err(e) => { eprintln!("✖ แปลง PDF ไม่ได้: {e}"); 1 }
    }
}
