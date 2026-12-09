// ตรวจสอบคุณภาพ QC (ISO 9001:2015 ข้อ 8.6 การปล่อยผลิตภัณฑ์ · 8.7 ผลิตภัณฑ์ที่ไม่เป็นไปตามข้อกำหนด)
//   ใบตรวจ 1 ใบ = 1 Lot ของสินค้า 1 ประเภท · สุ่ม 2 ตัวอย่าง บันทึกแยกตามตัวอย่าง
//   หัวข้อตรวจแต่ละประเภทสินค้าอยู่ใน PRODUCTS (แม่แบบฝั่ง server) — server ตัดสินผลเส้นผ่านศูนย์กลาง/น้ำหนักจากค่าที่วัดเอง
//   ช่องว่าง = ยังไม่ได้ตรวจ (ไม่สรุปว่าผ่าน) · ตัวอย่างใดไม่ผ่าน หัวข้อนั้นไม่ผ่าน · ไม่ผ่านต้องมีหมายเหตุและรูปอย่างน้อย 1 รูป
//   ขั้นตอน: ร่าง (DRAFT-xxxx) → ส่งตรวจทาน (ออกเลข {FM}-{ปี พ.ศ.}-{ลำดับ}) → อนุมัติ / ส่งกลับ · ผู้ตรวจอนุมัติใบของตนเองไม่ได้
//   ตรวจซ้ำ = ใบใหม่เชื่อมใบเดิม (parent_id) ผลเดิมคงอยู่ครบ
use crate::capa;
use crate::eform::{self, AuthUser};
use crate::{err, now_iso, S};
use axum::{
    body::Body,
    extract::{Extension, Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS qc_sources(
  id BIGSERIAL PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  supplier_id BIGINT NOT NULL DEFAULT 0,
  active BOOLEAN NOT NULL DEFAULT true,
  created_at TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS qc_settings(
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS qc_inspections(
  id BIGSERIAL PRIMARY KEY,
  ref_no TEXT NOT NULL DEFAULT '',
  version BIGINT NOT NULL DEFAULT 1,
  product TEXT NOT NULL,
  form_code TEXT NOT NULL DEFAULT '',
  form_rev TEXT NOT NULL DEFAULT '',
  source_id BIGINT NOT NULL DEFAULT 0,
  source_name TEXT NOT NULL DEFAULT '',
  supplier_id BIGINT NOT NULL DEFAULT 0,
  lot TEXT NOT NULL,
  po_no TEXT NOT NULL DEFAULT '',
  qty TEXT NOT NULL DEFAULT '',
  inspect_date TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'draft',
  result TEXT NOT NULL DEFAULT 'incomplete',
  fail_items TEXT NOT NULL DEFAULT '',
  parent_id BIGINT NOT NULL DEFAULT 0,
  inspector_code TEXT NOT NULL,
  inspector_name TEXT NOT NULL,
  reviewer_code TEXT NOT NULL DEFAULT '',
  reviewer_name TEXT NOT NULL DEFAULT '',
  reviewed_at TEXT NOT NULL DEFAULT '',
  review_comment TEXT NOT NULL DEFAULT '',
  cancel_reason TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  submitted_at TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS idx_qci_lot ON qc_inspections(product, lot);
CREATE INDEX IF NOT EXISTS idx_qci_parent ON qc_inspections(parent_id);
CREATE TABLE IF NOT EXISTS qc_rows(
  id BIGSERIAL PRIMARY KEY,
  inspection_id BIGINT NOT NULL,
  item_key TEXT NOT NULL,
  sample BIGINT NOT NULL,
  spec TEXT NOT NULL DEFAULT '',
  value TEXT NOT NULL DEFAULT '',
  choice TEXT NOT NULL DEFAULT '',
  text TEXT NOT NULL DEFAULT '',
  manual TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '',
  result TEXT NOT NULL DEFAULT '',
  UNIQUE(inspection_id, item_key, sample));
CREATE TABLE IF NOT EXISTS qc_files(
  id BIGSERIAL PRIMARY KEY,
  inspection_id BIGINT NOT NULL,
  item_key TEXT NOT NULL DEFAULT '',
  sample BIGINT NOT NULL DEFAULT 0,
  filename TEXT NOT NULL,
  stored_name TEXT NOT NULL,
  by_code TEXT NOT NULL,
  by_name TEXT NOT NULL,
  created_at TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS idx_qcf_insp ON qc_files(inspection_id);
CREATE TABLE IF NOT EXISTS qc_events(
  id BIGSERIAL PRIMARY KEY,
  inspection_id BIGINT NOT NULL,
  event TEXT NOT NULL,
  actor_code TEXT NOT NULL,
  actor_name TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  at TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS idx_qce_insp ON qc_events(inspection_id);
INSERT INTO qc_sources(name) VALUES
  ('K GARDEN โรงงานเดชา'),('K GARDEN โรงงานโชคดี'),('K GARDEN โรงงานพระนอน'),('DINGZHOU JISEN'),
  ('THAI KOON'),('TMT'),('UNION GALVANIZED'),('BIO GALVANIZED')
ON CONFLICT(name) DO NOTHING;
";

/// จำนวนตัวอย่างที่สุ่มต่อ Lot
pub const SAMPLES: i64 = 2;

// ---------- แม่แบบหัวข้อตรวจ ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// เลือกขนาด (spec) + ค่าที่วัด (value) → server ตัดสินจาก ± tol
    Diameter,
    /// น้ำหนักที่กำหนด (spec) + น้ำหนักจริง (value) กก. → server ตัดสินจาก ± 0.5 กก.
    Weight,
    /// เลือกผลสังเกต (choice) — มี pass_opt = ระบบตัดสิน · ไม่มี = เกณฑ์รอยืนยัน ผู้ตรวจตัดสินเอง (manual)
    Choice,
    /// ผู้ตรวจตัดสินจากผลทดสอบ (text) — manual
    Judge,
    /// ปริมาณ/ความหนาชั้นสังกะสี: วิธีทดสอบ (text) + ค่า (value) + หน่วย (choice) — เกณฑ์รอยืนยัน ระบบยังไม่ตัดสินจากค่า (manual)
    Zinc,
}
impl Kind {
    fn name(self) -> &'static str {
        match self { Kind::Diameter => "diameter", Kind::Weight => "weight", Kind::Choice => "choice", Kind::Judge => "judge", Kind::Zinc => "zinc" }
    }
}

pub struct Item {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub sizes: &'static [&'static str],
    /// ค่าคลาดเคลื่อนที่ยอมรับ หน่วยพัน (มม. → µm, กก. → กรัม) รวมค่าขอบเขต
    pub tol_milli: i64,
    pub options: &'static [&'static str],
    pub pass_opt: Option<&'static str>,
    pub criteria: &'static str,
    /// เกณฑ์ยังไม่ยืนยัน — แสดงป้ายเตือน
    pub pending: bool,
    /// ป้ายช่องข้อความเพิ่มเติม ('' = ไม่มี)
    pub text_label: &'static str,
}

const YN: &[&str] = &["พบ", "ไม่พบ"];
const fn dia(sizes: &'static [&'static str], tol: i64, criteria: &'static str) -> Item {
    Item { key: "diameter", label: "เส้นผ่านศูนย์กลาง", kind: Kind::Diameter, sizes, tol_milli: tol, options: &[], pass_opt: None, criteria, pending: false, text_label: "" }
}
const fn yn(key: &'static str, label: &'static str, pass: Option<&'static str>, text_label: &'static str) -> Item {
    Item { key, label, kind: Kind::Choice, sizes: &[], tol_milli: 0, options: YN, pass_opt: pass,
        criteria: match pass { Some(_) => "", None => "รอยืนยันเกณฑ์ — ผู้ตรวจตัดสิน" }, pending: pass.is_none(), text_label }
}
const WEIGHT: Item = Item { key: "weight", label: "น้ำหนัก", kind: Kind::Weight, sizes: &[], tol_milli: 500, options: &[], pass_opt: None, criteria: "± 0.5 กก. ต่อขด", pending: false, text_label: "" };

const WIRE: &[Item] = &[
    dia(&["4", "5", "6"], 50, "± 0.05 มม."),
    yn("surface", "สภาพผิวและสนิม", None, "หมายเหตุสภาพผิว"),
    yn("crack", "รอยแตกหรือรอยตำหนิ", None, ""),
    WEIGHT,
    yn("label", "ป้ายระบุล็อตและบรรจุภัณฑ์", None, "หมายเหตุ"),
];
const ZINC: &[Item] = &[
    dia(&["1.8", "2.0", "2.4", "2.5", "2.9", "3", "3.2", "4", "5", "6"], 50, "± 0.05 มม."),
    yn("surface", "สภาพผิวและสนิม", None, "หมายเหตุสภาพผิว"),
    Item { key: "zinc", label: "ปริมาณหรือความหนาชั้นสังกะสี", kind: Kind::Zinc, sizes: &[], tol_milli: 0, options: &["กรัม/ตร.ม.", "ไมครอน"], pass_opt: None,
        criteria: "น้อยกว่า 40 กรัมต่อตารางเมตร — รอยืนยันเกณฑ์ก่อนใช้งานจริง (ระบบยังไม่ตัดสินจากค่านี้)", pending: true, text_label: "วิธีทดสอบ" },
    Item { key: "uniform", label: "ความสม่ำเสมอของชั้นเคลือบ", kind: Kind::Choice, sizes: &[], tol_milli: 0, options: &["สม่ำเสมอ", "ไม่สม่ำเสมอ"], pass_opt: Some("สม่ำเสมอ"),
        criteria: "สม่ำเสมอ", pending: false, text_label: "" },
    Item { key: "adhesion", label: "การยึดเกาะของชั้นเคลือบ", kind: Kind::Judge, sizes: &[], tol_milli: 0, options: &[], pass_opt: None,
        criteria: "ผู้ตรวจตัดสิน", pending: false, text_label: "ผลทดสอบ" },
    yn("bare", "จุดที่เคลือบไม่ครบ", None, "ตำแหน่ง"),
    WEIGHT,
    yn("label", "ป้ายระบุล็อตและบรรจุภัณฑ์", None, "หมายเหตุ"),
];
const PANEL: &[Item] = &[
    Item { label: "เส้นผ่านศูนย์กลางลวด", ..dia(&["4", "5", "6"], 100, "± 0.1 มม. รวมค่าขอบเขต") },
    Item { key: "surface", label: "สภาพผิวหลังชุบสังกะสี", kind: Kind::Choice, sizes: &[], tol_milli: 0, options: &["ผิวเรียบ", "ผิวขรุขระ"], pass_opt: Some("ผิวเรียบ"),
        criteria: "ผิวเรียบ", pending: false, text_label: "" },
    Item { criteria: "ไม่พบ", ..yn("crack", "รอยแตกหรือรอยตำหนิ", Some("ไม่พบ"), "") },
    Item { key: "weld", label: "การเชื่อมแผง", kind: Kind::Choice, sizes: &[], tol_milli: 0, options: &["ติดดี", "มีหลุด"], pass_opt: Some("ติดดี"),
        criteria: "ติดดี", pending: false, text_label: "" },
    Item { criteria: "พบ", ..yn("label", "ป้ายระบุล็อตและบรรจุภัณฑ์", Some("พบ"), "หมายเหตุ") },
];

pub struct Product { pub key: &'static str, pub name: &'static str, pub default_form: &'static str, pub items: &'static [Item] }
/// แบบฟอร์มเริ่มต้นต่อประเภทสินค้า (ผู้ดูแลแก้ได้ในหน้าตั้งค่า — รอยืนยัน)
pub const PRODUCTS: &[Product] = &[
    Product { key: "wire", name: "ลวดเหล็ก", default_form: "FM-QC-001", items: WIRE },
    Product { key: "zinc", name: "ลวดเหล็กชุบสังกะสี", default_form: "FM-QC-001", items: ZINC },
    Product { key: "panel", name: "แผงรั้วตะแกรงเหล็ก", default_form: "FM-QC-002", items: PANEL },
];
pub fn product(key: &str) -> Option<&'static Product> { PRODUCTS.iter().find(|p| p.key == key) }
pub fn product_name(key: &str) -> &'static str { product(key).map(|p| p.name).unwrap_or("") }

// ---------- การตัดสินผล ----------

#[derive(Deserialize, Clone, Default, Debug)]
#[allow(non_snake_case)]
pub struct RowIn {
    pub itemKey: String,
    pub sample: i64,
    #[serde(default)] pub spec: String,
    #[serde(default)] pub value: String,
    #[serde(default)] pub choice: String,
    #[serde(default)] pub text: String,
    #[serde(default)] pub manual: String,
    #[serde(default)] pub note: String,
}

/// ตัวเลขทศนิยม → หน่วยพัน (ปัดเศษ) — เทียบเป็นจำนวนเต็มเพื่อไม่ให้ค่าขอบเขตเพี้ยนจาก float
fn milli(t: &str) -> Option<i64> {
    let v: f64 = t.trim().parse().ok()?;
    if !v.is_finite() || v < 0.0 || v > 1.0e6 { return None; }
    Some((v * 1000.0).round() as i64)
}
fn manual(m: &str) -> Result<&'static str, String> {
    match m { "pass" => Ok("pass"), "fail" => Ok("fail"), "" => Ok(""), _ => Err("ผลที่ผู้ตรวจเลือกไม่ถูกต้อง".into()) }
}

/// ผลของตัวอย่างหนึ่งในหัวข้อหนึ่ง: "pass" · "fail" · "" (ยังไม่ได้ตรวจ/ข้อมูลไม่ครบ)
pub fn judge_row(it: &Item, r: &RowIn) -> Result<&'static str, String> {
    let (spec, value, choice) = (r.spec.trim(), r.value.trim(), r.choice.trim());
    match it.kind {
        Kind::Diameter => {
            if spec.is_empty() { return if value.is_empty() { Ok("") } else { Err(format!("{}: กรุณาเลือกขนาด", it.label)) }; }
            if !it.sizes.contains(&spec) { return Err(format!("{}: ขนาด {spec} มม. ไม่อยู่ในรายการ", it.label)); }
            if value.is_empty() { return Ok(""); }
            let v = milli(value).ok_or_else(|| format!("{}: ค่าที่วัดต้องเป็นตัวเลข", it.label))?;
            let n = milli(spec).unwrap_or(0);
            Ok(if (v - n).abs() <= it.tol_milli { "pass" } else { "fail" })
        }
        Kind::Weight => {
            if spec.is_empty() || value.is_empty() {
                for t in [spec, value] { if !t.is_empty() && milli(t).is_none() { return Err(format!("{}: ต้องเป็นตัวเลข (กก.)", it.label)); } }
                return Ok("");
            }
            let (target, actual) = (milli(spec), milli(value));
            let (Some(target), Some(actual)) = (target, actual) else { return Err(format!("{}: ต้องเป็นตัวเลข (กก.)", it.label)) };
            if target == 0 { return Err(format!("{}: น้ำหนักที่กำหนดต้องมากกว่า 0", it.label)); }
            Ok(if (actual - target).abs() <= it.tol_milli { "pass" } else { "fail" })
        }
        Kind::Choice => {
            if choice.is_empty() { return Ok(""); }
            if !it.options.contains(&choice) { return Err(format!("{}: ตัวเลือกไม่ถูกต้อง", it.label)); }
            match it.pass_opt { Some(p) => Ok(if choice == p { "pass" } else { "fail" }), None => manual(r.manual.trim()) }
        }
        Kind::Judge => {
            let m = manual(r.manual.trim())?;
            if !m.is_empty() && r.text.trim().is_empty() { return Err(format!("{}: กรุณาบันทึกผลทดสอบ", it.label)); }
            Ok(m)
        }
        Kind::Zinc => {
            if value.is_empty() { return Ok(""); }
            if milli(value).is_none() { return Err(format!("{}: ค่าที่วัดต้องเป็นตัวเลข", it.label)); }
            if !choice.is_empty() && !it.options.contains(&choice) { return Err(format!("{}: หน่วยไม่ถูกต้อง", it.label)); }
            let m = manual(r.manual.trim())?;
            if !m.is_empty() && choice.is_empty() { return Err(format!("{}: กรุณาเลือกหน่วย", it.label)); }
            Ok(m)
        }
    }
}

/// ผลรายหัวข้อ: ตัวอย่างใดไม่ผ่าน = ไม่ผ่าน · ผ่านครบทุกตัวอย่าง = ผ่าน · อื่น ๆ = ยังไม่ได้ตรวจ
pub fn item_result(results: &[&str]) -> &'static str {
    if results.iter().any(|r| *r == "fail") { "fail" }
    else if results.len() as i64 == SAMPLES && results.iter().all(|r| *r == "pass") { "pass" }
    else { "" }
}

/// ผลรวมของใบ: มีหัวข้อไม่ผ่าน = fail · ผ่านครบทุกหัวข้อ = pass · อื่น ๆ = incomplete
pub fn overall(items: &[&str]) -> &'static str {
    if items.iter().any(|r| *r == "fail") { "fail" } else if !items.is_empty() && items.iter().all(|r| *r == "pass") { "pass" } else { "incomplete" }
}

/// คำนวณผลทุกหัวข้อจากแถวที่บันทึก → (ผลรายหัวข้อ, ผลรวม, ชื่อหัวข้อที่ไม่ผ่าน)
fn summarize(p: &Product, rows: &[(String, i64, String)]) -> (HashMap<&'static str, &'static str>, &'static str, Vec<&'static str>) {
    let mut per = HashMap::new();
    let mut fails = vec![];
    for it in p.items {
        let rs: Vec<&str> = (1..=SAMPLES).map(|n| rows.iter().find(|(k, s, _)| k == it.key && *s == n).map(|x| x.2.as_str()).unwrap_or("")).collect();
        let r = item_result(&rs);
        if r == "fail" { fails.push(it.label); }
        per.insert(it.key, r);
    }
    let all: Vec<&str> = p.items.iter().map(|it| per[it.key]).collect();
    (per, overall(&all), fails)
}

// ---------- helpers ----------

fn db_err() -> Response { err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") }
fn bad(m: &str) -> Response { err(StatusCode::BAD_REQUEST, m) }
fn forbid(m: &str) -> Response { err(StatusCode::FORBIDDEN, m) }
fn stale() -> Response { err(StatusCode::CONFLICT, "ใบตรวจถูกแก้ไขโดยผู้อื่นแล้ว — โหลดใหม่ก่อนบันทึก") }
fn not_found() -> Response { err(StatusCode::NOT_FOUND, "ไม่พบใบตรวจนี้") }
fn s(v: &Value, k: &str) -> String { v[k].as_str().unwrap_or("").to_string() }
fn i(v: &Value, k: &str) -> i64 { v[k].as_i64().unwrap_or(0) }
fn clip(t: &str, n: usize) -> String { t.trim().chars().take(n).collect() }
fn valid_date(d: &str) -> bool { chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok() }

const STATUSES: [&str; 5] = ["draft", "review", "returned", "approved", "cancelled"];

const ICOLS: &str = "q.id,q.ref_no,q.version,q.product,q.form_code,q.form_rev,q.source_id,q.source_name,q.supplier_id,q.lot,q.po_no,q.qty,q.inspect_date,q.note,
  q.status,q.result,q.fail_items,q.parent_id,q.inspector_code,q.inspector_name,q.reviewer_code,q.reviewer_name,q.reviewed_at,q.review_comment,q.cancel_reason,
  q.created_at,q.updated_at,q.submitted_at,
  COALESCE((SELECT p.ref_no FROM qc_inspections p WHERE p.id=q.parent_id),''),
  (SELECT COUNT(*) FROM qc_inspections c WHERE c.parent_id=q.id AND c.status<>'cancelled')";

fn row_json(r: &tokio_postgres::Row) -> Value {
    let g = |k: usize| r.get::<_, String>(k);
    let n = |k: usize| r.get::<_, i64>(k);
    json!({
        "id": n(0), "refNo": g(1), "version": n(2), "product": g(3), "productName": product_name(&g(3)), "formCode": g(4), "formRev": g(5),
        "sourceId": n(6), "sourceName": g(7), "supplierId": n(8), "lot": g(9), "poNo": g(10), "qty": g(11), "inspectDate": g(12), "note": g(13),
        "status": g(14), "result": g(15), "failItems": g(16), "parentId": n(17), "inspectorCode": g(18), "inspectorName": g(19),
        "reviewerCode": g(20), "reviewerName": g(21), "reviewedAt": g(22), "reviewComment": g(23), "cancelReason": g(24),
        "createdAt": g(25), "updatedAt": g(26), "submittedAt": g(27), "parentRef": g(28), "retests": n(29),
    })
}

/// สิทธิ์ต่อใบ — server ตรวจซ้ำทุก endpoint (ไม่พึ่งการซ่อนปุ่ม)
fn can_flags(u: &AuthUser, q: &Value) -> Value {
    let st = s(q, "status");
    let mine = s(q, "inspectorCode") == u.emp_code;
    let write = u.role != "viewer";
    let editable = write && mine && matches!(st.as_str(), "draft" | "returned");
    json!({
        "edit": editable,
        "submit": editable,
        "review": st == "review" && eform::can_approve(&u.role) && !mine,
        "cancel": write && matches!(st.as_str(), "draft" | "returned") && (mine || eform::is_admin(&u.role)),
        // ตรวจซ้ำได้เมื่อผลอนุมัติแล้วไม่ผ่าน และยังไม่มีใบตรวจซ้ำที่ค้างอยู่
        "retest": write && st == "approved" && s(q, "result") == "fail",
    })
}

async fn load(c: &impl deadpool_postgres::GenericClient, id: i64) -> Option<Value> {
    let r = c.query_opt(&format!("SELECT {ICOLS} FROM qc_inspections q WHERE q.id=$1"), &[&id]).await.ok()??;
    Some(row_json(&r))
}
async fn event(c: &impl deadpool_postgres::GenericClient, id: i64, ev: &str, u: &AuthUser, note: &str) {
    let _ = c.execute("INSERT INTO qc_events(inspection_id,event,actor_code,actor_name,note,at) VALUES($1,$2,$3,$4,$5,$6)",
        &[&id, &ev.to_string(), &u.emp_code, &u.name, &note.to_string(), &now_iso()]).await;
}
async fn audit(c: &impl deadpool_postgres::GenericClient, u: &AuthUser, action: &str, q: &Value, detail: &str) {
    let _ = eform::audit(c, u, action, "qc_inspection", &s(q, "refNo"), detail).await;
}
async fn setting(c: &impl deadpool_postgres::GenericClient, key: &str) -> Option<String> {
    c.query_opt("SELECT value FROM qc_settings WHERE key=$1", &[&key.to_string()]).await.ok().flatten().map(|r| r.get(0))
}
/// แบบฟอร์มที่ใช้กับประเภทสินค้า (ตั้งค่าได้ · ค่าเริ่มต้นใน PRODUCTS)
async fn form_for(c: &impl deadpool_postgres::GenericClient, p: &Product) -> String {
    setting(c, &format!("form:{}", p.key)).await.filter(|x| !x.is_empty()).unwrap_or_else(|| p.default_form.to_string())
}

async fn rows_of(c: &impl deadpool_postgres::GenericClient, id: i64) -> Vec<Value> {
    c.query("SELECT item_key,sample,spec,value,choice,text,manual,note,result FROM qc_rows WHERE inspection_id=$1 ORDER BY item_key,sample", &[&id]).await
        .map(|rows| rows.iter().map(|r| {
            let g = |k: usize| r.get::<_, String>(k);
            json!({ "itemKey": g(0), "sample": r.get::<_, i64>(1), "spec": g(2), "value": g(3), "choice": g(4), "text": g(5), "manual": g(6), "note": g(7), "result": g(8) })
        }).collect()).unwrap_or_default()
}
async fn files_of(c: &impl deadpool_postgres::GenericClient, id: i64) -> Vec<Value> {
    c.query("SELECT id,item_key,sample,filename,by_name,created_at FROM qc_files WHERE inspection_id=$1 ORDER BY id", &[&id]).await
        .map(|rows| rows.iter().map(|r| json!({ "id": r.get::<_, i64>(0), "itemKey": r.get::<_, String>(1), "sample": r.get::<_, i64>(2),
            "filename": r.get::<_, String>(3), "byName": r.get::<_, String>(4), "createdAt": r.get::<_, String>(5) })).collect()).unwrap_or_default()
}

/// สิ่งที่ยังขาดก่อนส่งตรวจทาน: หัวข้อที่ยังไม่ได้ตรวจ · หัวข้อไม่ผ่านที่ไม่มีหมายเหตุหรือรูป
fn submit_gaps(p: &Product, rows: &[Value], files: &[Value]) -> Vec<String> {
    let tuples: Vec<(String, i64, String)> = rows.iter().map(|r| (s(r, "itemKey"), i(r, "sample"), s(r, "result"))).collect();
    let (per, _, _) = summarize(p, &tuples);
    let mut g = vec![];
    let todo: Vec<&str> = p.items.iter().filter(|it| per[it.key].is_empty()).map(|it| it.label).collect();
    if !todo.is_empty() { g.push(format!("ยังไม่ได้ตรวจครบ {SAMPLES} ตัวอย่าง: {}", todo.join(", "))); }
    for it in p.items.iter().filter(|it| per[it.key] == "fail") {
        if !rows.iter().any(|r| s(r, "itemKey") == it.key && !s(r, "note").trim().is_empty()) { g.push(format!("{} ไม่ผ่าน — ต้องมีหมายเหตุ", it.label)); }
        if !files.iter().any(|f| s(f, "itemKey") == it.key) { g.push(format!("{} ไม่ผ่าน — ต้องแนบรูปหลักฐานอย่างน้อย 1 รูป", it.label)); }
    }
    g
}

async fn detail_resp(st: &S, u: &AuthUser, id: i64) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let Some(mut q) = load(&c, id).await else { return not_found() };
    let rows = rows_of(&c, id).await;
    let files = files_of(&c, id).await;
    if let Some(p) = product(&s(&q, "product")) {
        let tuples: Vec<(String, i64, String)> = rows.iter().map(|r| (s(r, "itemKey"), i(r, "sample"), s(r, "result"))).collect();
        let (per, _, _) = summarize(p, &tuples);
        q["itemResults"] = json!(per);
        q["gaps"] = json!(submit_gaps(p, &rows, &files));
    }
    q["can"] = can_flags(u, &q);
    q["rows"] = json!(rows);
    q["files"] = json!(files);
    q["children"] = json!(c.query("SELECT id,ref_no,status,result,inspect_date FROM qc_inspections WHERE parent_id=$1 ORDER BY id", &[&id]).await
        .map(|rs| rs.iter().map(|r| json!({ "id": r.get::<_, i64>(0), "refNo": r.get::<_, String>(1), "status": r.get::<_, String>(2),
            "result": r.get::<_, String>(3), "inspectDate": r.get::<_, String>(4) })).collect::<Vec<_>>()).unwrap_or_default());
    q["history"] = json!(c.query("SELECT event,actor_name,note,at FROM qc_events WHERE inspection_id=$1 ORDER BY id", &[&id]).await
        .map(|rs| rs.iter().map(|x| json!({ "event": x.get::<_, String>(0), "actorName": x.get::<_, String>(1), "note": x.get::<_, String>(2), "at": x.get::<_, String>(3) })).collect::<Vec<_>>())
        .unwrap_or_default());
    Json(json!({ "ok": true, "inspection": q })).into_response()
}

// ---------- แม่แบบ / ตั้งค่า ----------

fn item_json(it: &Item) -> Value {
    json!({ "key": it.key, "label": it.label, "kind": it.kind.name(), "sizes": it.sizes, "tol": it.tol_milli as f64 / 1000.0, "options": it.options,
        "passOpt": it.pass_opt, "criteria": it.criteria, "pending": it.pending, "textLabel": it.text_label })
}

async fn sources(c: &impl deadpool_postgres::GenericClient) -> Vec<Value> {
    c.query("SELECT q.id,q.name,q.supplier_id,q.active,COALESCE(p.code,''),COALESCE(p.name,'') FROM qc_sources q LEFT JOIN suppliers p ON p.id=q.supplier_id ORDER BY q.id", &[]).await
        .map(|rows| rows.iter().map(|r| json!({ "id": r.get::<_, i64>(0), "name": r.get::<_, String>(1), "supplierId": r.get::<_, i64>(2), "active": r.get::<_, bool>(3),
            "supplierCode": r.get::<_, String>(4), "supplierName": r.get::<_, String>(5) })).collect()).unwrap_or_default()
}

/// แม่แบบหัวข้อตรวจ แหล่งที่มา แบบฟอร์มที่ใช้ และรายชื่อผู้ขาย (ไว้เทียบก่อนเพิ่มแหล่งที่มาใหม่)
pub async fn meta(State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let mut products = vec![];
    for p in PRODUCTS {
        let form = form_for(&c, p).await;
        let form_name = st.by_code.get(&form).and_then(|d| d["name"].as_str()).unwrap_or("").to_string();
        products.push(json!({ "key": p.key, "name": p.name, "formCode": form, "formName": form_name, "defaultForm": p.default_form,
            "items": p.items.iter().map(item_json).collect::<Vec<_>>() }));
    }
    let suppliers: Vec<Value> = c.query("SELECT id,code,name FROM suppliers ORDER BY code", &[]).await
        .map(|rows| rows.iter().map(|r| json!({ "id": r.get::<_, i64>(0), "code": r.get::<_, String>(1), "name": r.get::<_, String>(2) })).collect()).unwrap_or_default();
    let forms: Vec<Value> = st.manifest.iter().filter(|d| d["code"].as_str().map(|x| x.starts_with("FM-QC-")).unwrap_or(false))
        .map(|d| json!({ "code": d["code"], "name": d["name"] })).collect();
    Json(json!({ "products": products, "sources": sources(&c).await, "suppliers": suppliers, "forms": forms, "samples": SAMPLES,
        "statuses": STATUSES, "canCreate": u.role != "viewer", "canAdmin": eform::is_admin(&u.role) })).into_response()
}

fn norm(t: &str) -> String { t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct SourceReq { name: Option<String>, supplierId: Option<i64>, active: Option<bool> }

/// เพิ่มแหล่งที่มา (ผู้ดูแลระบบ) — ชื่อซ้ำไม่ได้ · ถ้าชื่อตรงกับผู้ขายในทะเบียนจะผูกให้อัตโนมัติ
pub async fn source_create(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<SourceReq>) -> Response {
    if !eform::is_admin(&u.role) { return forbid("เฉพาะผู้ดูแลระบบ"); }
    let Ok(c) = st.db.get().await else { return db_err() };
    let name = clip(&b.name.unwrap_or_default(), 120);
    if name.is_empty() { return bad("กรุณาระบุชื่อแหล่งที่มา"); }
    let key = norm(&name);
    if sources(&c).await.iter().any(|x| norm(&s(x, "name")) == key) { return bad("มีแหล่งที่มานี้อยู่แล้ว"); }
    let mut sup = b.supplierId.unwrap_or(0);
    if sup == 0 {
        if let Ok(rows) = c.query("SELECT id,name FROM suppliers", &[]).await {
            if let Some(r) = rows.iter().find(|r| norm(&r.get::<_, String>(1)) == key) { sup = r.get(0); }
        }
    } else if c.query_opt("SELECT 1 FROM suppliers WHERE id=$1", &[&sup]).await.ok().flatten().is_none() { return bad("ไม่พบผู้ขายที่เลือก"); }
    if let Err(e) = c.execute("INSERT INTO qc_sources(name,supplier_id,created_at) VALUES($1,$2,$3)", &[&name, &sup, &now_iso()]).await {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}"));
    }
    let _ = eform::audit(&c, &u, "qc_source_create", "qc_source", &name, &format!("supplier_id={sup}")).await;
    Json(json!({ "ok": true, "sources": sources(&c).await })).into_response()
}

/// แก้แหล่งที่มา: ผูกผู้ขาย / เปิด-ปิดใช้งาน (ไม่ลบ เพื่อให้ใบตรวจเดิมอ้างถึงได้)
pub async fn source_update(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<SourceReq>) -> Response {
    if !eform::is_admin(&u.role) { return forbid("เฉพาะผู้ดูแลระบบ"); }
    let Ok(c) = st.db.get().await else { return db_err() };
    if let Some(sup) = b.supplierId {
        if sup != 0 && c.query_opt("SELECT 1 FROM suppliers WHERE id=$1", &[&sup]).await.ok().flatten().is_none() { return bad("ไม่พบผู้ขายที่เลือก"); }
        let _ = c.execute("UPDATE qc_sources SET supplier_id=$2 WHERE id=$1", &[&id, &sup]).await;
    }
    if let Some(a) = b.active { let _ = c.execute("UPDATE qc_sources SET active=$2 WHERE id=$1", &[&id, &a]).await; }
    let _ = eform::audit(&c, &u, "qc_source_update", "qc_source", &id.to_string(), &format!("supplier={:?} active={:?}", b.supplierId, b.active)).await;
    Json(json!({ "ok": true, "sources": sources(&c).await })).into_response()
}

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct SettingsReq { formCodes: HashMap<String, String> }

/// แบบฟอร์มที่ใช้ต่อประเภทสินค้า (ผู้ดูแลระบบ) — มีผลกับใบตรวจที่สร้างใหม่เท่านั้น
pub async fn settings(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<SettingsReq>) -> Response {
    if !eform::is_admin(&u.role) { return forbid("เฉพาะผู้ดูแลระบบ"); }
    let Ok(c) = st.db.get().await else { return db_err() };
    for (k, v) in &b.formCodes {
        if product(k).is_none() { return bad("ประเภทสินค้าไม่ถูกต้อง"); }
        let v = clip(v, 40);
        if !st.by_code.contains_key(&v) { return bad(&format!("ไม่พบ {v} ในทะเบียนเอกสาร")); }
        let _ = c.execute("INSERT INTO qc_settings(key,value) VALUES($1,$2) ON CONFLICT(key) DO UPDATE SET value=$2", &[&format!("form:{k}"), &v]).await;
        let _ = eform::audit(&c, &u, "qc_settings", "qc_settings", &format!("form:{k}"), &v).await;
    }
    meta(State(st), Extension(u)).await
}

// ---------- ใบตรวจ ----------

pub async fn list(State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    match c.query(&format!("SELECT {ICOLS} FROM qc_inspections q ORDER BY q.id DESC LIMIT 2000"), &[]).await {
        Ok(rows) => Json(Value::Array(rows.iter().map(|r| { let mut x = row_json(r); x["can"] = can_flags(&u, &x); x }).collect())).into_response(),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("อ่านรายการไม่ได้: {e}")),
    }
}

pub async fn get(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response { detail_resp(&st, &u, id).await }

#[derive(Deserialize, Default)]
#[allow(non_snake_case)]
pub struct Header { sourceId: Option<i64>, lot: Option<String>, poNo: Option<String>, qty: Option<String>, inspectDate: Option<String>, note: Option<String> }

async fn apply_header(c: &impl deadpool_postgres::GenericClient, q: &mut Value, h: Header) -> Result<(), Response> {
    if let Some(id) = h.sourceId {
        let r = c.query_opt("SELECT name,supplier_id,active FROM qc_sources WHERE id=$1", &[&id]).await.ok().flatten().ok_or_else(|| bad("ไม่พบแหล่งที่มา"))?;
        if !r.get::<_, bool>(2) && i(q, "sourceId") != id { return Err(bad("แหล่งที่มานี้ปิดใช้งานแล้ว")); }
        q["sourceId"] = json!(id); q["sourceName"] = json!(r.get::<_, String>(0)); q["supplierId"] = json!(r.get::<_, i64>(1));
    }
    for (k, v, n) in [("lot", h.lot, 80), ("poNo", h.poNo, 80), ("qty", h.qty, 60), ("note", h.note, 2000)] {
        if let Some(x) = v { q[k] = json!(clip(&x, n)); }
    }
    if let Some(d) = h.inspectDate {
        let d = clip(&d, 10);
        if !valid_date(&d) || d > capa::today() { return Err(bad("วันที่ตรวจไม่ถูกต้อง (ต้องไม่เกินวันนี้)")); }
        q["inspectDate"] = json!(d);
    }
    if s(q, "lot").is_empty() { return Err(bad("กรุณาระบุ Lot")); }
    if i(q, "sourceId") == 0 { return Err(bad("กรุณาเลือกสายการผลิต/แหล่งที่มา")); }
    Ok(())
}

async fn new_draft(c: &impl deadpool_postgres::GenericClient, st: &S, u: &AuthUser, p: &Product, q: &Value, parent: i64) -> Result<i64, Response> {
    let form = form_for(c, p).await;
    if crate::doccontrol::is_obsolete(c, &form).await { return Err(err(StatusCode::CONFLICT, &format!("แบบฟอร์ม {form} ยกเลิกใช้แล้ว — แจ้งผู้ดูแลเปลี่ยนแบบฟอร์มในหน้าตั้งค่า"))); }
    let rev = crate::doccontrol::current_rev(st, c, &form).await;
    let year = eform::be_year_now();
    let seq: i64 = c.query_one(
        "INSERT INTO form_seq(form_code,year_be,last_seq) VALUES('DRAFT-QC',$1,1) ON CONFLICT(form_code,year_be) DO UPDATE SET last_seq=form_seq.last_seq+1 RETURNING last_seq", &[&year],
    ).await.map(|r| r.get(0)).map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    let now = now_iso();
    c.query_one(
        "INSERT INTO qc_inspections(ref_no,product,form_code,form_rev,source_id,source_name,supplier_id,lot,po_no,qty,inspect_date,note,parent_id,
           inspector_code,inspector_name,created_at,updated_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$16) RETURNING id",
        &[&format!("DRAFT-{seq:04}"), &p.key.to_string(), &form, &rev, &i(q, "sourceId"), &s(q, "sourceName"), &i(q, "supplierId"), &s(q, "lot"), &s(q, "poNo"),
          &s(q, "qty"), &s(q, "inspectDate"), &s(q, "note"), &parent, &u.emp_code, &u.name, &now],
    ).await.map(|r| r.get(0)).map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, &format!("บันทึกไม่สำเร็จ: {e}")))
}

#[derive(Deserialize)]
pub struct CreateReq { product: String, #[serde(flatten)] header: Header }

/// สร้างใบตรวจ (ร่าง) — ผู้บันทึก QC (ทุกบทบาทยกเว้นผู้อ่านอย่างเดียว)
pub async fn create(State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<CreateReq>) -> Response {
    if u.role == "viewer" { return forbid("บัญชีผู้อ่านอย่างเดียวบันทึกไม่ได้"); }
    let Some(p) = product(&b.product) else { return bad("กรุณาเลือกประเภทสินค้า") };
    let Ok(c) = st.db.get().await else { return db_err() };
    let mut q = json!({ "sourceId": 0, "lot": "", "inspectDate": capa::today() });
    if let Err(x) = apply_header(&c, &mut q, b.header).await { return x; }
    let id = match new_draft(&c, &st, &u, p, &q, 0).await { Ok(x) => x, Err(x) => return x };
    let q = load(&c, id).await.unwrap_or_default();
    event(&c, id, "create", &u, &format!("{} · Lot {}", p.name, s(&q, "lot"))).await;
    audit(&c, &u, "qc_create", &q, &format!("{} Lot {}", p.name, s(&q, "lot"))).await;
    detail_resp(&st, &u, id).await
}

#[derive(Deserialize)]
pub struct SaveReq { version: i64, #[serde(default)] header: Option<Header>, #[serde(default)] rows: Option<Vec<RowIn>> }

/// บันทึกหัวใบและผลตรวจ (ร่าง/ส่งกลับ เฉพาะผู้ตรวจ) — server ตัดสินผลใหม่ทุกครั้ง
pub async fn save(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<SaveReq>) -> Response {
    let Ok(mut c) = st.db.get().await else { return db_err() };
    let Some(mut q) = load(&c, id).await else { return not_found() };
    if can_flags(&u, &q)["edit"] != json!(true) { return forbid("แก้ไขได้เฉพาะผู้ตรวจ ขณะเป็นร่างหรือถูกส่งกลับ"); }
    let Some(p) = product(&s(&q, "product")) else { return bad("ประเภทสินค้าไม่ถูกต้อง") };
    if let Some(h) = b.header { if let Err(x) = apply_header(&c, &mut q, h).await { return x; } }
    // ตรวจและตัดสินผลทุกแถวก่อนเขียน
    let mut judged: Vec<(RowIn, &'static str)> = vec![];
    if let Some(rows) = &b.rows {
        for r in rows {
            let Some(it) = p.items.iter().find(|x| x.key == r.itemKey) else { return bad("หัวข้อตรวจไม่ถูกต้อง") };
            if !(1..=SAMPLES).contains(&r.sample) { return bad("ลำดับตัวอย่างไม่ถูกต้อง"); }
            if judged.iter().any(|(x, _)| x.itemKey == r.itemKey && x.sample == r.sample) { return bad("ข้อมูลตัวอย่างซ้ำ"); }
            let mut r = r.clone();
            r.spec = clip(&r.spec, 20); r.value = clip(&r.value, 20); r.choice = clip(&r.choice, 40); r.text = clip(&r.text, 500);
            r.manual = clip(&r.manual, 10); r.note = clip(&r.note, 1000);
            let res = match judge_row(it, &r) { Ok(x) => x, Err(m) => return bad(&format!("ตัวอย่างที่ {}: {m}", r.sample)) };
            judged.push((r, res));
        }
    }
    let Ok(tx) = c.transaction().await else { return db_err() };
    let n = tx.execute(
        "UPDATE qc_inspections SET version=version+1,source_id=$3,source_name=$4,supplier_id=$5,lot=$6,po_no=$7,qty=$8,inspect_date=$9,note=$10,updated_at=$11
         WHERE id=$1 AND version=$2 AND status IN ('draft','returned')",
        &[&id, &b.version, &i(&q, "sourceId"), &s(&q, "sourceName"), &i(&q, "supplierId"), &s(&q, "lot"), &s(&q, "poNo"), &s(&q, "qty"), &s(&q, "inspectDate"), &s(&q, "note"), &now_iso()],
    ).await.unwrap_or(0);
    if n == 0 { return stale(); }
    if b.rows.is_some() {
        if tx.execute("DELETE FROM qc_rows WHERE inspection_id=$1", &[&id]).await.is_err() { return db_err(); }
        for (r, res) in &judged {
            if tx.execute("INSERT INTO qc_rows(inspection_id,item_key,sample,spec,value,choice,text,manual,note,result) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
                &[&id, &r.itemKey, &r.sample, &r.spec, &r.value, &r.choice, &r.text, &r.manual, &r.note, &res.to_string()]).await.is_err() { return db_err(); }
        }
    }
    let tuples: Vec<(String, i64, String)> = if b.rows.is_some() { judged.iter().map(|(r, x)| (r.itemKey.clone(), r.sample, x.to_string())).collect() } else {
        rows_of(&tx, id).await.iter().map(|r| (s(r, "itemKey"), i(r, "sample"), s(r, "result"))).collect()
    };
    let (_, result, fails) = summarize(p, &tuples);
    let _ = tx.execute("UPDATE qc_inspections SET result=$2,fail_items=$3 WHERE id=$1", &[&id, &result.to_string(), &fails.join(", ")]).await;
    if tx.commit().await.is_err() { return db_err(); }
    let c = &c;
    let note = format!("ผล {}{}", result_th(result), if fails.is_empty() { String::new() } else { format!(" · ไม่ผ่าน: {}", fails.join(", ")) });
    event(c, id, "save", &u, &note).await;
    audit(c, &u, "qc_save", &q, &note).await;
    detail_resp(&st, &u, id).await
}

pub fn result_th(r: &str) -> &'static str { match r { "pass" => "ผ่าน", "fail" => "ไม่ผ่าน", _ => "ยังตรวจไม่ครบ" } }

#[derive(Deserialize)]
pub struct VerReq { version: i64 }

/// ส่งตรวจทาน — ออกเลขที่ครั้งแรกใน transaction (ส่งซ้ำ/ส่งพร้อมกันไม่ได้เลขซ้ำ เพราะเงื่อนไข version + status)
pub async fn submit(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<VerReq>) -> Response {
    let Ok(mut c) = st.db.get().await else { return db_err() };
    let Some(q) = load(&c, id).await else { return not_found() };
    if can_flags(&u, &q)["submit"] != json!(true) { return forbid("ส่งได้เฉพาะผู้ตรวจ ขณะเป็นร่างหรือถูกส่งกลับ"); }
    if q["version"] != json!(b.version) { return stale(); }
    let Some(p) = product(&s(&q, "product")) else { return bad("ประเภทสินค้าไม่ถูกต้อง") };
    let (rows, files) = (rows_of(&c, id).await, files_of(&c, id).await);
    let g = submit_gaps(p, &rows, &files);
    if !g.is_empty() { return bad(&format!("ยังส่งไม่ได้: {}", g.join(" · "))); }
    let Ok(tx) = c.transaction().await else { return db_err() };
    // ล็อกแถวก่อนออกเลข
    let locked = tx.query_opt("SELECT ref_no FROM qc_inspections WHERE id=$1 AND version=$2 AND status IN ('draft','returned') FOR UPDATE", &[&id, &b.version]).await.ok().flatten();
    let Some(row) = locked else { return stale() };
    let mut ref_no: String = row.get(0);
    if ref_no.starts_with("DRAFT-") || ref_no.is_empty() {
        let year = eform::be_year_now();
        let code = s(&q, "formCode");
        let seq: i64 = match tx.query_one(
            "INSERT INTO form_seq(form_code,year_be,last_seq) VALUES($1,$2,1) ON CONFLICT(form_code,year_be) DO UPDATE SET last_seq=form_seq.last_seq+1 RETURNING last_seq",
            &[&code, &year]).await { Ok(r) => r.get(0), Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()) };
        ref_no = format!("{code}-{year}-{seq:04}");
    }
    let now = now_iso();
    if tx.execute("UPDATE qc_inspections SET version=version+1,ref_no=$2,status='review',submitted_at=CASE WHEN submitted_at='' THEN $3 ELSE submitted_at END,updated_at=$3 WHERE id=$1",
        &[&id, &ref_no, &now]).await.is_err() { return db_err(); }
    if tx.commit().await.is_err() { return db_err(); }
    let c = &c;
    let q = load(c, id).await.unwrap_or(q);
    let note = format!("{ref_no} · ผล {}", result_th(&s(&q, "result")));
    event(c, id, "submit", &u, &note).await;
    audit(c, &u, "qc_submit", &q, &note).await;
    detail_resp(&st, &u, id).await
}

#[derive(Deserialize)]
pub struct ReviewReq { version: i64, action: String, comment: Option<String> }

/// ตรวจทาน (หัวหน้า QC = ผู้อนุมัติขึ้นไป · ไม่ใช่ผู้ตรวจของใบนี้): อนุมัติ / ส่งกลับพร้อมเหตุผล
pub async fn review(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<ReviewReq>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let Some(q) = load(&c, id).await else { return not_found() };
    if s(&q, "inspectorCode") == u.emp_code { return forbid("ผู้ตรวจอนุมัติใบของตนเองไม่ได้"); }
    if can_flags(&u, &q)["review"] != json!(true) { return forbid("ตรวจทานได้เฉพาะผู้อนุมัติขึ้นไป ขณะใบรอตรวจทาน"); }
    let comment = clip(&b.comment.unwrap_or_default(), 2000);
    let status = match b.action.as_str() {
        "approve" => "approved",
        "return" => { if comment.is_empty() { return bad("กรุณาระบุเหตุผลที่ส่งกลับ"); } "returned" }
        _ => return bad("การดำเนินการไม่ถูกต้อง"),
    };
    let now = now_iso();
    let n = c.execute("UPDATE qc_inspections SET version=version+1,status=$3,reviewer_code=$4,reviewer_name=$5,reviewed_at=$6,review_comment=$7,updated_at=$6
                       WHERE id=$1 AND version=$2 AND status='review'",
        &[&id, &b.version, &status.to_string(), &u.emp_code, &u.name, &now, &comment]).await.unwrap_or(0);
    if n == 0 { return stale(); }
    let note = if comment.is_empty() { String::new() } else { comment.clone() };
    event(&c, id, if status == "approved" { "approve" } else { "return" }, &u, &note).await;
    audit(&c, &u, if status == "approved" { "qc_approve" } else { "qc_return" }, &q, &note).await;
    detail_resp(&st, &u, id).await
}

#[derive(Deserialize)]
pub struct CancelReq { version: i64, reason: String }

/// ยกเลิกใบ (ร่าง/ส่งกลับ) พร้อมเหตุผล — ไม่ลบ ใบที่มีเลขแล้วยังอยู่ในระบบ
pub async fn cancel(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<CancelReq>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let Some(q) = load(&c, id).await else { return not_found() };
    if can_flags(&u, &q)["cancel"] != json!(true) { return forbid("ยกเลิกได้เฉพาะผู้ตรวจหรือผู้ดูแล ขณะเป็นร่างหรือถูกส่งกลับ"); }
    let reason = clip(&b.reason, 1000);
    if reason.is_empty() { return bad("กรุณาระบุเหตุผล"); }
    let n = c.execute("UPDATE qc_inspections SET version=version+1,status='cancelled',cancel_reason=$3,updated_at=$4 WHERE id=$1 AND version=$2 AND status IN ('draft','returned')",
        &[&id, &b.version, &reason, &now_iso()]).await.unwrap_or(0);
    if n == 0 { return stale(); }
    event(&c, id, "cancel", &u, &reason).await;
    audit(&c, &u, "qc_cancel", &q, &reason).await;
    detail_resp(&st, &u, id).await
}

/// ตรวจซ้ำ — สร้างใบใหม่ (ร่าง) เชื่อมใบเดิม · สินค้า/แหล่งที่มา/Lot เดิม · ผลเดิมไม่เปลี่ยน
pub async fn retest(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let Some(q) = load(&c, id).await else { return not_found() };
    if can_flags(&u, &q)["retest"] != json!(true) { return forbid("ตรวจซ้ำได้เฉพาะใบที่อนุมัติแล้วและผลไม่ผ่าน"); }
    if let Ok(Some(r)) = c.query_opt("SELECT ref_no FROM qc_inspections WHERE parent_id=$1 AND status IN ('draft','review','returned')", &[&id]).await {
        return bad(&format!("มีใบตรวจซ้ำที่ยังไม่เสร็จอยู่แล้ว ({})", r.get::<_, String>(0)));
    }
    let Some(p) = product(&s(&q, "product")) else { return bad("ประเภทสินค้าไม่ถูกต้อง") };
    let mut h = q.clone();
    h["inspectDate"] = json!(capa::today());
    h["note"] = json!(format!("ตรวจซ้ำจาก {}", s(&q, "refNo")));
    let nid = match new_draft(&c, &st, &u, p, &h, id).await { Ok(x) => x, Err(x) => return x };
    let nq = load(&c, nid).await.unwrap_or_default();
    event(&c, nid, "retest_of", &u, &s(&q, "refNo")).await;
    event(&c, id, "retest", &u, &s(&nq, "refNo")).await;
    audit(&c, &u, "qc_retest", &q, &s(&nq, "refNo")).await;
    detail_resp(&st, &u, nid).await
}

// ---------- ไฟล์แนบ / รูปหลักฐาน ----------

const IMG_EXT: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "heic"];
fn content_type(ext: &str) -> &'static str {
    match ext { "jpg" | "jpeg" => "image/jpeg", "png" => "image/png", "webp" => "image/webp", "gif" => "image/gif", "heic" => "image/heic", "pdf" => "application/pdf", _ => "application/octet-stream" }
}

#[derive(Deserialize)]
#[allow(non_snake_case)]
pub struct FileReq { itemKey: String, sample: i64, filename: String, data: String }

/// แนบรูป/ไฟล์หลักฐานต่อหัวข้อและตัวอย่าง (รูปภาพหรือ PDF ไม่เกิน 50MB) — เฉพาะผู้ตรวจขณะแก้ไขได้
pub async fn file_add(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>, Json(b): Json<FileReq>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let Some(q) = load(&c, id).await else { return not_found() };
    if can_flags(&u, &q)["edit"] != json!(true) { return forbid("แนบไฟล์ได้เฉพาะผู้ตรวจ ขณะเป็นร่างหรือถูกส่งกลับ"); }
    let Some(p) = product(&s(&q, "product")) else { return bad("ประเภทสินค้าไม่ถูกต้อง") };
    if !b.itemKey.is_empty() && !p.items.iter().any(|x| x.key == b.itemKey) { return bad("หัวข้อตรวจไม่ถูกต้อง"); }
    if !(0..=SAMPLES).contains(&b.sample) { return bad("ลำดับตัวอย่างไม่ถูกต้อง"); }
    let ext = b.filename.rsplit('.').next().unwrap_or("").to_lowercase();
    if !IMG_EXT.contains(&ext.as_str()) && ext != "pdf" { return bad("แนบได้เฉพาะรูปภาพ (jpg png webp heic) หรือ PDF"); }
    let Ok(bytes) = B64.decode(b.data.trim()) else { return bad("ไฟล์ไม่ถูกต้อง") };
    if bytes.is_empty() { return bad("ไฟล์ว่าง"); }
    if bytes.len() > 50 * 1024 * 1024 { return bad("ไฟล์ใหญ่เกิน 50MB"); }
    let stored = format!("{id}-{}-{}.{ext}", chrono::Utc::now().format("%Y%m%d%H%M%S%3f"), eform::new_token("q").chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect::<String>());
    let dir = st.docs_root.join("storage").join("qc");
    let _ = std::fs::create_dir_all(&dir);
    if std::fs::write(dir.join(&stored), &bytes).is_err() { return err(StatusCode::INTERNAL_SERVER_ERROR, "เก็บไฟล์ไม่ได้"); }
    let name: String = b.filename.chars().filter(|c| *c != '/' && *c != '\\' && !c.is_control()).take(120).collect();
    if c.execute("INSERT INTO qc_files(inspection_id,item_key,sample,filename,stored_name,by_code,by_name,created_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
        &[&id, &b.itemKey, &b.sample, &name, &stored, &u.emp_code, &u.name, &now_iso()]).await.is_err() { return db_err(); }
    let _ = c.execute("UPDATE qc_inspections SET version=version+1,updated_at=$2 WHERE id=$1", &[&id, &now_iso()]).await;
    let label = p.items.iter().find(|x| x.key == b.itemKey).map(|x| x.label).unwrap_or("ทั้งใบ");
    let note = format!("{name} · {label}{}", if b.sample > 0 { format!(" ตัวอย่างที่ {}", b.sample) } else { String::new() });
    event(&c, id, "file_add", &u, &note).await;
    audit(&c, &u, "qc_file_add", &q, &note).await;
    detail_resp(&st, &u, id).await
}

pub async fn file_delete(Path(fid): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let Some(r) = c.query_opt("SELECT inspection_id,filename,stored_name FROM qc_files WHERE id=$1", &[&fid]).await.ok().flatten() else { return err(StatusCode::NOT_FOUND, "ไม่พบไฟล์") };
    let id: i64 = r.get(0);
    let Some(q) = load(&c, id).await else { return not_found() };
    if can_flags(&u, &q)["edit"] != json!(true) { return forbid("ลบไฟล์ได้เฉพาะผู้ตรวจ ขณะเป็นร่างหรือถูกส่งกลับ"); }
    let _ = c.execute("DELETE FROM qc_files WHERE id=$1", &[&fid]).await;
    let _ = std::fs::remove_file(st.docs_root.join("storage").join("qc").join(r.get::<_, String>(2)));
    let _ = c.execute("UPDATE qc_inspections SET version=version+1,updated_at=$2 WHERE id=$1", &[&id, &now_iso()]).await;
    let name: String = r.get(1);
    event(&c, id, "file_delete", &u, &name).await;
    audit(&c, &u, "qc_file_delete", &q, &name).await;
    detail_resp(&st, &u, id).await
}

/// เปิดไฟล์แนบ (ต้อง login — ผ่าน require_auth) · รูปแสดงในหน้าได้ทันที
pub async fn file_get(Path(fid): Path<i64>, State(st): State<S>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let Some(r) = c.query_opt("SELECT filename,stored_name FROM qc_files WHERE id=$1", &[&fid]).await.ok().flatten() else { return err(StatusCode::NOT_FOUND, "ไม่พบไฟล์") };
    let (filename, stored): (String, String) = (r.get(0), r.get(1));
    let Ok(bytes) = std::fs::read(st.docs_root.join("storage").join("qc").join(&stored)) else { return err(StatusCode::NOT_FOUND, "อ่านไฟล์ไม่ได้") };
    let ext = stored.rsplit('.').next().unwrap_or("").to_lowercase();
    Response::builder()
        .header(header::CONTENT_TYPE, content_type(&ext))
        .header(header::CONTENT_DISPOSITION, format!("inline; filename*=UTF-8''{}", crate::pct(&filename)))
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .unwrap()
}

// ---------- งานของฉัน / สรุป ----------

/// งาน QC ที่รอผู้ใช้คนนี้ — ใช้ทั้งแดชบอร์ด QC และกระดิ่งแจ้งเตือน
pub async fn tasks(c: &impl deadpool_postgres::GenericClient, u: &AuthUser) -> Vec<Value> {
    let mut out = vec![];
    let Ok(rows) = c.query(&format!("SELECT {ICOLS} FROM qc_inspections q WHERE q.status IN ('draft','review','returned','approved') ORDER BY q.id"), &[]).await else { return out };
    for r in rows {
        let q = row_json(&r);
        let mine = s(&q, "inspectorCode") == u.emp_code;
        let label = format!("{} Lot {}", s(&q, "productName"), s(&q, "lot"));
        let (kind, title, level) = match s(&q, "status").as_str() {
            "review" if !mine && eform::can_approve(&u.role) => ("review", format!("รอตรวจทานใบตรวจ QC: {label}"), "todo"),
            "returned" if mine => ("returned", format!("ใบตรวจ QC ถูกส่งกลับแก้ไข: {label}"), "soon"),
            "draft" if mine => ("draft", format!("ใบตรวจ QC ร่างค้าง: {label}"), "todo"),
            "approved" if mine && s(&q, "result") == "fail" && i(&q, "retests") == 0 => ("ng", format!("ไม่ผ่าน รอจัดการหรือตรวจซ้ำ: {label}"), "todo"),
            _ => continue,
        };
        let detail = match kind {
            "returned" => format!("เหตุผล: {}", s(&q, "reviewComment")),
            "ng" => format!("ไม่ผ่าน: {}", s(&q, "failItems")),
            _ => format!("ผู้ตรวจ {} · ผล {}", s(&q, "inspectorName"), result_th(&s(&q, "result"))),
        };
        out.push(json!({ "id": i(&q, "id"), "refNo": s(&q, "refNo"), "kind": kind, "title": title, "detail": detail, "level": level }));
    }
    out
}

/// สรุปตัวเลขสำหรับแดชบอร์ดรวม QC / NCR และงานของฉัน
pub async fn summary(State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return db_err() };
    let month = capa::today()[..7].to_string();
    let r = c.query_one(
        "SELECT COUNT(*) FILTER (WHERE status<>'cancelled'),
                COUNT(*) FILTER (WHERE status<>'cancelled' AND left(inspect_date,7)=$1),
                COUNT(*) FILTER (WHERE status='review'),
                COUNT(*) FILTER (WHERE status IN ('review','approved') AND result='fail'),
                COUNT(*) FILTER (WHERE status IN ('draft','returned')),
                COUNT(*) FILTER (WHERE status='approved' AND result='pass')
         FROM qc_inspections", &[&month]).await;
    let Ok(r) = r else { return db_err() };
    let n = |k: usize| r.get::<_, i64>(k);
    Json(json!({
        "qc": { "total": n(0), "thisMonth": n(1), "review": n(2), "fail": n(3), "open": n(4), "passed": n(5) },
        "tasks": tasks(&c, &u).await,
    })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(key: &str, spec: &str, value: &str) -> RowIn { RowIn { itemKey: key.into(), sample: 1, spec: spec.into(), value: value.into(), ..Default::default() } }

    #[test]
    fn panel_diameter_boundaries() {
        let it = &PANEL[0];
        assert_eq!(judge_row(it, &row("diameter", "4", "3.9")).unwrap(), "pass");
        assert_eq!(judge_row(it, &row("diameter", "4", "4.1")).unwrap(), "pass");
        assert_eq!(judge_row(it, &row("diameter", "4", "3.89")).unwrap(), "fail");
        assert_eq!(judge_row(it, &row("diameter", "4", "4.11")).unwrap(), "fail");
        assert_eq!(judge_row(it, &row("diameter", "4", "")).unwrap(), "");
        assert_eq!(judge_row(it, &row("diameter", "", "")).unwrap(), "");
        assert!(judge_row(it, &row("diameter", "3.5", "3.5")).is_err());
        assert!(judge_row(it, &row("diameter", "4", "abc")).is_err());
    }
    #[test]
    fn wire_diameter_and_weight() {
        let d = &WIRE[0];
        assert_eq!(judge_row(d, &row("diameter", "5", "5.05")).unwrap(), "pass");
        assert_eq!(judge_row(d, &row("diameter", "5", "4.95")).unwrap(), "pass");
        assert_eq!(judge_row(d, &row("diameter", "5", "5.06")).unwrap(), "fail");
        let z = &ZINC[0];
        assert_eq!(judge_row(z, &row("diameter", "2.4", "2.35")).unwrap(), "pass");
        assert_eq!(judge_row(z, &row("diameter", "2.4", "2.34")).unwrap(), "fail");
        assert_eq!(judge_row(&WEIGHT, &row("weight", "500", "499.5")).unwrap(), "pass");
        assert_eq!(judge_row(&WEIGHT, &row("weight", "500", "500.51")).unwrap(), "fail");
        assert_eq!(judge_row(&WEIGHT, &row("weight", "500", "")).unwrap(), "");
        assert!(judge_row(&WEIGHT, &row("weight", "0", "1")).is_err());
    }
    #[test]
    fn choices_and_manual() {
        let weld = &PANEL[3];
        let mut r = RowIn { itemKey: "weld".into(), sample: 1, choice: "ติดดี".into(), ..Default::default() };
        assert_eq!(judge_row(weld, &r).unwrap(), "pass");
        r.choice = "มีหลุด".into();
        r.manual = "pass".into(); // เลือกผ่านเองไม่ได้ ระบบตัดสินจากตัวเลือก
        assert_eq!(judge_row(weld, &r).unwrap(), "fail");
        r.choice = "อื่น ๆ".into();
        assert!(judge_row(weld, &r).is_err());
        // เกณฑ์รอยืนยัน: ผู้ตรวจตัดสินเอง · ยังไม่เลือกผล = ยังไม่ได้ตรวจ
        let rust = &WIRE[1];
        let mut r = RowIn { itemKey: "surface".into(), sample: 1, choice: "ไม่พบ".into(), ..Default::default() };
        assert_eq!(judge_row(rust, &r).unwrap(), "");
        r.manual = "pass".into();
        assert_eq!(judge_row(rust, &r).unwrap(), "pass");
        // สังกะสี: ระบบไม่ตัดสินจากค่า
        let zn = &ZINC[2];
        let r = RowIn { itemKey: "zinc".into(), sample: 1, value: "10".into(), choice: "กรัม/ตร.ม.".into(), ..Default::default() };
        assert_eq!(judge_row(zn, &r).unwrap(), "");
    }
    #[test]
    fn aggregation() {
        assert_eq!(item_result(&["pass", "pass"]), "pass");
        assert_eq!(item_result(&["pass", ""]), "");
        assert_eq!(item_result(&["", "fail"]), "fail");
        assert_eq!(overall(&["pass", "pass"]), "pass");
        assert_eq!(overall(&["pass", ""]), "incomplete");
        assert_eq!(overall(&["", "fail"]), "fail");
        let rows: Vec<(String, i64, String)> = PANEL.iter().flat_map(|it| (1..=SAMPLES).map(move |n| (it.key.to_string(), n, "pass".to_string()))).collect();
        let (_, r, f) = summarize(&PRODUCTS[2], &rows);
        assert_eq!((r, f.len()), ("pass", 0));
    }
    #[test]
    fn templates_have_unique_keys() {
        for p in PRODUCTS {
            let mut keys: Vec<&str> = p.items.iter().map(|x| x.key).collect();
            keys.sort(); keys.dedup();
            assert_eq!(keys.len(), p.items.len(), "{}", p.key);
        }
    }
}
