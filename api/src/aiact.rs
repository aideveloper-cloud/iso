// ผู้ช่วย AI สั่งแก้ไขข้อมูลในระบบ — "เสนอ → ผู้ใช้ยืนยัน → บันทึก" (ไม่มีการเขียนข้อมูลจนกว่าผู้ใช้กดยืนยันเอง)
//   1) แชทเรียกเครื่องมือ propose_change → ตรวจรายการ สิทธิ์เบื้องต้น และค่าที่จะเปลี่ยน → เก็บเป็นรายการรอยืนยันใน ai_actions (ยังไม่แตะข้อมูลจริง)
//   2) หน้าแชทแสดงการ์ด ค่าเดิม → ค่าใหม่ ให้ผู้ใช้ตรวจ แล้วกด "ยืนยันบันทึก" หรือ "ยกเลิก"
//   3) ยืนยัน → เรียก API เดิมของโมดูลนั้นด้วยตัวตนของผู้ใช้ (สิทธิ์ การตรวจค่า และกันแก้ทับ ใช้กติกาเดียวกับหน้าเว็บ)
//   4) บันทึกประวัติ: ใครสั่ง ข้อความที่สั่ง ค่าเดิม → ค่าใหม่ ผล และเวลา (ai_actions + บันทึกการใช้งาน audit_log)
//   งานที่ต้องลงนามด้วย PIN (อนุมัติ ส่งทวนสอบ รับทราบเอกสาร) ไม่เปิดให้ AI ทำ — ผู้ใช้ทำเองในเมนู
use crate::eform::{self, AuthUser};
use crate::{err, now_iso, S};
use axum::{
    body::to_bytes,
    extract::{Extension, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS ai_actions(
  id BIGSERIAL PRIMARY KEY,
  chat_id BIGINT,
  emp_code TEXT NOT NULL,
  emp_name TEXT NOT NULL,
  request TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL,
  module TEXT NOT NULL,
  target_ref TEXT NOT NULL,
  target_id BIGINT NOT NULL DEFAULT 0,
  summary TEXT NOT NULL,
  changes TEXT NOT NULL DEFAULT '[]',
  payload TEXT NOT NULL DEFAULT '{}',
  base_version BIGINT NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'proposed',
  result TEXT NOT NULL DEFAULT '',
  channel TEXT NOT NULL DEFAULT 'web',
  created_at TEXT NOT NULL,
  decided_at TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS idx_aiact_emp ON ai_actions(emp_code, id);
";

/// รายการรอยืนยันหมดอายุหลังเวลานี้ (ข้อมูลอาจเปลี่ยนไปแล้ว ให้สั่งใหม่)
const EXPIRE_MIN: i64 = 30;

fn s(v: &Value, k: &str) -> String { v[k].as_str().map(|x| x.to_string()).unwrap_or_else(|| if v[k].is_null() { String::new() } else { v[k].to_string() }) }
fn bad(m: &str) -> Response { err(StatusCode::BAD_REQUEST, m) }

/// โมดูลที่แก้ไขได้: (ชื่อโมดูล, ชื่อไทย, ตาราง, คอลัมน์รหัสอ้างอิง, คีย์ในผลของ GET)
const MODULES: [(&str, &str, &str, &str, &str); 5] = [
    ("capa", "CAR/DAR/PAR", "actions", "ref_no", "action"),
    ("kpi", "วัตถุประสงค์คุณภาพ (KPI)", "kpi_objectives", "code", "objective"),
    ("risk", "ความเสี่ยงและโอกาส", "risks", "ref_no", "risk"),
    ("supplier", "ผู้ขาย", "suppliers", "code", "supplier"),
    ("equipment", "เครื่องมือวัด", "equipment", "code", "equipment"),
];

/// ฟิลด์ที่ AI เสนอแก้ได้ต่อโมดูล: (ชื่อฟิลด์ API, ชื่อไทย, ชนิด t=ข้อความ d=วันที่ n=ตัวเลข e=รหัสพนักงาน)
fn fields(module: &str) -> &'static [(&'static str, &'static str, char)] {
    match module {
        "capa" => &[("title", "เรื่อง", 't'), ("detail", "รายละเอียดปัญหา", 't'), ("dept", "แผนก", 't'), ("assigneeCode", "ผู้รับผิดชอบ", 'e'),
            ("priority", "ความสำคัญ", 't'), ("dueDate", "กำหนดแล้วเสร็จ", 'd'), ("containment", "การแก้ไขเบื้องต้น", 't'), ("rootCause", "สาเหตุ", 't'),
            ("actionTaken", "การแก้ไข/ป้องกันที่ทำ", 't'), ("progress", "ความคืบหน้า (%)", 'n'), ("verifyDue", "กำหนดทวนสอบ", 'd')],
        "kpi" => &[("title", "ตัวชี้วัด", 't'), ("dept", "แผนก", 't'), ("ownerCode", "ผู้รับผิดชอบ", 'e'), ("unit", "หน่วย", 't'), ("target", "เป้าหมาย", 'n'),
            ("frequency", "ความถี่", 't'), ("formula", "วิธีคำนวณ", 't'), ("plan", "แผนงาน", 't')],
        "risk" => &[("title", "ความเสี่ยง/โอกาส", 't'), ("detail", "รายละเอียด", 't'), ("dept", "แผนก", 't'), ("ownerCode", "ผู้รับผิดชอบ", 'e'),
            ("likelihood", "โอกาสเกิด (1-5)", 'n'), ("impact", "ผลกระทบ (1-5)", 'n'), ("existingControls", "มาตรการที่มีอยู่", 't'), ("plan", "แผนจัดการ", 't'),
            ("reviewDue", "กำหนดทบทวน", 'd')],
        "supplier" => &[("name", "ชื่อผู้ขาย", 't'), ("products", "สินค้า/บริการ", 't'), ("contact", "ผู้ติดต่อ", 't'), ("phone", "โทรศัพท์", 't'),
            ("email", "อีเมล", 't'), ("ownerCode", "ผู้ดูแล", 'e'), ("nextEval", "กำหนดประเมินครั้งถัดไป", 'd')],
        "equipment" => &[("name", "ชื่อเครื่องมือ", 't'), ("location", "ที่ตั้ง", 't'), ("dept", "แผนก", 't'), ("ownerCode", "ผู้ดูแล", 'e'),
            ("intervalMonths", "รอบสอบเทียบ (เดือน)", 'n'), ("nextDue", "กำหนดสอบเทียบครั้งถัดไป", 'd')],
        _ => &[],
    }
}

/// คำอธิบายเครื่องมือสำหรับ AI (รายการโมดูล/ฟิลด์ที่แก้ได้)
pub fn tool_help() -> String {
    let mods: Vec<String> = MODULES.iter().map(|m| format!("{} ({}): {}", m.0, m.1, fields(m.0).iter().map(|f| format!("{}={}", f.0, f.1)).collect::<Vec<_>>().join(", "))).collect();
    format!("เสนอการแก้ไขข้อมูลในระบบตามที่ผู้ใช้สั่ง — ยังไม่บันทึกจริง ระบบแสดงการ์ด ค่าเดิม → ค่าใหม่ ให้ผู้ใช้ตรวจและกดยืนยันเอง
ชนิด (kind):
- update: แก้ฟิลด์ของรายการ ระบุ module, ref (เลขที่/รหัส เช่น CAR-2569-003, KPI-001, RSK-..., SUP-001, EQ-001) และ changes {{ฟิลด์: ค่าใหม่}} · วันที่ใช้ YYYY-MM-DD · ผู้รับผิดชอบใช้รหัสพนักงาน
  {}
- kpi_result: บันทึกผล KPI ระบุ ref (รหัส KPI) และ changes {{period: \"YYYY-MM\", actual: ตัวเลข, note: ข้อความ}}
- risk_status: ปิด/เปิดรายการความเสี่ยงอีกครั้ง ระบุ ref และ changes {{action: \"close\"|\"reopen\", reason: เหตุผล}}
- supplier_status: เปลี่ยนสถานะผู้ขาย ระบุ ref และ changes {{status: \"approved\"|\"conditional\"|\"blocked\", reason: เหตุผล}}
- doc_share: ให้แผนกเห็นเอกสารเพิ่ม/เลิกให้เห็น ระบุ ref (รหัสเอกสาร) และ changes {{add: [\"PD\"], remove: [\"QC\"]}} (รหัสแผนก)", mods.join("\n  "))
}

async fn resp_json(r: Response) -> (StatusCode, Value) {
    let status = r.status();
    let body = to_bytes(r.into_body(), 4 * 1024 * 1024).await.unwrap_or_default();
    (status, serde_json::from_slice(&body).unwrap_or(json!({})))
}

async fn emp_name(c: &impl deadpool_postgres::GenericClient, code: &str) -> Option<String> {
    c.query_opt("SELECT name FROM employees WHERE emp_code=$1", &[&code]).await.ok().flatten().map(|r| r.get(0))
}

/// ค่าสำหรับแสดงผล (ว่าง = "—")
fn show(v: &Value) -> String {
    let t = match v { Value::Null => String::new(), Value::String(x) => x.clone(), x => x.to_string() };
    if t.trim().is_empty() { "—".into() } else { t }
}

fn valid_date(d: &str) -> bool { chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok() }

/// ตรวจและแปลงค่าใหม่ของฟิลด์ตามชนิด
fn coerce(kind: char, label: &str, v: &Value) -> Result<Value, String> {
    match kind {
        'n' => match v {
            Value::Number(_) => Ok(v.clone()),
            Value::String(x) => x.trim().trim_end_matches('%').parse::<f64>().map(|n| if n.fract() == 0.0 { json!(n as i64) } else { json!(n) })
                .map_err(|_| format!("{label} ต้องเป็นตัวเลข")),
            _ => Err(format!("{label} ต้องเป็นตัวเลข")),
        },
        'd' => { let d = show(v); if valid_date(&d) { Ok(json!(d)) } else { Err(format!("{label} ต้องเป็นวันที่รูปแบบ YYYY-MM-DD")) } }
        _ => Ok(json!(match v { Value::String(x) => x.trim().to_string(), Value::Null => String::new(), x => x.to_string() })),
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) { (Some(x), Some(y)) => (x - y).abs() < 1e-9, _ => show(a) == show(b) }
}

struct Proposal { kind: String, module: String, target_ref: String, target_id: i64, summary: String, changes: Vec<Value>, payload: Value, version: i64 }

/// โหลดรายการปัจจุบันผ่าน GET ของโมดูล (ได้ทั้งข้อมูลล่าสุดและสิทธิ์ can.* ของผู้ใช้คนนี้)
async fn load(st: &S, u: &AuthUser, module: &str, refno: &str) -> Result<(i64, Value), String> {
    let Some(m) = MODULES.iter().find(|m| m.0 == module) else { return Err(format!("ไม่รู้จักโมดูล {module}")) };
    let c = st.db.get().await.map_err(|_| "เชื่อมต่อฐานข้อมูลไม่ได้".to_string())?;
    let id: i64 = c.query_opt(&format!("SELECT id FROM {} WHERE upper({})=upper($1)", m.2, m.3), &[&refno.trim()]).await.ok().flatten()
        .map(|r| r.get(0)).ok_or_else(|| format!("ไม่พบ {} เลขที่/รหัส {refno}", m.1))?;
    drop(c);
    let r = match module {
        "capa" => crate::capa::get(Path(id), State(st.clone()), Extension(u.clone())).await,
        "kpi" => crate::kpi::get(Path(id), State(st.clone()), Extension(u.clone())).await,
        "risk" => crate::risks::get(Path(id), State(st.clone()), Extension(u.clone())).await,
        "supplier" => crate::suppliers::get(Path(id), State(st.clone()), Extension(u.clone())).await,
        _ => crate::calibration::get(Path(id), State(st.clone()), Extension(u.clone())).await,
    };
    let (code, v) = resp_json(r).await;
    if !code.is_success() { return Err(v["error"].as_str().unwrap_or("เปิดรายการไม่สำเร็จ").to_string()); }
    Ok((id, v[m.4].clone()))
}

fn can(cur: &Value, flag: &str) -> bool { cur["can"][flag] == json!(true) }

/// สร้างรายการรอยืนยัน (ยังไม่แก้ข้อมูลจริง)
async fn build(st: &S, u: &AuthUser, kind: &str, module: &str, refno: &str, ch: &Value) -> Result<Proposal, String> {
    if u.role == "viewer" { return Err("บัญชีผู้อ่านอย่างเดียวแก้ไขข้อมูลไม่ได้".into()); }
    let Some(chm) = ch.as_object() else { return Err("ต้องระบุ changes เป็น {ฟิลด์: ค่าใหม่}".into()) };
    let c = st.db.get().await.map_err(|_| "เชื่อมต่อฐานข้อมูลไม่ได้".to_string())?;
    match kind {
        "update" => {
            let (id, cur) = load(st, u, module, refno).await?;
            if !can(&cur, "edit") { return Err(format!("คุณไม่มีสิทธิ์แก้ไข {refno} (หรือรายการอยู่ในสถานะที่แก้ไม่ได้แล้ว)")); }
            let allowed = fields(module);
            let mut out_fields = serde_json::Map::new();
            let mut changes = vec![];
            for (k, v) in chm {
                let Some(&(f, label, t)) = allowed.iter().find(|x| x.0 == k) else {
                    return Err(format!("ฟิลด์ {k} แก้ผ่านผู้ช่วยไม่ได้ — ฟิลด์ที่แก้ได้: {}", allowed.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")));
                };
                let nv = coerce(t, label, v)?;
                let (old_show, new_show) = if t == 'e' {
                    let code = show(&nv);
                    let name = emp_name(&c, &code).await.ok_or_else(|| format!("ไม่พบพนักงานรหัส {code}"))?;
                    let old_code = s(&cur, f);
                    let old_name = cur[f.replace("Code", "Name").as_str()].as_str().or(cur["assignee"].as_str().filter(|_| f == "assigneeCode")).unwrap_or("").to_string();
                    if old_code == code { continue; }
                    (if old_code.is_empty() { "—".into() } else { format!("{old_name} ({old_code})") }, format!("{name} ({code})"))
                } else {
                    if same(&cur[f], &nv) { continue; }
                    (show(&cur[f]), show(&nv))
                };
                changes.push(json!({ "field": f, "label": label, "old": old_show, "new": new_show }));
                out_fields.insert(f.into(), nv);
            }
            if changes.is_empty() { return Err("ค่าที่สั่งเหมือนค่าปัจจุบันแล้ว ไม่มีอะไรต้องเปลี่ยน".into()); }
            let rf = if s(&cur, "refNo").is_empty() { s(&cur, "code") } else { s(&cur, "refNo") };
            let name = MODULES.iter().find(|m| m.0 == module).map(|m| m.1).unwrap_or("");
            Ok(Proposal { kind: kind.into(), module: module.into(), target_ref: rf.clone(), target_id: id,
                summary: format!("แก้ไข {name} {rf} {}", s(&cur, "title").chars().take(60).collect::<String>()).trim().to_string(),
                changes, version: cur["version"].as_i64().unwrap_or(0), payload: json!({ "fields": out_fields }) })
        }
        "kpi_result" => {
            let (id, cur) = load(st, u, "kpi", refno).await?;
            if !can(&cur, "record") { return Err(format!("คุณไม่มีสิทธิ์บันทึกผล {refno} (เฉพาะผู้รับผิดชอบ KPI หรือผู้อนุมัติ)")); }
            let period = show(&ch["period"]);
            if !(period.len() == 7 && chrono::NaiveDate::parse_from_str(&format!("{period}-01"), "%Y-%m-%d").is_ok()) { return Err("period ต้องเป็นเดือนรูปแบบ YYYY-MM".into()); }
            let actual = coerce('n', "ผลจริง", &ch["actual"])?;
            let note = show(&ch["note"]).replace('—', "");
            let old = cur["results"].as_array().and_then(|rs| rs.iter().find(|r| s(r, "period") == period)).map(|r| show(&r["actual"])).unwrap_or_else(|| "— (ยังไม่บันทึก)".into());
            let mut changes = vec![json!({ "field": "actual", "label": format!("ผลจริงเดือน {period} ({})", s(&cur, "unit")), "old": old, "new": show(&actual) })];
            if !note.is_empty() { changes.push(json!({ "field": "note", "label": "หมายเหตุ", "old": "—", "new": note })); }
            Ok(Proposal { kind: kind.into(), module: "kpi".into(), target_ref: s(&cur, "code"), target_id: id,
                summary: format!("บันทึกผล KPI {} {} เดือน {period}", s(&cur, "code"), s(&cur, "title")), changes, version: 0,
                payload: json!({ "period": period, "actual": actual, "note": note }) })
        }
        "risk_status" => {
            let (id, cur) = load(st, u, "risk", refno).await?;
            let action = show(&ch["action"]);
            if !["close", "reopen"].contains(&action.as_str()) { return Err("action ต้องเป็น close หรือ reopen".into()); }
            if !can(&cur, &action) { return Err(format!("คุณ{}ไม่ได้ ({})", if action == "close" { "ปิดรายการนี้" } else { "เปิดรายการนี้อีกครั้ง" }, "เฉพาะผู้อนุมัติขึ้นไป และสถานะต้องตรง")); }
            let reason = show(&ch["reason"]).replace('—', "");
            if action == "close" && reason.is_empty() { return Err("ต้องระบุเหตุผลการปิด".into()); }
            let mut changes = vec![json!({ "field": "status", "label": "สถานะ", "old": s(&cur, "status"), "new": if action == "close" { "closed" } else { "open" } })];
            if !reason.is_empty() { changes.push(json!({ "field": "reason", "label": "เหตุผล", "old": "—", "new": reason })); }
            Ok(Proposal { kind: kind.into(), module: "risk".into(), target_ref: s(&cur, "refNo"), target_id: id,
                summary: format!("{} {} {}", if action == "close" { "ปิดรายการความเสี่ยง" } else { "เปิดรายการความเสี่ยงอีกครั้ง" }, s(&cur, "refNo"), s(&cur, "title")),
                changes, version: cur["version"].as_i64().unwrap_or(0), payload: json!({ "action": action, "reason": reason }) })
        }
        "supplier_status" => {
            let (id, cur) = load(st, u, "supplier", refno).await?;
            if !can(&cur, "override") { return Err("เปลี่ยนสถานะผู้ขายได้เฉพาะผู้อนุมัติขึ้นไป".into()); }
            let status = show(&ch["status"]);
            if !["approved", "conditional", "blocked"].contains(&status.as_str()) { return Err("status ต้องเป็น approved, conditional หรือ blocked".into()); }
            let th = |x: &str| match x { "approved" => "อนุมัติ", "conditional" => "มีเงื่อนไข", "blocked" => "ระงับ", o => o }.to_string();
            if s(&cur, "status") == status { return Err(format!("ผู้ขายนี้มีสถานะ {} อยู่แล้ว", th(&status))); }
            let reason = show(&ch["reason"]).replace('—', "");
            if reason.is_empty() { return Err("ต้องระบุเหตุผลการเปลี่ยนสถานะ".into()); }
            Ok(Proposal { kind: kind.into(), module: "supplier".into(), target_ref: s(&cur, "code"), target_id: id,
                summary: format!("เปลี่ยนสถานะผู้ขาย {} {}", s(&cur, "code"), s(&cur, "name")),
                changes: vec![json!({ "field": "status", "label": "สถานะ", "old": th(&s(&cur, "status")), "new": th(&status) }), json!({ "field": "reason", "label": "เหตุผล", "old": "—", "new": reason })],
                version: cur["version"].as_i64().unwrap_or(0), payload: json!({ "status": status, "reason": reason }) })
        }
        "doc_share" => {
            let code = refno.trim().to_uppercase();
            if !st.by_code.contains_key(&code) { return Err(format!("ไม่พบเอกสารรหัส {code}")); }
            if !eform::can_approve(&u.role) && u.dept != "DCC" { return Err("ตั้งรายชื่อแจกจ่ายเอกสารได้เฉพาะผู้อนุมัติขึ้นไปหรือ DCC".into()); }
            let list = |k: &str| -> Vec<String> { ch[k].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_uppercase()).filter(|x| !x.is_empty()).collect() };
            let (add, remove) = (list("add"), list("remove"));
            if add.is_empty() && remove.is_empty() { return Err("ระบุแผนกที่จะเพิ่ม (add) หรือเอาออก (remove)".into()); }
            let custom = crate::acks::targets(&c, &code).await;
            let cur_t = if custom.is_empty() { crate::acks::default_targets(st, &code) } else { custom };
            let mut next = cur_t.clone();
            for d in &add { if !next.iter().any(|t| t.0 == "dept" && &t.1 == d) { next.push(("dept".into(), d.clone())); } }
            next.retain(|t| !(t.0 == "dept" && remove.contains(&t.1)));
            let fmt = |ts: &Vec<(String, String)>| if ts.is_empty() { "— (เห็นเฉพาะ DCC/ผู้ดูแลระบบ)".to_string() } else { ts.iter().map(|t| match t.0.as_str() { "all" => "ทุกคน".into(), "dept" => format!("แผนก {}", t.1), k => format!("{k} {}", t.1) }).collect::<Vec<_>>().join(", ") };
            if fmt(&next) == fmt(&cur_t) { return Err("รายชื่อแจกจ่ายเป็นแบบนี้อยู่แล้ว".into()); }
            let name = st.by_code.get(&code).and_then(|d| d["name"].as_str()).unwrap_or("").to_string();
            Ok(Proposal { kind: kind.into(), module: "document".into(), target_ref: code.clone(), target_id: 0,
                summary: format!("เปลี่ยนผู้เห็นเอกสาร {code} {name}"),
                changes: vec![json!({ "field": "distribution", "label": "รายชื่อแจกจ่าย/ผู้เห็นเอกสาร", "old": fmt(&cur_t), "new": fmt(&next) })], version: 0,
                payload: json!({ "targets": next.iter().map(|t| json!({ "type": t.0, "value": t.1 })).collect::<Vec<_>>() }) })
        }
        k => Err(format!("ไม่รู้จักชนิดคำสั่ง {k}")),
    }
}

/// เครื่องมือแชท: สร้างรายการรอยืนยัน → คืนข้อความให้ AI และข้อมูลการ์ด
pub async fn propose(st: &S, u: &AuthUser, request: &str, channel: &str, args: &Value) -> (String, Option<Value>) {
    let kind = s(args, "kind");
    let module = if kind == "update" { s(args, "module") } else { String::new() };
    let p = match build(st, u, &kind, &module, &s(args, "ref"), &args["changes"]).await {
        Ok(p) => p,
        Err(e) => return (format!("สร้างรายการไม่ได้: {e}"), None),
    };
    let Ok(c) = st.db.get().await else { return ("เชื่อมต่อฐานข้อมูลไม่ได้".into(), None) };
    let changes = Value::Array(p.changes.clone());
    let row = c.query_one("INSERT INTO ai_actions(emp_code,emp_name,request,kind,module,target_ref,target_id,summary,changes,payload,base_version,created_at,channel)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13) RETURNING id",
        &[&u.emp_code, &u.name, &request.chars().take(2000).collect::<String>(), &p.kind, &p.module, &p.target_ref, &p.target_id, &p.summary,
          &changes.to_string(), &p.payload.to_string(), &p.version, &now_iso(), &channel.chars().take(80).collect::<String>()]).await;
    let Ok(row) = row else { return ("บันทึกรายการรอยืนยันไม่สำเร็จ".into(), None) };
    let id: i64 = row.get(0);
    let lines: Vec<String> = p.changes.iter().map(|x| format!("- {}: {} → {}", s(x, "label"), s(x, "old"), s(x, "new"))).collect();
    (format!("สร้างรายการรอยืนยัน #{id} แล้ว (ยังไม่บันทึก): {}\n{}\nบอกผู้ใช้ให้ตรวจการ์ดใต้คำตอบแล้วกด \"ยืนยันบันทึก\" เอง — ห้ามบอกว่าแก้ไขเสร็จแล้ว", p.summary, lines.join("\n")),
     Some(json!({ "source": "action", "ref": id.to_string(), "title": p.summary })))
}

fn row_json(r: &tokio_postgres::Row) -> Value {
    let g = |i: usize| r.get::<_, String>(i);
    let status = g(4);
    let expired = status == "proposed" && chrono::DateTime::parse_from_rfc3339(&g(8)).map(|t| chrono::Utc::now().signed_duration_since(t).num_minutes() >= EXPIRE_MIN).unwrap_or(false);
    json!({
        "id": r.get::<_, i64>(0), "kind": g(1), "module": g(2), "ref": g(3), "status": if expired { "expired".to_string() } else { status },
        "summary": g(5), "changes": serde_json::from_str::<Value>(&g(6)).unwrap_or(json!([])), "result": g(7), "createdAt": g(8), "decidedAt": g(9),
        "empCode": g(10), "empName": g(11), "request": g(12), "channel": g(13),
    })
}
const COLS: &str = "id,kind,module,target_ref,status,summary,changes,result,created_at,decided_at,emp_code,emp_name,request,channel";

/// GET /api/ai/actions/:id — สถานะรายการ (เจ้าของหรือผู้ดูแลระบบ)
pub async fn get(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    match c.query_opt(&format!("SELECT {COLS} FROM ai_actions WHERE id=$1"), &[&id]).await {
        Ok(Some(r)) if r.get::<_, String>(10) == u.emp_code || eform::is_admin(&u.role) => Json(row_json(&r)).into_response(),
        _ => err(StatusCode::NOT_FOUND, "ไม่พบรายการ"),
    }
}

/// GET /api/ai/actions — ประวัติคำสั่งผ่านผู้ช่วย (ของตนเอง · ผู้อนุมัติขึ้นไปเห็นทั้งหมด)
pub async fn list(State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let all = eform::can_approve(&u.role);
    let rows = c.query(&format!("SELECT {COLS} FROM ai_actions WHERE $1 OR emp_code=$2 ORDER BY id DESC LIMIT 200"), &[&all, &u.emp_code]).await.unwrap_or_default();
    Json(json!({ "items": rows.iter().map(row_json).collect::<Vec<_>>() })).into_response()
}

/// POST /api/ai/actions/:id/cancel — ผู้ใช้ไม่ยืนยัน
pub async fn cancel(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let n = c.execute("UPDATE ai_actions SET status='cancelled',decided_at=$3 WHERE id=$1 AND emp_code=$2 AND status='proposed'", &[&id, &u.emp_code, &now_iso()]).await.unwrap_or(0);
    if n == 0 { return bad("รายการนี้ยืนยันหรือยกเลิกไปแล้ว"); }
    get(Path(id), State(st), Extension(u)).await
}

/// POST /api/ai/actions/:id/confirm — ผู้ใช้ยืนยัน → บันทึกจริงผ่าน API เดิมของโมดูล
pub async fn confirm(Path(id): Path<i64>, State(st): State<S>, Extension(u): Extension<AuthUser>) -> Response {
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let Ok(Some(r)) = c.query_opt("SELECT kind,module,target_ref,target_id,payload,base_version,created_at,summary,changes,channel FROM ai_actions WHERE id=$1 AND emp_code=$2", &[&id, &u.emp_code]).await
        else { return err(StatusCode::NOT_FOUND, "ไม่พบรายการ — ยืนยันได้เฉพาะรายการที่ตนสั่ง") };
    let created: String = r.get(6);
    if chrono::DateTime::parse_from_rfc3339(&created).map(|t| chrono::Utc::now().signed_duration_since(t).num_minutes() >= EXPIRE_MIN).unwrap_or(true) {
        let _ = c.execute("UPDATE ai_actions SET status='expired',decided_at=$2 WHERE id=$1 AND status='proposed'", &[&id, &now_iso()]).await;
        return bad(&format!("รายการหมดอายุ (เกิน {EXPIRE_MIN} นาที) — สั่งผู้ช่วยใหม่เพื่อดูค่าล่าสุด"));
    }
    // จองรายการ (กันกดยืนยันซ้ำ)
    let n = c.execute("UPDATE ai_actions SET status='running' WHERE id=$1 AND status='proposed'", &[&id]).await.unwrap_or(0);
    if n == 0 { return bad("รายการนี้ยืนยันหรือยกเลิกไปแล้ว"); }
    let (kind, module, target, tid, payload, ver): (String, String, String, i64, String, i64) = (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5));
    let (summary, changes, channel): (String, String, String) = (r.get(7), r.get(8), r.get(9));
    let mut p: Value = serde_json::from_str(&payload).unwrap_or(json!({}));
    drop(c);
    let (ust, ue) = (State(st.clone()), Extension(u.clone()));
    macro_rules! call { ($f:path, $body:expr) => { match serde_json::from_value($body) { Ok(b) => $f(Path(tid), ust, ue, Json(b)).await, Err(e) => bad(&format!("ข้อมูลไม่ถูกต้อง: {e}")) } } }
    let resp = match (kind.as_str(), module.as_str()) {
        ("update", m) => {
            p["version"] = json!(ver);
            match m {
                "capa" => call!(crate::capa::update, p),
                "kpi" => call!(crate::kpi::update, p),
                "risk" => call!(crate::risks::update, p),
                "supplier" => call!(crate::suppliers::update, p),
                _ => call!(crate::calibration::update, p),
            }
        }
        ("kpi_result", _) => call!(crate::kpi::record, p),
        ("risk_status", _) => { p["version"] = json!(ver); call!(crate::risks::act, p) }
        ("supplier_status", _) => { p["version"] = json!(ver); call!(crate::suppliers::set_status, p) }
        ("doc_share", _) => match serde_json::from_value(p) {
            Ok(b) => crate::acks::set_distribution(Path(target.clone()), ust, ue, Json(b)).await,
            Err(e) => bad(&format!("ข้อมูลไม่ถูกต้อง: {e}")),
        },
        _ => bad("ไม่รู้จักชนิดคำสั่ง"),
    };
    let (code, body) = resp_json(resp).await;
    let ok = code.is_success() && body["error"].is_null();
    let result = if ok { "บันทึกแล้ว".to_string() } else {
        let e = body["error"].as_str().unwrap_or("บันทึกไม่สำเร็จ").to_string();
        if code == StatusCode::CONFLICT || e.contains("แก้ไขไปแล้ว") || e.contains("version") { format!("{e} — มีคนแก้รายการนี้หลังผู้ช่วยเสนอ สั่งใหม่เพื่อดูค่าล่าสุด") } else { e }
    };
    let Ok(c) = st.db.get().await else { return err(StatusCode::INTERNAL_SERVER_ERROR, "เชื่อมต่อฐานข้อมูลไม่ได้") };
    let _ = c.execute("UPDATE ai_actions SET status=$2,result=$3,decided_at=$4 WHERE id=$1", &[&id, &if ok { "done" } else { "failed" }, &result, &now_iso()]).await;
    // บันทึกการใช้งาน: ใครสั่ง แก้อะไร ค่าเดิม → ค่าใหม่ (ฝั่งโมดูลเองก็บันทึกการแก้ไขตามปกติด้วย)
    let diff: Vec<String> = serde_json::from_str::<Value>(&changes).unwrap_or(json!([])).as_array().cloned().unwrap_or_default().iter()
        .map(|x| format!("{}: {} → {}", s(x, "label"), s(x, "old"), s(x, "new"))).collect();
    let _ = eform::audit(&c, &u, if ok { "ai_change" } else { "ai_change_failed" }, &module, &target,
        &format!("สั่งผ่านผู้ช่วย AI #{id}{} · {summary} · {}{}", if channel.starts_with("mcp") { " (ChatGPT/Dots)" } else { "" }, diff.join(" · "), if ok { String::new() } else { format!(" · ไม่สำเร็จ: {result}") })).await;
    drop(c);
    if !ok { return err(if code.is_success() { StatusCode::BAD_REQUEST } else { code }, &result); }
    get(Path(id), State(st), Extension(u)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coerce_checks_types() {
        assert_eq!(coerce('n', "x", &json!("80%")).unwrap(), json!(80));
        assert!(coerce('n', "x", &json!("abc")).is_err());
        assert_eq!(coerce('d', "x", &json!("2026-12-31")).unwrap(), json!("2026-12-31"));
        assert!(coerce('d', "x", &json!("31/12/2026")).is_err());
        assert!(same(&json!(80), &json!(80.0)) && !same(&json!(""), &json!("a")));
    }
    #[test]
    fn every_module_has_fields_and_help_lists_them() {
        let h = tool_help();
        for m in MODULES { assert!(!fields(m.0).is_empty()); assert!(h.contains(m.0)); }
    }
}
