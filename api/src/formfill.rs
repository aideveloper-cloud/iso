// เติมค่าลงไฟล์แบบฟอร์มต้นฉบับ (xlsx / docx) — แก้ XML ของเซลล์/ย่อหน้าโดยตรง ไม่สร้างไฟล์ใหม่
//   รูปแบบ ฟอนต์ เส้นตาราง โลโก้ ขนาดกระดาษ และพื้นที่พิมพ์ของต้นฉบับจึงคงเดิมทุกอย่าง แล้วส่งไปแปลงเป็น PDF (pdfview)
//   xlsx: เขียนข้อความลงเซลล์ตามตำแหน่ง (A1) ในชีตที่ระบุ — เซลล์ที่ไม่มีจะถูกสร้างในตำแหน่งที่ถูกต้องของแถว
//   docx: เขียนข้อความลงเซลล์ตาราง (ลำดับตาราง/แถว/คอลัมน์) หรือแทนข้อความ (เช่น ☐ หน้าตัวเลือก → ☑)
use std::io::{Cursor, Read, Write};

/// ตำแหน่ง A1 → (คอลัมน์เริ่ม 1, แถวเริ่ม 1)
pub fn parse_a1(a1: &str) -> Option<(u32, u32)> {
    let a1 = a1.trim().replace('$', "");
    let split = a1.find(|c: char| c.is_ascii_digit())?;
    let (col, row) = a1.split_at(split);
    if col.is_empty() || !col.chars().all(|c| c.is_ascii_alphabetic()) { return None; }
    let c = col.to_ascii_uppercase().chars().fold(0u32, |n, ch| n * 26 + (ch as u32 - 'A' as u32 + 1));
    let r: u32 = row.parse().ok()?;
    (c > 0 && r > 0).then_some((c, r))
}
pub fn col_name(mut c: u32) -> String {
    let mut s = Vec::new();
    while c > 0 { let m = (c - 1) % 26; s.push((b'A' + m as u8) as char); c = (c - 1) / 26; }
    s.iter().rev().collect()
}

pub fn xml_esc(t: &str) -> String {
    t.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn xml_unesc(t: &str) -> String {
    t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// ค่าแอตทริบิวต์ในแท็กเปิด เช่น attr(`<c r="B2" s="3">`, "r") = "B2"
fn attr(tag: &str, name: &str) -> Option<String> {
    let pat = format!(" {name}=\"");
    let i = tag.find(&pat)? + pat.len();
    let j = tag[i..].find('"')? + i;
    Some(tag[i..j].to_string())
}
/// ลบแอตทริบิวต์ออกจากแท็กเปิด
fn drop_attr(tag: &str, name: &str) -> String {
    let pat = format!(" {name}=\"");
    let Some(i) = tag.find(&pat) else { return tag.to_string() };
    let Some(j) = tag[i + pat.len()..].find('"') else { return tag.to_string() };
    format!("{}{}", &tag[..i], &tag[i + pat.len() + j + 1..])
}

/// หาองค์ประกอบ <name ...>...</name> หรือ <name .../> ถัดจากตำแหน่ง from — คืน (เริ่ม, จบ, ปลายแท็กเปิด)
fn next_elem(x: &str, name: &str, from: usize) -> Option<(usize, usize, usize)> {
    let open = format!("<{name}");
    let mut p = from;
    loop {
        let s = x[p..].find(&open)? + p;
        let after = x.as_bytes().get(s + open.len()).copied()?;
        if after != b' ' && after != b'>' && after != b'/' { p = s + open.len(); continue; }
        let gt = x[s..].find('>')? + s;
        if x.as_bytes()[gt - 1] == b'/' { return Some((s, gt + 1, gt + 1)); }
        let close = format!("</{name}>");
        // องค์ประกอบชื่อเดียวกันไม่ซ้อนกันใน sheetData (row/c) — หา close แรกพอ
        let e = x[gt..].find(&close)? + gt + close.len();
        return Some((s, e, gt + 1));
    }
}

fn cell_xml(open_tag: &str, r: &str, text: &str) -> String {
    // คงสไตล์เดิม (s=) ทิ้งชนิดเดิม (t=) และสูตร — เขียนเป็นข้อความ inline
    let mut tag = if open_tag.is_empty() { format!("<c r=\"{r}\"") } else { open_tag.trim_end_matches("/>").trim_end_matches('>').to_string() };
    tag = drop_attr(&tag, "t");
    if text.is_empty() { return format!("{tag}/>"); }
    format!("{tag} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", xml_esc(text))
}

/// เขียนข้อความลงเซลล์ใน XML ของชีต (sheetN.xml)
pub fn patch_sheet(xml: &str, writes: &[(String, String)]) -> Result<String, String> {
    let mut x = xml.to_string();
    for (a1, text) in writes {
        let (col, row) = parse_a1(a1).ok_or_else(|| format!("ตำแหน่งเซลล์ไม่ถูกต้อง: {a1}"))?;
        let r = format!("{}{}", col_name(col), row);
        let sd = x.find("<sheetData").ok_or("ไม่พบ sheetData")?;
        // sheetData ว่าง <sheetData/>
        if let Some(e) = x[sd..].find('>').map(|g| g + sd) {
            if x.as_bytes()[e - 1] == b'/' {
                x.replace_range(sd..=e, &format!("<sheetData><row r=\"{row}\">{}</row></sheetData>", cell_xml("", &r, text)));
                continue;
            }
        }
        let sd_end = x.find("</sheetData>").ok_or("ไม่พบ sheetData")?;
        // หาแถว
        let mut p = sd;
        let mut insert_row_at = sd_end;
        let mut found: Option<(usize, usize, usize)> = None;
        while let Some((s, e, og)) = next_elem(&x, "row", p) {
            if s >= sd_end { break; }
            let rn: u32 = attr(&x[s..og], "r").and_then(|v| v.parse().ok()).unwrap_or(0);
            if rn == row { found = Some((s, e, og)); break; }
            if rn > row { insert_row_at = s; break; }
            p = e;
        }
        let Some((rs, re, rog)) = found else {
            x.insert_str(insert_row_at, &format!("<row r=\"{row}\">{}</row>", cell_xml("", &r, text)));
            continue;
        };
        // แถวแบบปิดตัวเอง <row r="5" .../>
        if x.as_bytes()[rog - 2] == b'/' {
            let open = x[rs..rog - 2].to_string();
            x.replace_range(rs..re, &format!("{open}>{}</row>", cell_xml("", &r, text)));
            continue;
        }
        let row_end = re - "</row>".len();
        let mut q = rog;
        let mut insert_cell_at = row_end;
        let mut done = false;
        while let Some((s, e, og)) = next_elem(&x, "c", q) {
            if s >= row_end { break; }
            let cr = attr(&x[s..og], "r").unwrap_or_default();
            let cc = parse_a1(&cr).map(|(c, _)| c).unwrap_or(0);
            if cc == col {
                let open = x[s..og].to_string();
                x.replace_range(s..e, &cell_xml(&open, &r, text));
                done = true;
                break;
            }
            if cc > col { insert_cell_at = s; break; }
            q = e;
        }
        if !done { x.insert_str(insert_cell_at, &cell_xml("", &r, text)); }
    }
    Ok(x)
}

fn read_zip(src: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(src)).map_err(|e| format!("เปิดไฟล์ต้นฉบับไม่ได้: {e}"))?;
    let mut out = vec![];
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let mut b = vec![];
        f.read_to_end(&mut b).map_err(|e| e.to_string())?;
        out.push((f.name().to_string(), b));
    }
    Ok(out)
}
fn write_zip(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (n, b) in entries {
        w.start_file(n.as_str(), opt).map_err(|e| e.to_string())?;
        w.write_all(b).map_err(|e| e.to_string())?;
    }
    Ok(w.finish().map_err(|e| e.to_string())?.into_inner())
}

/// path ของไฟล์ชีตตามชื่อชีต (ว่าง = ชีตแรก)
fn sheet_path(entries: &[(String, Vec<u8>)], sheet: &str) -> Result<String, String> {
    let get = |n: &str| entries.iter().find(|(k, _)| k == n).map(|(_, b)| String::from_utf8_lossy(b).to_string());
    let wb = get("xl/workbook.xml").ok_or("ไม่ใช่ไฟล์ Excel (xlsx)")?;
    let rels = get("xl/_rels/workbook.xml.rels").ok_or("ไฟล์ Excel ไม่สมบูรณ์")?;
    let mut p = 0;
    let mut rid = None;
    while let Some((s, _, og)) = next_elem(&wb, "sheet", p) {
        let tag = &wb[s..og];
        let name = attr(tag, "name").map(|n| xml_unesc(&n)).unwrap_or_default();
        if sheet.is_empty() || name == sheet { rid = attr(tag, "r:id"); break; }
        p = og;
    }
    let rid = rid.ok_or_else(|| format!("ไม่พบชีต {sheet}"))?;
    let mut p = 0;
    while let Some((s, _, og)) = next_elem(&rels, "Relationship", p) {
        let tag = &rels[s..og];
        if attr(tag, "Id").as_deref() == Some(rid.as_str()) {
            let t = attr(tag, "Target").unwrap_or_default();
            return Ok(if let Some(abs) = t.strip_prefix('/') { abs.to_string() } else { format!("xl/{t}") });
        }
        p = og;
    }
    Err("ไม่พบไฟล์ชีต".into())
}

/// ล้างค่าเดิมของเซลล์ที่มีอยู่ในช่วง (คงสไตล์/เส้นตาราง) — ต้นฉบับบางฉบับเป็นใบที่เคยกรอกแล้ว ต้องล้างก่อนเติม
pub fn clear_sheet(xml: &str, ranges: &[String]) -> Result<String, String> {
    let mut rs = vec![];
    for r in ranges {
        let (a, b) = r.split_once(':').unwrap_or((r.as_str(), r.as_str()));
        let (c1, r1) = parse_a1(a).ok_or_else(|| format!("ช่วงไม่ถูกต้อง: {r}"))?;
        let (c2, r2) = parse_a1(b).ok_or_else(|| format!("ช่วงไม่ถูกต้อง: {r}"))?;
        rs.push((c1.min(c2), r1.min(r2), c1.max(c2), r1.max(r2)));
    }
    let mut out = String::with_capacity(xml.len());
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(xml, "c", p) {
        out.push_str(&xml[p..s]);
        let tag = &xml[s..og];
        let hit = attr(tag, "r").and_then(|r| parse_a1(&r)).map(|(c, r)| rs.iter().any(|(c1, r1, c2, r2)| c >= *c1 && c <= *c2 && r >= *r1 && r <= *r2)).unwrap_or(false);
        if hit && og < e {
            let open = drop_attr(tag.trim_end_matches('>'), "t");
            out.push_str(&format!("{open}/>"));
        } else { out.push_str(&xml[s..e]); }
        p = e;
    }
    out.push_str(&xml[p..]);
    Ok(out)
}

/// เติมค่าลง xlsx: writes = [(ชื่อชีต ว่าง=ชีตแรก, A1, ข้อความ)]
pub fn fill_xlsx(src: &[u8], writes: &[(String, String, String)]) -> Result<Vec<u8>, String> { fill_xlsx_clear(src, &[], writes) }

/// ซ่อนชีตที่ไม่ได้อยู่ใน keep (ชีตของใบเดิม/แผนกอื่น) — PDF พิมพ์เฉพาะชีตที่เป็นแบบฟอร์ม
pub fn keep_sheets(wb: &str, keep: &[String]) -> String {
    let mut out = String::new();
    let mut p = 0;
    let mut first_kept: Option<usize> = None;
    let mut idx = 0usize;
    while let Some((s, e, og)) = next_elem(wb, "sheet", p) {
        out.push_str(&wb[p..s]);
        let tag = &wb[s..og];
        let name = attr(tag, "name").map(|n| xml_unesc(&n)).unwrap_or_default();
        let open = drop_attr(tag.trim_end_matches("/>").trim_end_matches('>'), "state");
        let selfc = tag.ends_with("/>");
        if keep.iter().any(|k| k == &name) {
            if first_kept.is_none() { first_kept = Some(idx); }
            out.push_str(&format!("{open}{}", if selfc { "/>" } else { ">" }));
        } else {
            out.push_str(&format!("{open} state=\"hidden\"{}", if selfc { "/>" } else { ">" }));
        }
        out.push_str(&wb[og..e]);
        p = e;
        idx += 1;
    }
    out.push_str(&wb[p..]);
    // ชีตที่เปิดอยู่ต้องเป็นชีตที่แสดง
    if let Some(i) = first_kept {
        if let Some(a) = out.find("activeTab=\"") {
            let b = out[a + 11..].find('"').map(|x| a + 11 + x).unwrap_or(a + 11);
            out.replace_range(a..=b, &format!("activeTab=\"{i}\""));
        }
        out = out.replace(" firstSheet=\"", " data-x=\"").replace(" data-x=\"", " firstSheet=\"");
    }
    out
}

/// ลบชีตที่ไม่อยู่ใน keep ออกจากไฟล์ (ตัวแปลง PDF พิมพ์ชีตที่ซ่อนด้วย จึงต้องลบจริง) — ปรับ definedName/localSheetId, rels, content types, calcChain
pub fn remove_sheets(mut entries: Vec<(String, Vec<u8>)>, keep: &[String]) -> Result<Vec<u8>, String> {
    let get = |es: &Vec<(String, Vec<u8>)>, n: &str| es.iter().find(|(k, _)| k == n).map(|(_, b)| String::from_utf8_lossy(b).to_string());
    let wb = get(&entries, "xl/workbook.xml").ok_or("ไม่ใช่ไฟล์ Excel (xlsx)")?;
    let rels = get(&entries, "xl/_rels/workbook.xml.rels").ok_or("ไฟล์ Excel ไม่สมบูรณ์")?;
    // รายชื่อชีตตามลำดับ
    let mut sheets: Vec<(usize, usize, String, String)> = vec![]; // (start,end,name,rid)
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(&wb, "sheet", p) {
        let tag = &wb[s..og];
        sheets.push((s, e, attr(tag, "name").map(|n| xml_unesc(&n)).unwrap_or_default(), attr(tag, "r:id").unwrap_or_default()));
        p = e;
    }
    for k in keep { if !sheets.iter().any(|x| &x.2 == k) { return Err(format!("ไม่พบชีต \"{k}\" (มี: {})", sheets.iter().map(|x| x.2.clone()).collect::<Vec<_>>().join(", "))); } }
    let removed: Vec<usize> = sheets.iter().enumerate().filter(|(_, x)| !keep.contains(&x.2)).map(|(i, _)| i).collect();
    if removed.is_empty() { return write_zip(&entries); }
    let new_index = |old: usize| -> Option<usize> { if removed.contains(&old) { None } else { Some(old - removed.iter().filter(|r| **r < old).count()) } };
    // workbook.xml: ลบ <sheet> (ทำจากท้ายไปหน้า)
    let mut w = wb.clone();
    for &i in removed.iter().rev() { let (s, e, _, _) = &sheets[i]; w.replace_range(*s..*e, ""); }
    // definedNames
    let mut out = String::new();
    let mut p = 0;
    let removed_names: Vec<String> = removed.iter().map(|i| sheets[*i].2.clone()).collect();
    while let Some((s, e, og)) = next_elem(&w, "definedName", p) {
        out.push_str(&w[p..s]);
        let tag = &w[s..og];
        let body = &w[og..e];
        let local = attr(tag, "localSheetId").and_then(|v| v.parse::<usize>().ok());
        let refs_removed = removed_names.iter().any(|n| body.contains(&format!("{}!", xml_esc(n))) || body.contains(&format!("'{}'!", xml_esc(n).replace('\'', "''"))));
        match local {
            Some(l) => match new_index(l) {
                Some(n) if !refs_removed => out.push_str(&format!("{}{}", w[s..og].replace(&format!("localSheetId=\"{l}\""), &format!("localSheetId=\"{n}\"")), &w[og..e])),
                _ => {}
            },
            None => if !refs_removed { out.push_str(&w[s..e]); },
        }
        p = e;
    }
    out.push_str(&w[p..]);
    let mut w = out.replace("<definedNames></definedNames>", "");
    for a in ["activeTab", "firstSheet"] {
        if let Some(i) = w.find(&format!("{a}=\"")) {
            let st = i + a.len() + 2;
            if let Some(j) = w[st..].find('"') { w.replace_range(st..st + j, "0"); }
        }
    }
    // rels: ลบ relationship ของชีตที่ลบ (และ calcChain)
    let mut targets: Vec<String> = vec![];
    let mut rout = String::new();
    let mut p = 0;
    let rids: Vec<String> = removed.iter().map(|i| sheets[*i].3.clone()).collect();
    while let Some((s, e, og)) = next_elem(&rels, "Relationship", p) {
        rout.push_str(&rels[p..s]);
        let tag = &rels[s..og];
        let id = attr(tag, "Id").unwrap_or_default();
        let ty = attr(tag, "Type").unwrap_or_default();
        if rids.contains(&id) || ty.ends_with("/calcChain") {
            let t = attr(tag, "Target").unwrap_or_default();
            targets.push(if let Some(a) = t.strip_prefix('/') { a.to_string() } else { format!("xl/{t}") });
        } else { rout.push_str(&rels[s..e]); }
        p = e;
    }
    rout.push_str(&rels[p..]);
    // content types
    let ct = get(&entries, "[Content_Types].xml").unwrap_or_default();
    let mut cout = String::new();
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(&ct, "Override", p) {
        cout.push_str(&ct[p..s]);
        let part = attr(&ct[s..og], "PartName").unwrap_or_default();
        if !targets.iter().any(|t| part.trim_start_matches('/') == t) { cout.push_str(&ct[s..e]); }
        p = e;
    }
    cout.push_str(&ct[p..]);
    for (k, v) in entries.iter_mut() {
        if k == "xl/workbook.xml" { *v = w.clone().into_bytes(); }
        else if k == "xl/_rels/workbook.xml.rels" { *v = rout.clone().into_bytes(); }
        else if k == "[Content_Types].xml" { *v = cout.clone().into_bytes(); }
    }
    entries.retain(|(k, _)| !targets.iter().any(|t| {
        let (d, f) = t.rsplit_once('/').unwrap_or(("", t));
        k == t || *k == format!("{d}/_rels/{f}.rels")
    }));
    write_zip(&entries)
}

/// ลบกล่องข้อความ (shape ที่มีข้อความ) ออกจาก drawing — รูป/โลโก้คงอยู่ · ranges ว่าง = ทุกกล่อง, มีค่า = เฉพาะที่มุมบนซ้ายอยู่ในช่วง
pub fn drop_textboxes(xml: &str, ranges: &[(u32, u32, u32, u32)]) -> String {
    let mut out = String::new();
    let mut p = 0;
    loop {
        let next = ["xdr:twoCellAnchor", "xdr:oneCellAnchor", "xdr:absoluteAnchor"].iter()
            .filter_map(|n| next_elem(xml, n, p).map(|x| (x, *n))).min_by_key(|(x, _)| x.0);
        let Some(((s, e, _), _)) = next else { break };
        out.push_str(&xml[p..s]);
        let anchor = &xml[s..e];
        let is_text = anchor.contains("<xdr:sp") && anchor.contains("<xdr:txBody") && !anchor.contains("<xdr:pic");
        let in_range = ranges.is_empty() || {
            let num = |tag: &str| -> Option<u32> { let i = anchor.find(&format!("<xdr:{tag}>"))? + tag.len() + 6; anchor[i..].split('<').next()?.parse().ok() };
            match (num("col"), num("row")) {
                (Some(c), Some(r)) => ranges.iter().any(|(c1, r1, c2, r2)| c + 1 >= *c1 && c + 1 <= *c2 && r + 1 >= *r1 && r + 1 <= *r2),
                _ => false,
            }
        };
        if !(is_text && in_range) { out.push_str(anchor); }
        p = e;
    }
    out.push_str(&xml[p..]);
    out
}

fn sheet_drawings(entries: &[(String, Vec<u8>)], sheet_path: &str) -> Vec<String> {
    let (dir, file) = sheet_path.rsplit_once('/').unwrap_or(("", sheet_path));
    let rels = format!("{dir}/_rels/{file}.rels");
    let Some((_, b)) = entries.iter().find(|(k, _)| *k == rels) else { return vec![] };
    let x = String::from_utf8_lossy(b).to_string();
    let mut out = vec![];
    let mut p = 0;
    while let Some((s, _, og)) = next_elem(&x, "Relationship", p) {
        let tag = &x[s..og];
        if attr(tag, "Type").map(|t| t.ends_with("/drawing")).unwrap_or(false) {
            if let Some(t) = attr(tag, "Target") {
                let full = if let Some(a) = t.strip_prefix('/') { a.to_string() } else {
                    let mut parts: Vec<&str> = dir.split('/').collect();
                    for seg in t.split('/') { if seg == ".." { parts.pop(); } else { parts.push(seg); } }
                    parts.join("/")
                };
                out.push(full);
            }
        }
        p = og;
    }
    out
}

/// ตัวเลือกเพิ่มของ xlsx: ชีตที่พิมพ์ · ลบกล่องข้อความเดิม [(ชีต, ช่วง หรือ "" = ทั้งชีต)]
#[derive(Default)]
pub struct XlsxOpts { pub keep: Vec<String>, pub textboxes: Vec<(String, String)> }

pub fn apply_xlsx_opts(src: &[u8], o: &XlsxOpts) -> Result<Vec<u8>, String> {
    if o.keep.is_empty() && o.textboxes.is_empty() { return Ok(src.to_vec()); }
    let mut entries = read_zip(src)?;
    for (sh, range) in &o.textboxes {
        let path = sheet_path(&entries, sh)?;
        let rs: Vec<(u32, u32, u32, u32)> = if range.is_empty() { vec![] } else {
            let (a, b) = range.split_once(':').unwrap_or((range.as_str(), range.as_str()));
            let (c1, r1) = parse_a1(a).ok_or_else(|| format!("ช่วงไม่ถูกต้อง: {range}"))?;
            let (c2, r2) = parse_a1(b).ok_or_else(|| format!("ช่วงไม่ถูกต้อง: {range}"))?;
            vec![(c1.min(c2), r1.min(r2), c1.max(c2), r1.max(r2))]
        };
        for d in sheet_drawings(&entries, &path) {
            if let Some(e) = entries.iter_mut().find(|(k, _)| *k == d) {
                let x = String::from_utf8_lossy(&e.1).to_string();
                e.1 = drop_textboxes(&x, &rs).into_bytes();
            }
        }
    }
    if !o.keep.is_empty() {
        return remove_sheets(entries, &o.keep);
    }
    #[allow(unreachable_code)]
    if !o.keep.is_empty() {
        let names: Vec<String> = { let wb = entries.iter().find(|(k, _)| k == "xl/workbook.xml").map(|(_, b)| String::from_utf8_lossy(b).to_string()).unwrap_or_default();
            let mut v = vec![]; let mut p = 0; while let Some((s, _, og)) = next_elem(&wb, "sheet", p) { if let Some(n) = attr(&wb[s..og], "name") { v.push(xml_unesc(&n)); } p = og; } v };
        for k in &o.keep { if !names.contains(k) { return Err(format!("ไม่พบชีต \"{k}\" (มี: {})", names.join(", "))); } }
        if let Some(e) = entries.iter_mut().find(|(k, _)| k == "xl/workbook.xml") {
            let x = String::from_utf8_lossy(&e.1).to_string();
            e.1 = keep_sheets(&x, &o.keep).into_bytes();
        }
    }
    write_zip(&entries)
}

/// clears = [(ชื่อชีต, ช่วง "A10:H30")] ล้างก่อน แล้วจึงเขียน
pub fn fill_xlsx_clear(src: &[u8], clears: &[(String, String)], writes: &[(String, String, String)]) -> Result<Vec<u8>, String> {
    let mut entries = read_zip(src)?;
    for (sh, range) in clears {
        let path = sheet_path(&entries, sh)?;
        let e = entries.iter_mut().find(|(k, _)| *k == path).ok_or("ไม่พบไฟล์ชีต")?;
        let xml = String::from_utf8(e.1.clone()).map_err(|_| "ชีตไม่ใช่ UTF-8")?;
        e.1 = clear_sheet(&xml, &[range.clone()])?.into_bytes();
    }
    let mut by_sheet: Vec<(String, Vec<(String, String)>)> = vec![];
    for (sh, a1, t) in writes {
        let path = sheet_path(&entries, sh)?;
        match by_sheet.iter_mut().find(|(p, _)| *p == path) {
            Some((_, v)) => v.push((a1.clone(), t.clone())),
            None => by_sheet.push((path, vec![(a1.clone(), t.clone())])),
        }
    }
    for (path, ws) in by_sheet {
        let e = entries.iter_mut().find(|(k, _)| *k == path).ok_or("ไม่พบไฟล์ชีต")?;
        let xml = String::from_utf8(e.1.clone()).map_err(|_| "ชีตไม่ใช่ UTF-8")?;
        e.1 = patch_sheet(&xml, &ws)?.into_bytes();
    }
    // ให้โปรแกรมคำนวณสูตรใหม่ตอนเปิด/แปลง (ค่ารวมที่อ้างเซลล์ที่เติม)
    if let Some(e) = entries.iter_mut().find(|(k, _)| k == "xl/workbook.xml") {
        let wb = String::from_utf8_lossy(&e.1).to_string();
        if !wb.contains("fullCalcOnLoad") {
            let wb = if let Some(i) = wb.find("<calcPr") { format!("{}<calcPr fullCalcOnLoad=\"1\"{}", &wb[..i], &wb[i + "<calcPr".len()..]) }
                     else if let Some(i) = wb.find("</workbook>") { format!("{}<calcPr fullCalcOnLoad=\"1\"/>{}", &wb[..i], &wb[i..]) } else { wb };
            e.1 = wb.into_bytes();
        }
    }
    write_zip(&entries)
}

// ---------- docx ----------

#[derive(Clone, Debug)]
pub enum DocOp {
    /// เขียนข้อความลงเซลล์ตาราง (ลำดับเริ่ม 0, นับเฉพาะตารางระดับบนสุดของเนื้อหา) — ต่อท้ายข้อความเดิมในเซลล์
    Cell { table: usize, row: usize, col: usize, text: String, replace: bool },
    /// ติ๊กช่อง: แทน find (เช่น ☐) ตัวที่อยู่ก่อนคำว่า anchor ในย่อหน้าที่ nth (เริ่ม 0) ที่มี anchor → with (☑)
    Replace { anchor: String, find: String, with: String, nth: usize },
    /// ล้างข้อความในเซลล์ตาราง แถว from..=to ทุกคอลัมน์ (หรือเฉพาะ cols) — ใบเดิมที่เคยกรอกค่าไว้
    ClearRows { table: usize, from: usize, to: usize, cols: Option<Vec<usize>> },
    /// ลบตารางระดับบนสุดลำดับ from เป็นต้นไป พร้อมเนื้อหาหลังตาราง from-1 (ต้นฉบับที่มีหลายหน้าเป็นใบซ้ำ ๆ — เหลือหน้าแรกหน้าเดียว)
    KeepFirstTables { count: usize },
    /// แทนเนื้อความทั้งย่อหน้าที่ nth ที่มี anchor ด้วยข้อความใหม่ (คงรูปแบบย่อหน้าและตัวอักษรของ run แรก)
    Para { anchor: String, nth: usize, text: String },
    /// ต่อท้ายข้อความหลังคำว่า anchor ในย่อหน้าแรกที่พบ (ช่อง "ชื่อ ........")
    After { anchor: String, text: String, nth: usize, trim_dots: bool },
}

/// ข้อความล้วนของย่อหน้า/ช่วง XML (รวม <w:t>)
fn plain(x: &str) -> String {
    let mut out = String::new();
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(x, "w:t", p) {
        if og < e { out.push_str(&xml_unesc(&x[og..e - "</w:t>".len()])); }
        p = e.max(s + 1);
    }
    out
}

fn run_xml(rpr: &str, text: &str) -> String {
    format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml_esc(text))
}
/// คุณสมบัติตัวอักษรของ run แรกในช่วง (ใช้ฟอนต์เดียวกับต้นฉบับ)
fn first_rpr(x: &str) -> String {
    next_elem(x, "w:rPr", 0).map(|(s, e, _)| x[s..e].to_string()).unwrap_or_default()
}

/// ช่วงของตารางระดับบนสุดใน body (ข้ามตารางซ้อน)
fn top_tables(x: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut depth = 0i32;
    let mut start = 0;
    let mut i = 0;
    while i < x.len() {
        if x[i..].starts_with("<w:tbl>") || x[i..].starts_with("<w:tbl ") {
            if depth == 0 { start = i; }
            depth += 1;
            i += 6;
        } else if x[i..].starts_with("</w:tbl>") {
            depth -= 1;
            i += 8;
            if depth == 0 { out.push((start, i)); }
        } else { i += x[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1); }
    }
    out
}
/// ช่วงขององค์ประกอบลูกระดับเดียว (w:tr ใน tbl, w:tc ใน tr) — ข้ามตารางซ้อน
fn children(x: &str, name: &str) -> Vec<(usize, usize)> {
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    let mut out = vec![];
    let mut depth = 0i32;
    let mut tbl = 0i32;
    let mut start = 0;
    let mut i = 0;
    let b = x.as_bytes();
    while i < x.len() {
        if x[i..].starts_with("<w:tbl>") || x[i..].starts_with("<w:tbl ") { tbl += 1; i += 6; continue; }
        if x[i..].starts_with("</w:tbl>") { tbl -= 1; i += 8; continue; }
        if tbl == 1 && x[i..].starts_with(&open) && matches!(b.get(i + open.len()), Some(b'>') | Some(b' ')) {
            if depth == 0 { start = i; }
            depth += 1; i += open.len(); continue;
        }
        if tbl == 1 && x[i..].starts_with(&close) {
            depth -= 1; i += close.len();
            if depth == 0 { out.push((start, i)); }
            continue;
        }
        i += x[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    out
}

fn put_in_cell(cell: &str, text: &str, replace: bool) -> String {
    let rpr = first_rpr(cell);
    // ย่อหน้าแรกในเซลล์
    let Some((ps, pe, pog)) = next_elem(cell, "w:p", 0) else { return cell.to_string() };
    let para = &cell[ps..pe];
    let ppr = next_elem(para, "w:pPr", 0).map(|(s, e, _)| para[s..e].to_string()).unwrap_or_default();
    let mut lines = text.split('\n');
    let first = lines.next().unwrap_or("");
    let mut runs = run_xml(&rpr, first);
    for l in lines { runs.push_str(&format!("<w:r>{rpr}<w:br/><w:t xml:space=\"preserve\">{}</w:t></w:r>", xml_esc(l))); }
    let new_para = if pog == pe { format!("<w:p>{ppr}{runs}</w:p>") }
        else if replace { format!("{}{ppr}{runs}</w:p>", &para[..pog - ps]) }
        else { format!("{}{runs}</w:p>", &para[..para.len() - "</w:p>".len()]) };
    format!("{}{}{}", &cell[..ps], new_para, &cell[pe..])
}

/// แทน find ตัวที่อยู่ใกล้ที่สุด "ก่อน" คำว่า anchor ในย่อหน้า (☐ ผ่าน ☐ ไม่ผ่าน: anchor "ไม่ผ่าน" → ☐ ตัวที่สอง)
///   anchor ต้องอยู่ใน <w:t> เดียวกัน · ถ้าไม่พบ find ใช้ช่องติ๊กแบบสัญลักษณ์ Wingdings (<w:sym w:char="F0A8"/> → F0FE) ที่อยู่ก่อน anchor แทน
fn replace_in_para(para: &str, anchor: &str, find: &str, with: &str) -> Option<String> {
    let a = xml_esc(anchor);
    // หา anchor ที่ไม่ได้เป็นส่วนท้ายของคำที่ยาวกว่า (เช่น "ผ่าน" ใน "ไม่ผ่าน")
    let mut from = 0;
    let at = loop {
        let k = para[from..].find(&a)? + from;
        let before = &para[..k];
        let tail: String = before.chars().rev().take_while(|c| *c != '>' && !c.is_whitespace() && *c != '☐' && *c != '□').collect();
        if tail.is_empty() { break k; }
        from = k + a.len();
    };
    let f = xml_esc(find);
    // ช่องติ๊กแบบสัญลักษณ์: (ช่องว่าง, ช่องติ๊ก) — Wingdings F0A8→F0FE, F06F/F0A1→F0FE · Wingdings 2 F0A3/F02A→F052
    let syms = [("F0A8", "F0FE"), ("F06F", "F0FE"), ("F0A1", "F0FE"), ("F0A3", "F052"), ("F02A", "F052")];
    let text_pos = para[..at].rfind(&f);
    let sym_pos = syms.iter().filter_map(|(e, c)| {
        let pat = format!("w:char=\"{e}\"");
        let low = format!("w:char=\"{}\"", e.to_lowercase());
        para[..at].rfind(&pat).map(|i| (i, pat.clone(), *c)).into_iter().chain(para[..at].rfind(&low).map(|i| (i, low.clone(), *c))).max_by_key(|x| x.0)
    }).max_by_key(|x| x.0);
    match (text_pos, sym_pos) {
        (Some(t), Some((s, _, _))) if t >= s => Some(format!("{}{}{}", &para[..t], xml_esc(with), &para[t + f.len()..])),
        (_, Some((s, pat, c))) => Some(format!("{}w:char=\"{c}\"{}", &para[..s], &para[s + pat.len()..])),
        (Some(t), None) => Some(format!("{}{}{}", &para[..t], xml_esc(with), &para[t + f.len()..])),
        (None, None) => None,
    }
}

/// ลบเส้นประนำ (..... / ……) ในข้อความของย่อหน้า — ใช้หลังเติมค่าลงบรรทัดเส้นประเพื่อไม่ให้ล้นบรรทัด
fn strip_leaders(para: &str) -> String {
    let mut out = String::new();
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(para, "w:t", p) {
        out.push_str(&para[p..og.min(e)]);
        if og < e {
            let inner = &para[og..e - "</w:t>".len()];
            let mut t = String::new();
            let mut run = String::new();
            for ch in inner.chars() {
                if ch == '.' || ch == '…' { run.push(ch); continue; }
                if run.chars().count() < 4 { t.push_str(&run); }
                run.clear();
                t.push(ch);
            }
            if run.chars().count() < 4 { t.push_str(&run); }
            out.push_str(&t);
            out.push_str("</w:t>");
        }
        p = e;
        let _ = s;
    }
    out.push_str(&para[p..]);
    out
}

fn after_in_para(para: &str, anchor: &str, text: &str) -> Option<String> {
    // ใส่ run ใหม่ต่อจาก run ที่มี anchor (ตัวอักษรเดียวกัน · ขีดเส้นใต้เพื่อให้เห็นเป็นค่าที่กรอก)
    let a = xml_esc(anchor);
    let mut p = 0;
    while let Some((rs, re, _)) = next_elem(para, "w:r", p) {
        let run = &para[rs..re];
        if run.contains(&a) && plain(run).contains(anchor) {
            // ตัวกำกับรูปลายมือชื่ออย่างเดียว: ไม่เติมช่องว่าง/เส้นใต้
            if !text.is_empty() && text.chars().all(|c| (0xE000..0xE100).contains(&(c as u32))) {
                return Some(format!("{}{}{}", &para[..re], run_xml("", text), &para[re..]));
            }
            // ค่าที่กรอกใช้ตัวอักษรเดียวกับคำนำ (ไม่ขีดเส้นประใต้ — เส้นประนำของแบบฟอร์มถูกตัดออกเมื่อมีค่า)
            let rpr = first_rpr(run);
            return Some(format!("{}{}{}", &para[..re], run_xml(&rpr, &format!(" {text} ")), &para[re..]));
        }
        p = re;
    }
    None
}

pub fn patch_document(xml: &str, ops: &[DocOp]) -> Result<String, String> {
    let mut x = xml.to_string();
    for op in ops {
        match op {
            DocOp::Cell { table, row, col, text, replace } => {
                let tbls = top_tables(&x);
                let (ts, te) = *tbls.get(*table).ok_or_else(|| format!("ไม่พบตารางที่ {}", table + 1))?;
                let t = x[ts..te].to_string();
                let rows = children(&t, "w:tr");
                let (rs, re) = *rows.get(*row).ok_or_else(|| format!("ไม่พบแถวที่ {} ในตารางที่ {}", row + 1, table + 1))?;
                let r = t[rs..re].to_string();
                let cells = children(&format!("<w:tbl>{r}</w:tbl>"), "w:tc");
                let off = "<w:tbl>".len();
                let (cs, ce) = *cells.get(*col).ok_or_else(|| format!("ไม่พบคอลัมน์ที่ {} แถว {} ตาราง {}", col + 1, row + 1, table + 1))?;
                let (cs, ce) = (cs - off, ce - off);
                let new_cell = put_in_cell(&r[cs..ce], text, *replace);
                let new_row = format!("{}{}{}", &r[..cs], new_cell, &r[ce..]);
                let new_t = format!("{}{}{}", &t[..rs], new_row, &t[re..]);
                x.replace_range(ts..te, &new_t);
            }
            DocOp::Para { anchor, nth, text } => {
                let mut p = 0;
                let mut seen = 0;
                let mut ok = false;
                while let Some((s, e, og)) = next_elem(&x, "w:p", p) {
                    let para = x[s..e].to_string();
                    if og < e && plain(&para).contains(anchor.as_str()) {
                        if seen == *nth {
                            let ppr = next_elem(&para, "w:pPr", 0).map(|(a, b, _)| para[a..b].to_string()).unwrap_or_default();
                            let rpr = next_elem(&para, "w:r", 0).map(|(a, b, _)| first_rpr(&para[a..b])).unwrap_or_default();
                            let mut runs = String::new();
                            for (i, l) in text.split('\n').enumerate() {
                                if i > 0 { runs.push_str(&format!("<w:r>{rpr}<w:br/></w:r>")); }
                                runs.push_str(&run_xml(&rpr, l));
                            }
                            let open = &para[..og - s];
                            x.replace_range(s..e, &format!("{open}{ppr}{runs}</w:p>"));
                            ok = true;
                            break;
                        }
                        seen += 1;
                    }
                    p = e;
                }
                if !ok { return Err(format!("ไม่พบย่อหน้าที่มี \"{anchor}\" (ลำดับ {nth})")); }
            }
            DocOp::ClearRows { table, from, to, cols } => {
                let tbls = top_tables(&x);
                let (ts, te) = *tbls.get(*table).ok_or_else(|| format!("ไม่พบตารางที่ {}", table + 1))?;
                let mut t = x[ts..te].to_string();
                for ri in (*from..=*to).rev() {
                    let rows = children(&t, "w:tr");
                    let Some(&(rs, re)) = rows.get(ri) else { continue };
                    let mut r = t[rs..re].to_string();
                    let off = "<w:tbl>".len();
                    let cells = children(&format!("<w:tbl>{r}</w:tbl>"), "w:tc");
                    for (ci, &(cs, ce)) in cells.iter().enumerate().rev() {
                        if let Some(cs_) = cols { if !cs_.contains(&ci) { continue; } }
                        let (cs, ce) = (cs - off, ce - off);
                        let cell = &r[cs..ce];
                        // ลบข้อความทุก <w:t> ในเซลล์ (คงย่อหน้า/รูปแบบ)
                        let mut c2 = String::new();
                        let mut p = 0;
                        while let Some((s, e, og)) = next_elem(cell, "w:t", p) {
                            c2.push_str(&cell[p..s]);
                            c2.push_str(if og < e { &cell[s..og] } else { &cell[s..e] });
                            if og < e { c2.push_str("</w:t>"); }
                            p = e;
                        }
                        c2.push_str(&cell[p..]);
                        r = format!("{}{}{}", &r[..cs], c2, &r[ce..]);
                    }
                    t = format!("{}{}{}", &t[..rs], r, &t[re..]);
                }
                x.replace_range(ts..te, &t);
            }
            DocOp::KeepFirstTables { count } => {
                let tbls = top_tables(&x);
                if tbls.len() > *count && *count > 0 {
                    // ตัดตั้งแต่ท้ายตารางที่ count-1 (รวมย่อหน้าท้ายตารางแรก ๆ ไว้จนถึงตัวแบ่งหน้า) — เก็บ <w:sectPr> ท้ายเอกสาร
                    let cut_from = tbls[*count].0;
                    // เก็บถึงท้ายย่อหน้าที่มีตัวแบ่งหน้า (ย่อหน้านั้นยังเป็นเนื้อหาหน้าแรก) แล้วลบตัวแบ่งหน้าออก
                    let base = tbls[*count - 1].1;
                    let before = &x[base..cut_from];
                    let keep_until = before.rfind("<w:br w:type=\"page\"/>")
                        .and_then(|i| before[i..].find("</w:p>").map(|j| base + i + j + "</w:p>".len()))
                        .unwrap_or(cut_from);
                    let body_end = x.rfind("<w:sectPr").filter(|i| *i > cut_from).unwrap_or_else(|| x.rfind("</w:body>").unwrap_or(x.len()));
                    x.replace_range(keep_until..body_end, "");
                    let head = x[..keep_until].replacen("<w:br w:type=\"page\"/>", "", usize::MAX);
                    let tail = x[keep_until..].to_string();
                    x = head + &tail;
                }
            }
            DocOp::Replace { anchor, find, with, nth } => {
                let mut p = 0;
                let mut seen = 0;
                let mut ok = false;
                while let Some((s, e, _)) = next_elem(&x, "w:p", p) {
                    let para = x[s..e].to_string();
                    if plain(&para).contains(anchor.as_str()) {
                        if seen == *nth {
                            if let Some(np) = replace_in_para(&para, anchor, find, with) { x.replace_range(s..e, &np); ok = true; }
                            break;
                        }
                        seen += 1;
                    }
                    p = e;
                }
                if !ok { return Err(format!("ไม่พบ \"{find}\" ในย่อหน้าที่มี \"{anchor}\"")); }
            }
            DocOp::After { anchor, text, nth, trim_dots } => {
                let mut p = 0;
                let mut seen = 0;
                let mut ok = false;
                while let Some((s, e, _)) = next_elem(&x, "w:p", p) {
                    let para = x[s..e].to_string();
                    if plain(&para).contains(anchor.as_str()) {
                        if seen == *nth {
                            if let Some(np) = after_in_para(&para, anchor, text) {
                                // มีค่าจริง (ไม่ใช่จุดแทนค่าว่าง) → ตัดเส้นประนำ "......" ในย่อหน้านั้นออก
                                let filled = text.chars().any(|c| !matches!(c, '.' | '…' | ' ') && !(0xE000..0xE100).contains(&(c as u32)));
                                let np = if *trim_dots && filled { strip_leaders(&np) } else { np };
                                x.replace_range(s..e, &np); ok = true;
                            }
                            break;
                        }
                        seen += 1;
                    }
                    p = e;
                }
                if !ok { return Err(format!("ไม่พบข้อความ \"{anchor}\" (ต้องอยู่ใน run เดียว)")); }
            }
        }
    }
    Ok(x)
}

/// เติมค่าลง docx พร้อมรูปลายมือชื่อ — ข้อความใน ops มีตัวกำกับ (sig_marker(i)) ตรงที่จะวางรูปที่ i
pub fn fill_docx_sigs(src: &[u8], ops: &[DocOp], sigs: &[DSig]) -> Result<Vec<u8>, String> {
    let mut entries = read_zip(src)?;
    let e = entries.iter_mut().find(|(k, _)| k == "word/document.xml").ok_or("ไม่ใช่ไฟล์ Word (docx)")?;
    let xml = String::from_utf8(e.1.clone()).map_err(|_| "เอกสารไม่ใช่ UTF-8")?;
    let xml = patch_document(&xml, ops)?;
    if sigs.is_empty() { e.1 = xml.into_bytes(); return write_zip(&entries); }
    let (xml, used) = embed_doc_sigs(&xml, sigs, true);
    e.1 = xml.into_bytes();
    attach_doc_sigs(&mut entries, sigs, &used);
    write_zip(&entries)
}

/// ใส่ไฟล์รูปลายมือชื่อ + relationship (rIdIsoSig{i}) ลงแพ็กเกจ docx — ลบของเดิมที่เคยวางไว้ก่อน (ลงนามซ้ำใน Rev. ถัดไป)
fn attach_doc_sigs(entries: &mut Vec<(String, Vec<u8>)>, sigs: &[DSig], used: &[usize]) {
    if used.is_empty() { return; }
    let rels_path = "word/_rels/document.xml.rels";
    let mut rels = get_entry(entries, rels_path)
        .unwrap_or_else(|| r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#.into());
    while let Some(i) = rels.find("<Relationship Id=\"rIdIsoSig") {
        let Some(e) = rels[i..].find("/>").map(|o| i + o + 2) else { break };
        if let Some(t) = attr(&rels[i..e], "Target") { let old = format!("word/{t}"); entries.retain(|(k, _)| *k != old); }
        rels.replace_range(i..e, "");
    }
    for &i in used {
        let media = free_name(entries, "word/media/isosig", ".png", i);
        let target = media.trim_start_matches("word/").to_string();
        let rel = format!(r#"<Relationship Id="{}" Type="{REL_IMAGE}" Target="{target}"/>"#, doc_sig_rid(i));
        rels = rels.replacen("</Relationships>", &format!("{rel}</Relationships>"), 1);
        entries.push((media, sigs[i].img.png.clone()));
    }
    set_entry(entries, rels_path, rels.into_bytes());
    ensure_png_type(entries);
}

// ---------- ลายมือชื่อ: รูป PNG (data URL) วางลอยเหนือชื่อผู้ลงนาม ----------

const REL_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const REL_DRAWING: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const NS_PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const EMU_CM: f64 = 360000.0;
/// กรอบรูปลายมือชื่อ (ซม.) — ย่อตามสัดส่วนของรูป
const SIG_BOX: (f64, f64) = (3.2, 1.1);

#[derive(Clone, Debug)]
pub struct SigImg { pub png: Vec<u8>, pub w: u32, pub h: u32 }
impl SigImg {
    /// ขนาดบนกระดาษ (EMU) ไม่เกินกรอบ SIG_BOX คงสัดส่วน
    fn emu(&self) -> (i64, i64) {
        let (bw, bh) = (SIG_BOX.0 * EMU_CM, SIG_BOX.1 * EMU_CM);
        let a = self.w as f64 / self.h as f64;
        if bw / bh > a { ((bh * a) as i64, bh as i64) } else { (bw as i64, (bw / a) as i64) }
    }
}
/// รูปลายมือชื่อสำหรับ xlsx: ตำแหน่งเซลล์ + ข้อความในเซลล์ (ใช้ประมาณตำแหน่งชื่อ) · dx/dy เลื่อน (ซม.)
#[derive(Clone, Debug)]
pub struct XSig { pub sheet: String, pub cell: String, pub text: String, pub pre: String, pub name: String, pub img: SigImg, pub dx: f64, pub dy: f64 }
/// รูปลายมือชื่อสำหรับ docx: วางที่ตัวกำกับ sig_marker(i) ในข้อความ (หน้าชื่อ)
#[derive(Clone, Debug)]
pub struct DSig { pub img: SigImg, pub name: String, pub dx: f64, pub dy: f64 }

/// ตัวกำกับตำแหน่งรูปที่ i ในข้อความ docx (อักขระ Private Use — ไม่มีในแบบฟอร์มจริง)
pub fn sig_marker(i: usize) -> char { char::from_u32(0xE000 + i as u32).unwrap_or('\u{E000}') }
fn doc_sig_rid(i: usize) -> String { format!("rIdIsoSig{i}") }

/// data:image/png;base64,... → รูป (ค่าว่าง/ไม่ใช่ PNG = ไม่มีลายมือชื่อ)
pub fn decode_sig(v: &str) -> Option<SigImg> {
    use base64::Engine;
    let b64 = v.trim().strip_prefix("data:image/png;base64,")?;
    let png = base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()?;
    if png.len() < 24 || &png[..8] != b"\x89PNG\r\n\x1a\n" || &png[12..16] != b"IHDR" { return None; }
    let w = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(png[20..24].try_into().ok()?);
    (w > 0 && h > 0).then_some(SigImg { png, w, h })
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data { c ^= b as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 }; } }
    !c
}
/// เข้ารหัส PNG RGBA (zlib แบบไม่บีบอัด — ใช้กับรูปตัวอย่างขนาดเล็ก)
pub fn png_rgba(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * 4 + 1) as usize * h as usize);
    for y in 0..h as usize { raw.push(0); raw.extend_from_slice(&px[y * w as usize * 4..(y + 1) * w as usize * 4]); }
    let mut z = vec![0x78, 0x01];
    let chunks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, c) in chunks.iter().enumerate() {
        z.push(if i + 1 == chunks.len() { 1 } else { 0 });
        let n = c.len() as u16;
        z.extend_from_slice(&n.to_le_bytes()); z.extend_from_slice(&(!n).to_le_bytes()); z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |ty: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut td = ty.to_vec(); td.extend_from_slice(d);
        out.extend_from_slice(&td); out.extend_from_slice(&crc32(&td).to_be_bytes());
    };
    let mut ihdr = w.to_be_bytes().to_vec(); ihdr.extend_from_slice(&h.to_be_bytes()); ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr); chunk(b"IDAT", &z); chunk(b"IEND", &[]);
    out
}
/// ลายมือชื่อตัวอย่าง (เส้นหมึกน้ำเงินพื้นโปร่งใส 300×100) — ใช้ในหน้าตัวอย่าง/ตรวจตำแหน่งแม่แบบ · variant ต่างกันเล็กน้อยต่อผู้ลงนาม
pub fn sample_signature(variant: u32) -> String {
    use base64::Engine;
    let (w, h) = (300u32, 100u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let ph = variant as f64 * 0.9;
    let mut stamp = |cx: f64, cy: f64, r: f64| {
        for y in (cy - r - 1.0).max(0.0) as u32..((cy + r + 2.0) as u32).min(h) {
            for x in (cx - r - 1.0).max(0.0) as u32..((cx + r + 2.0) as u32).min(w) {
                let d = ((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt();
                let a = ((r + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
                let i = ((y * w + x) * 4) as usize;
                if a > px[i + 3] { px[i..i + 4].copy_from_slice(&[25, 45, 140, a]); }
            }
        }
    };
    let tau = std::f64::consts::TAU;
    for i in 0..=2400 {
        let t = i as f64 / 2400.0;
        let x = 22.0 + 240.0 * t + 16.0 * (tau * 4.0 * t + ph).sin();
        let y = 50.0 - 26.0 * (tau * 4.0 * t + 0.6 + ph).cos() * (0.55 + 0.45 * (tau * t * 1.5).sin().abs());
        stamp(x, y, 2.0);
    }
    for i in 0..=600 { let t = i as f64 / 600.0; stamp(40.0 + 230.0 * t, 84.0 - 10.0 * t + 3.0 * (tau * t).sin(), 1.6); }
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_rgba(w, h, &px)))
}

fn get_entry(entries: &[(String, Vec<u8>)], n: &str) -> Option<String> { entries.iter().find(|(k, _)| k == n).map(|(_, b)| String::from_utf8_lossy(b).to_string()) }
fn set_entry(entries: &mut Vec<(String, Vec<u8>)>, n: &str, b: Vec<u8>) {
    match entries.iter_mut().find(|(k, _)| k == n) { Some(e) => e.1 = b, None => entries.push((n.to_string(), b)) }
}
/// ชื่อไฟล์ที่ยังไม่มีในแพ็กเกจ: {stem}{n}{ext} เริ่มที่ n = start+1
fn free_name(entries: &[(String, Vec<u8>)], stem: &str, ext: &str, start: usize) -> String {
    let mut n = start + 1;
    loop { let p = format!("{stem}{n}{ext}"); if !entries.iter().any(|(k, _)| *k == p) { return p; } n += 1; }
}
fn ensure_png_type(entries: &mut Vec<(String, Vec<u8>)>) {
    let Some(ct) = get_entry(entries, "[Content_Types].xml") else { return };
    if ct.to_lowercase().contains("extension=\"png\"") { return; }
    let i = ct.find("<Default").or_else(|| ct.find("</Types>")).unwrap_or(ct.len());
    let mut ct = ct;
    ct.insert_str(i, r#"<Default Extension="png" ContentType="image/png"/>"#);
    set_entry(entries, "[Content_Types].xml", ct.into_bytes());
}

/// อักขระที่ไม่กินที่ในแนวนอน (สระบน/ล่าง วรรณยุกต์ไทย)
fn thai_mark(c: char) -> bool { matches!(c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E) }
/// ความกว้างข้อความโดยประมาณ (หน่วย em)
fn text_em(t: &str, narrow: bool) -> f64 {
    t.chars().filter(|c| !thai_mark(*c)).map(|c| if c == ' ' { 0.25 } else if narrow { 0.4 } else { 0.55 }).sum()
}

/// เรขาคณิตของชีต: ความกว้างคอลัมน์ (px) ความสูงแถว (pt) เซลล์ผสาน
struct Geo { cols: Vec<(u32, u32, f64)>, def_w: f64, rows: std::collections::HashMap<u32, f64>, def_h: f64, merges: Vec<(u32, u32, u32, u32)> }
impl Geo {
    fn new(x: &str) -> Geo {
        let fmt = next_elem(x, "sheetFormatPr", 0).map(|(s, _, og)| x[s..og].to_string()).unwrap_or_default();
        let num = |t: &str, a: &str| attr(t, a).and_then(|v| v.parse::<f64>().ok());
        let def_w = num(&fmt, "defaultColWidth").map(|w| w * 7.0 + 5.0)
            .unwrap_or_else(|| ((num(&fmt, "baseColWidth").unwrap_or(8.0) * 7.0 + 5.0) / 8.0).ceil() * 8.0);
        let def_h = num(&fmt, "defaultRowHeight").unwrap_or(15.0);
        let mut cols = vec![];
        let mut p = 0;
        if let (Some(cs), Some(ce)) = (x.find("<cols>"), x.find("</cols>")) {
            p = cs;
            while let Some((s, e, og)) = next_elem(x, "col", p) {
                if s >= ce { break; }
                let t = &x[s..og];
                let (a, b) = (num(t, "min").unwrap_or(0.0) as u32, num(t, "max").unwrap_or(0.0) as u32);
                let w = if attr(t, "hidden").as_deref() == Some("1") { 0.0 } else { num(t, "width").map(|w| (w * 7.0).round()).unwrap_or(def_w) };
                cols.push((a, b, w));
                p = e;
            }
        }
        let _ = p;
        let mut rows = std::collections::HashMap::new();
        let mut p = 0;
        while let Some((s, e, og)) = next_elem(x, "row", p) {
            let t = &x[s..og];
            if let Some(r) = num(t, "r") {
                if attr(t, "hidden").as_deref() == Some("1") { rows.insert(r as u32, 0.0); }
                else if let Some(h) = num(t, "ht") { rows.insert(r as u32, h); }
            }
            p = og.max(s + 1);
            let _ = e;
        }
        let mut merges = vec![];
        let mut p = 0;
        while let Some((s, _, og)) = next_elem(x, "mergeCell", p) {
            if let Some((a, b)) = attr(&x[s..og], "ref").as_deref().and_then(|r| r.split_once(':')).map(|(a, b)| (a.to_string(), b.to_string())) {
                if let (Some((c1, r1)), Some((c2, r2))) = (parse_a1(&a), parse_a1(&b)) { merges.push((c1.min(c2), r1.min(r2), c1.max(c2), r1.max(r2))); }
            }
            p = og;
        }
        Geo { cols, def_w, rows, def_h, merges }
    }
    fn col_w(&self, c: u32) -> f64 { self.cols.iter().find(|(a, b, _)| c >= *a && c <= *b).map(|x| x.2).unwrap_or(self.def_w) }
    fn row_h(&self, r: u32) -> f64 { self.rows.get(&r).copied().unwrap_or(self.def_h) }
    fn x_of(&self, c: u32) -> f64 { (1..c).map(|i| self.col_w(i)).sum() }
    fn y_of(&self, r: u32) -> f64 { (1..r).map(|i| self.row_h(i)).sum() }
    /// ตำแหน่ง px → (คอลัมน์เริ่ม 0, ระยะในคอลัมน์ px)
    fn at_x(&self, x: f64) -> (u32, f64) {
        let (mut c, mut acc) = (1u32, 0.0);
        while c < 16384 { let w = self.col_w(c); if acc + w > x { break; } acc += w; c += 1; }
        (c - 1, (x - acc).max(0.0))
    }
    fn at_y(&self, y: f64) -> (u32, f64) {
        let (mut r, mut acc) = (1u32, 0.0);
        while r < 1_048_576 { let h = self.row_h(r); if acc + h > y { break; } acc += h; r += 1; }
        (r - 1, (y - acc).max(0.0))
    }
    fn area(&self, c: u32, r: u32) -> (u32, u32, u32, u32) {
        self.merges.iter().copied().find(|(c1, r1, c2, r2)| c >= *c1 && c <= *c2 && r >= *r1 && r <= *r2).unwrap_or((c, r, c, r))
    }
}

/// รูปแบบเซลล์จาก styles.xml: (จัดแนวนอน, จัดแนวตั้ง, ขนาดฟอนต์ pt, ฟอนต์แคบแบบไทย)
fn cell_styles(styles: &str) -> Vec<Style> {
    let mut fonts = vec![];
    if let (Some(a), Some(b)) = (styles.find("<fonts"), styles.find("</fonts>")) {
        let mut p = a + 6;
        while let Some((s, e, og)) = next_elem(styles, "font", p) {
            if s >= b { break; }
            let f = &styles[s..e];
            let sz = next_elem(f, "sz", 0).and_then(|(x, _, g)| attr(&f[x..g], "val")).and_then(|v| v.parse::<f64>().ok()).unwrap_or(11.0);
            let name = next_elem(f, "name", 0).and_then(|(x, _, g)| attr(&f[x..g], "val")).unwrap_or_default().to_lowercase();
            fonts.push((sz, ["angsana", "cordia", "browallia", "dillenia", "eucrosia", "jasmine", "lily", "irisupc", "th sarabun"].iter().any(|n| name.contains(n))));
            p = e.max(og);
        }
    }
    let mut out = vec![];
    if let (Some(a), Some(b)) = (styles.find("<cellXfs"), styles.find("</cellXfs>")) {
        let mut p = a + 8;
        while let Some((s, e, og)) = next_elem(styles, "xf", p) {
            if s >= b { break; }
            let tag = &styles[s..og];
            let body = &styles[og..e];
            let al = next_elem(body, "alignment", 0).map(|(x, _, g)| body[x..g].to_string()).unwrap_or_default();
            let f = attr(tag, "fontId").and_then(|v| v.parse::<usize>().ok()).and_then(|i| fonts.get(i).copied()).unwrap_or((11.0, false));
            out.push((attr(&al, "horizontal").unwrap_or_default(), attr(&al, "vertical").unwrap_or_else(|| "bottom".into()), f.0, f.1));
            p = e.max(og);
        }
    }
    out
}

type Style = (String, String, f64, bool);
type Rect = (f64, f64, f64, f64);
/// ข้อความในเซลล์ (area) บนกระดาษโดยประมาณ: ความสูงบรรทัด (pt), ขอบบนของบรรทัดแรก, [(ซ้าย px, กว้าง px)] ต่อบรรทัด
fn text_block(g: &Geo, st: &Style, area: (u32, u32, u32, u32), text: &str) -> (f64, f64, Vec<(f64, f64)>) {
    let (c1, r1, c2, r2) = area;
    let (al, ar, at, ab) = (g.x_of(c1), g.x_of(c2 + 1), g.y_of(r1), g.y_of(r2 + 1));
    let (h, v, sz, narrow) = st;
    let em = sz * 96.0 / 72.0;
    let lh = sz * 1.3;
    let lines: Vec<&str> = text.split('\n').collect();
    let block = lh * lines.len() as f64;
    let top = match v.as_str() { "top" => at + 1.0, "center" | "distributed" | "justify" => at + (ab - at - block) / 2.0, _ => ab - block - 1.0 }.max(at);
    let ls = lines.iter().map(|l| {
        let w = text_em(l, *narrow) * em;
        (match h.as_str() { "center" | "centerContinuous" => al + (ar - al - w) / 2.0, "right" => ar - w - 3.0, _ => al + 3.0 }, w)
    }).collect();
    (lh, top, ls)
}
fn hit(a: &Rect, b: &Rect) -> bool { a.0 + 2.0 < b.2 && b.0 + 2.0 < a.2 && a.1 + 1.5 < b.3 && b.1 + 1.5 < a.3 }

/// สิ่งที่มีอยู่บนชีต: กรอบข้อความของเซลล์อื่น [(เซลล์ซ้ายบน, กรอบ)] · กรอบเซลล์ผสาน · ขอบขวาของพื้นที่ใช้งาน (px)
struct Occ { texts: Vec<((u32, u32), Rect)>, merged: Vec<((u32, u32), Rect)>, max_x: f64 }
fn sheet_occ(g: &Geo, sheet: &str, styles: &[Style], sst: &[String]) -> Occ {
    let mut texts = vec![];
    let mut max_x: f64 = 0.0;
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(sheet, "c", p) {
        p = e.max(s + 1);
        if og >= e { continue; }
        let tag = &sheet[s..og];
        let Some((c, r)) = attr(tag, "r").and_then(|a| parse_a1(&a)) else { continue };
        let body = &sheet[og..e];
        let v = next_elem(body, "v", 0).filter(|(_, b, o)| o < b).map(|(_, b, o)| body[o..b - 4].to_string()).unwrap_or_default();
        let text = if attr(tag, "t").as_deref() == Some("s") { v.trim().parse::<usize>().ok().and_then(|i| sst.get(i).cloned()).unwrap_or_default() }
            else if body.contains("<is>") { t_text(body) } else { xml_unesc(&v) };
        if text.trim().is_empty() { continue; }
        let area = g.area(c, r);
        if (area.0, area.1) != (c, r) { continue; }
        let st = attr(tag, "s").and_then(|v| v.parse::<usize>().ok()).and_then(|i| styles.get(i).cloned()).unwrap_or(("".into(), "bottom".into(), 11.0, false));
        let (lh, top, ls) = text_block(g, &st, area, &text);
        max_x = max_x.max(g.x_of(area.2 + 1));
        for (i, (l, w)) in ls.into_iter().enumerate() { if w > 0.0 { texts.push(((c, r), (l, top + lh * i as f64, l + w, top + lh * (i + 1) as f64))); } }
    }
    let merged: Vec<((u32, u32), Rect)> = g.merges.iter().map(|&(c1, r1, c2, r2)| ((c1, r1), (g.x_of(c1), g.y_of(r1), g.x_of(c2 + 1), g.y_of(r2 + 1)))).collect();
    // ขอบขวาของเนื้อหา (ช่องที่มีข้อความ/ช่องผสาน) — รูปไม่ล้นออกไปขยายพื้นที่พิมพ์
    for (_, r) in &merged { max_x = max_x.max(r.2); }
    Occ { texts, merged, max_x: if max_x > 0.0 { max_x } else { f64::MAX } }
}
fn t_text(x: &str) -> String {
    let mut out = String::new();
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(x, "t", p) { if og < e { out.push_str(&xml_unesc(&x[og..e - 4])); } p = e.max(s + 1); }
    out
}
fn shared_strings(x: &str) -> Vec<String> {
    let mut out = vec![];
    let mut p = 0;
    while let Some((s, e, og)) = next_elem(x, "si", p) { out.push(if og < e { t_text(&x[og..e]) } else { String::new() }); p = e.max(s + 1); }
    out
}

/// ตำแหน่งรูป (px จากซ้ายชีต, pt จากบนชีต):
///   1) เหนือชื่อ — กึ่งกลางตรงชื่อ ฐานรูปเลยขอบบนบรรทัดชื่อลงมาเล็กน้อย
///   2) ถ้าข้างบนมีข้อความ (บรรทัดหัวใบ/ป้ายในเซลล์เดียวกัน) → ต่อท้ายข้อความในบรรทัดเดียวกัน ถ้าที่ว่างพอและไม่ข้ามเข้าช่องผสานอื่น
///   3) ไม่มีที่ว่างเลย → ตำแหน่งที่ 1
fn place_xsig(g: &Geo, style: &Style, s: &XSig, cell: (u32, u32), img: (f64, f64), occ: &Occ) -> (f64, f64) {
    let area = g.area(cell.0, cell.1);
    let (c1, r1, c2, r2) = area;
    let merged = (c1, r1) != (c2, r2);
    let (al, ar) = (g.x_of(c1), g.x_of(c2 + 1));
    let (h, _, sz, narrow) = style;
    let em = sz * 96.0 / 72.0;
    let (lh, top, ls) = text_block(g, style, area, &s.text);
    let k = s.pre.matches('\n').count().min(ls.len().saturating_sub(1));
    let (left, line_w) = ls.get(k).copied().unwrap_or((al + 3.0, 0.0));
    let pre_line = s.pre.rsplit('\n').next().unwrap_or("");
    let line_top = top + lh * k as f64;
    let (iw, ih) = img;
    let y = (line_top + 0.35 * lh - ih).max(0.0);
    let name_c = if s.text.trim().is_empty() {
        if matches!(h.as_str(), "center" | "centerContinuous") { (al + ar) / 2.0 } else { al + iw / 2.0 }
    } else { left + text_em(pre_line, *narrow) * em + text_em(&s.name, *narrow) * em / 2.0 };
    let mut x = name_c - iw / 2.0;
    if merged && ar - al >= iw { x = x.min(ar - iw); }
    if ar - al >= iw || merged { x = x.max(al); }
    let above = (x.max(0.0), y);
    if s.text.trim().is_empty() { return above; }
    let own: Vec<Rect> = ls.iter().enumerate().filter(|(i, _)| *i != k).map(|(i, (l, w))| (*l, top + lh * i as f64, l + w, top + lh * (i + 1) as f64)).collect();
    let others = |r: &Rect, with_merged: bool| own.iter().any(|o| hit(r, o))
        || occ.texts.iter().any(|(c, o)| *c != (c1, r1) && hit(r, o))
        || (with_merged && occ.merged.iter().any(|(c, o)| *c != (c1, r1) && hit(r, o)));
    let ra = (above.0, above.1, above.0 + iw, above.1 + ih);
    if !others(&ra, false) { return above; }
    //   ชิดขวาสุดของพื้นที่ใช้งานก่อน (ไม่ขึ้นกับความกว้างตัวอักษรจริง) แล้วจึงต่อท้ายข้อความทันที
    let by = (line_top + lh / 2.0 - ih / 2.0).max(0.0);
    let end = left + line_w + 12.0;
    let limit = if merged { ar } else { occ.max_x };
    for bx in [limit - iw - 4.0, end] {
        // ขอบบน/ล่างของรูปเป็นพื้นโปร่งใสส่วนใหญ่ — ยอมให้ล้นเข้าแถวข้างเคียงเล็กน้อย
        let rb = (bx, by + ih * 0.2, bx + iw, by + ih * 0.8);
        if bx >= end && bx + iw <= limit && limit < f64::MAX && !others(&rb, true) { return (bx, by); }
    }
    above
}

/// วางรูปลายมือชื่อลอยบนชีต (ต่อท้าย drawing เดิมของชีต หรือสร้างใหม่) — ไม่แตะความสูงแถว/ข้อความในเซลล์
pub fn add_xlsx_sigs(src: &[u8], sigs: &[XSig]) -> Result<Vec<u8>, String> {
    if sigs.is_empty() { return Ok(src.to_vec()); }
    let mut entries = read_zip(src)?;
    let styles = cell_styles(&get_entry(&entries, "xl/styles.xml").unwrap_or_default());
    let sst = shared_strings(&get_entry(&entries, "xl/sharedStrings.xml").unwrap_or_default());
    let mut by_sheet: Vec<(String, Vec<&XSig>)> = vec![];
    for s in sigs {
        let path = sheet_path(&entries, &s.sheet)?;
        match by_sheet.iter_mut().find(|(p, _)| *p == path) { Some((_, v)) => v.push(s), None => by_sheet.push((path, vec![s])) }
    }
    let mut media_i = 0usize;
    for (path, list) in by_sheet {
        let mut sheet = get_entry(&entries, &path).ok_or("ไม่พบไฟล์ชีต")?;
        let g = Geo::new(&sheet);
        let occ = sheet_occ(&g, &sheet, &styles, &sst);
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        let sheet_rels_path = format!("{dir}/_rels/{file}.rels");
        // drawing เดิมของชีต (โลโก้/กล่องข้อความ) หรือสร้างใหม่
        let drawing = match sheet_drawings(&entries, &path).into_iter().find(|d| entries.iter().any(|(k, _)| k == d)) {
            Some(d) => d,
            None => {
                let d = free_name(&entries, "xl/drawings/drawing", ".xml", 0);
                set_entry(&mut entries, &d, format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><xdr:wsDr xmlns:xdr="{NS_XDR}" xmlns:a="{NS_A}" xmlns:r="{NS_R}"></xdr:wsDr>"#).into_bytes());
                let mut rels = get_entry(&entries, &sheet_rels_path).unwrap_or_else(|| r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#.into());
                let mut n = 1; while rels.contains(&format!("Id=\"rId{n}\"")) { n += 1; }
                let rid = format!("rId{n}");
                let target = format!("../drawings/{}", d.rsplit('/').next().unwrap_or(""));
                rels = rels.replacen("</Relationships>", &format!(r#"<Relationship Id="{rid}" Type="{REL_DRAWING}" Target="{target}"/></Relationships>"#), 1);
                set_entry(&mut entries, &sheet_rels_path, rels.into_bytes());
                // <drawing> ต้องอยู่ก่อน legacyDrawing/…/tableParts/extLst ตามลำดับใน schema
                let el = if sheet[..sheet.find('>').unwrap_or(0)].contains("xmlns:r=") { format!(r#"<drawing r:id="{rid}"/>"#) } else { format!(r#"<drawing xmlns:r="{NS_R}" r:id="{rid}"/>"#) };
                let at = ["<legacyDrawing", "<legacyDrawingHF", "<drawingHF", "<picture", "<oleObjects", "<controls", "<webPublishItems", "<tableParts", "<extLst", "</worksheet>"]
                    .iter().filter_map(|t| sheet.find(t)).min().ok_or("ชีตไม่สมบูรณ์")?;
                sheet.insert_str(at, &el);
                set_entry(&mut entries, &path, sheet.clone().into_bytes());
                if let Some(ct) = get_entry(&entries, "[Content_Types].xml") {
                    let ov = format!(r#"<Override PartName="/{d}" ContentType="application/vnd.openxmlformats-officedocument.drawing+xml"/>"#);
                    set_entry(&mut entries, "[Content_Types].xml", ct.replacen("</Types>", &format!("{ov}</Types>"), 1).into_bytes());
                }
                d
            }
        };
        let (ddir, dfile) = drawing.rsplit_once('/').unwrap_or(("", drawing.as_str()));
        let drels_path = format!("{ddir}/_rels/{dfile}.rels");
        let mut drels = get_entry(&entries, &drels_path).unwrap_or_else(|| r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#.into());
        let mut dxml = get_entry(&entries, &drawing).unwrap_or_default();
        let mut anchors = String::new();
        for s in list {
            let (c, r) = parse_a1(&s.cell).ok_or_else(|| format!("ตำแหน่งเซลล์ไม่ถูกต้อง: {}", s.cell))?;
            let (c1, r1, _, _) = g.area(c, r);
            let a1 = format!("{}{}", col_name(c1), r1);
            let si = find_cell_style(&sheet, &a1).or_else(|| find_cell_style(&sheet, &format!("{}{}", col_name(c), r))).unwrap_or(0);
            let style = styles.get(si).cloned().unwrap_or(("".into(), "bottom".into(), 11.0, false));
            let (cx, cy) = s.img.emu();
            let (x, y) = place_xsig(&g, &style, s, (c, r), (cx as f64 / 9525.0, cy as f64 / 12700.0), &occ);
            let (x, y) = ((x + s.dx * 37.8).max(0.0), (y + s.dy * 28.35).max(0.0));
            let (col0, xo) = g.at_x(x);
            let (row0, yo) = g.at_y(y);
            media_i += 1;
            let media = free_name(&entries, "xl/media/isosig", ".png", 0);
            entries.push((media.clone(), s.img.png.clone()));
            let mut n = 1; while drels.contains(&format!("Id=\"rId{n}\"")) { n += 1; }
            let rid = format!("rId{n}");
            drels = drels.replacen("</Relationships>", &format!(r#"<Relationship Id="{rid}" Type="{REL_IMAGE}" Target="../media/{}"/></Relationships>"#, media.rsplit('/').next().unwrap_or("")), 1);
            let id = max_id(&dxml, "cNvPr") + media_i;
            anchors.push_str(&format!(
                r#"<xdr:oneCellAnchor xmlns:xdr="{NS_XDR}" xmlns:a="{NS_A}" xmlns:r="{NS_R}"><xdr:from><xdr:col>{col0}</xdr:col><xdr:colOff>{}</xdr:colOff><xdr:row>{row0}</xdr:row><xdr:rowOff>{}</xdr:rowOff></xdr:from><xdr:ext cx="{cx}" cy="{cy}"/><xdr:pic><xdr:nvPicPr><xdr:cNvPr id="{id}" name="ลายมือชื่อ {id}"/><xdr:cNvPicPr><a:picLocks noChangeAspect="1"/></xdr:cNvPicPr></xdr:nvPicPr><xdr:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></xdr:blipFill><xdr:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></xdr:spPr></xdr:pic><xdr:clientData/></xdr:oneCellAnchor>"#,
                (xo * 9525.0) as i64, (yo * 12700.0) as i64));
        }
        // ปิดท้าย root ของ drawing (prefix อาจไม่ใช่ xdr)
        let close = dxml.rfind("</").ok_or("drawing ไม่สมบูรณ์")?;
        dxml.insert_str(close, &anchors);
        set_entry(&mut entries, &drawing, dxml.into_bytes());
        set_entry(&mut entries, &drels_path, drels.into_bytes());
    }
    ensure_png_type(&mut entries);
    write_zip(&entries)
}
/// id สูงสุดของ <...:{tag} id="n"> ในเอกสาร (รูปใหม่ใช้ id ต่อจากนี้ ไม่ซ้ำของเดิม)
fn max_id(x: &str, tag: &str) -> usize {
    let pat = format!(":{tag} id=\"");
    x.match_indices(&pat).filter_map(|(i, _)| x[i + pat.len()..].split('"').next()?.parse::<usize>().ok()).max().unwrap_or(0)
}
fn find_cell_style(sheet: &str, a1: &str) -> Option<usize> {
    let pat = format!("<c r=\"{a1}\"");
    let mut p = 0;
    while let Some(i) = sheet[p..].find(&pat).map(|i| i + p) {
        let j = i + pat.len();
        if matches!(sheet.as_bytes().get(j), Some(b' ') | Some(b'>') | Some(b'/')) {
            let gt = sheet[i..].find('>')? + i;
            return attr(&sheet[i..gt], "s").and_then(|v| v.parse().ok());
        }
        p = j;
    }
    None
}

/// ระยะเว้นเหนือบรรทัดชื่อ (twip) เมื่อชื่ออยู่บรรทัดแรกของช่องตาราง — พอสำหรับรูปสูง SIG_BOX
const SIG_ROOM_TWIP: i64 = 640;

/// ย่อหน้าที่ตำแหน่ง k เป็นย่อหน้าแรกที่มีข้อความในช่องตาราง → ตั้ง spacing before ให้มีที่วางลายมือชื่อ
fn make_room_above(x: &mut String, k: usize) {
    let before = &x[..k];
    let p_at = [before.rfind("<w:p>"), before.rfind("<w:p ")].into_iter().flatten().max();
    let tc_at = [before.rfind("<w:tc>"), before.rfind("<w:tc ")].into_iter().flatten().max();
    let (Some(p), Some(tc)) = (p_at, tc_at) else { return };
    if tc > p || before[tc..].contains("</w:tc>") { return; }
    // มีข้อความในย่อหน้าก่อนหน้าในช่องเดียวกันแล้ว = มีที่ว่าง/บรรทัดลงชื่ออยู่เหนือชื่อ
    let prior = &x[tc..p];
    let txt = |r: &str| !r.split("</w:t>").next().unwrap_or("").trim().is_empty();
    if prior.split("<w:t>").skip(1).any(txt) || prior.split("<w:t ").skip(1).any(|t| t.split_once('>').map(|(_, r)| txt(r)).unwrap_or(false)) { return; }
    let body_end = x[p..].find("<w:r").map(|r| p + r).unwrap_or(k);
    let want = format!("w:before=\"{SIG_ROOM_TWIP}\"");
    if let Some(pp) = x[p..body_end].find("<w:pPr").map(|o| p + o) {
        let pp_end = x[pp..].find("</w:pPr>").map(|o| pp + o).unwrap_or(body_end);
        if let Some(sp) = x[pp..pp_end].find("<w:spacing").map(|o| pp + o) {
            let se = x[sp..].find('>').map(|o| sp + o).unwrap_or(sp);
            let mut tag = x[sp..se].to_string();
            for attr in ["w:before=", "w:beforeLines=", "w:beforeAutospacing="] {
                if let Some(a) = tag.find(attr) {
                    let q = a + attr.len() + 1;
                    if let Some(qe) = tag[q..].find('"') { tag.replace_range(a..q + qe + 1, ""); }
                }
            }
            tag = tag.trim_end_matches('/').trim_end().to_string();
            let close = if x[sp..=se].ends_with("/>") { "/" } else { "" };
            x.replace_range(sp..=se, &format!("{tag} {want}{close}>"));
        } else {
            let after = ["<w:ind", "<w:contextualSpacing", "<w:jc", "<w:textDirection", "<w:textAlignment", "<w:outlineLvl", "<w:rPr", "<w:sectPr", "</w:pPr>"]
                .iter().filter_map(|t| x[pp..=pp_end.min(x.len() - 1)].find(t).map(|o| pp + o)).min().unwrap_or(pp_end);
            x.insert_str(after, &format!("<w:spacing {want}/>"));
        }
    } else {
        let gt = x[p..].find('>').map(|o| p + o + 1).unwrap_or(p);
        x.insert_str(gt, &format!("<w:pPr><w:spacing {want}/></w:pPr>"));
    }
}

/// แทนตัวกำกับในเอกสารด้วยรูปลอย (wp:anchor) วางเหนือบรรทัดชื่อ — คืนเอกสารใหม่ + ลำดับรูปที่วางจริง
fn embed_doc_sigs(xml: &str, sigs: &[DSig], room: bool) -> (String, Vec<usize>) {
    let mut x = xml.to_string();
    let mut used = vec![];
    let base_id = max_id(xml, "docPr").max(max_id(xml, "cNvPr"));
    for (i, s) in sigs.iter().enumerate() {
        let m = sig_marker(i);
        let Some(k0) = x.find(m) else { continue };
        // ชื่อเป็นบรรทัดแรกที่มีข้อความในช่องตาราง (ติดหัวตาราง) → ไม่มีที่ว่างเหนือชื่อ รูปจะทับหัวช่อง: เว้นที่เหนือบรรทัดชื่อให้พอวางลายมือชื่อ
        if room { make_room_above(&mut x, k0); }
        let Some(k) = x.find(m) else { continue };
        let before = &x[..k];
        let t_open = [before.rfind("<w:t>"), before.rfind("<w:t ")].into_iter().flatten().max();
        let r_open = t_open.and_then(|t| [x[..t].rfind("<w:r>"), x[..t].rfind("<w:r ")].into_iter().flatten().max());
        let (Some(_), Some(ro)) = (t_open, r_open) else { x = x.replacen(m, "", 1); continue };
        let rpr = first_rpr(&x[ro..t_open.unwrap()]);
        let (cx, cy) = s.img.emu();
        // กึ่งกลางรูปตรงกึ่งกลางชื่อ (ประมาณ 0.19 ซม./ตัวอักษร) · ฐานรูปเลยขอบบนของบรรทัดลงมาเล็กน้อย
        let name_w = s.name.chars().filter(|c| !thai_mark(*c)).count() as f64 * 0.19 * EMU_CM;
        let ox = ((if name_w > 0.0 { name_w / 2.0 - cx as f64 / 2.0 } else { 0.0 }) + s.dx * EMU_CM) as i64;
        let oy = (-(cy as f64) + 0.2 * EMU_CM + s.dy * EMU_CM) as i64;
        let id = base_id + i + 1;
        let drawing = format!(
            r#"<w:r><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="251700000" behindDoc="0" locked="0" layoutInCell="0" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="character"><wp:posOffset>{ox}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="line"><wp:posOffset>{oy}</wp:posOffset></wp:positionV><wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="{id}" name="ลายมือชื่อ {id}"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="{NS_A}" noChangeAspect="1"/></wp:cNvGraphicFramePr><a:graphic xmlns:a="{NS_A}"><a:graphicData uri="{NS_PIC}"><pic:pic xmlns:pic="{NS_PIC}"><pic:nvPicPr><pic:cNvPr id="{id}" name="isosig{i}.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
            doc_sig_rid(i));
        x.replace_range(k..k + m.len_utf8(), &format!("</w:t></w:r>{drawing}<w:r>{rpr}<w:t xml:space=\"preserve\">"));
        used.push(i);
    }
    if !used.is_empty() {
        if let Some(ds) = x.find("<w:document") {
            let gt = x[ds..].find('>').map(|g| g + ds).unwrap_or(ds);
            let mut add = String::new();
            if !x[ds..gt].contains("xmlns:wp=") { add.push_str(&format!(" xmlns:wp=\"{NS_WP}\"")); }
            if !x[ds..gt].contains("xmlns:r=") { add.push_str(&format!(" xmlns:r=\"{NS_R}\"")); }
            let at = if x.as_bytes()[gt - 1] == b'/' { gt - 1 } else { gt };
            x.insert_str(at, &add);
        }
    }
    (x, used)
}


// ---------- แผนการเติมค่า: template (ใน schema) + ข้อมูลใบ → คำสั่งเขียน ----------
//   template = { "file": "xlsx"|"docx", "map": [ ... ] } — แต่ละรายการระบุที่มาของค่า 1 อย่าง และตำแหน่งในไฟล์ต้นฉบับ
//   ที่มาของค่า: "field" (ช่องหัวใบ) · "field"+"option" (ติ๊กเมื่อเลือกตัวเลือกนั้น) · "table" (แถวตาราง) · "meta" (เลขที่ Rev. ผู้จัดทำ…) · "step" (ผู้ตรวจ/ผู้อนุมัติ)
//   ตำแหน่ง xlsx: "cell":"C5" (+ "sheet") · docx: "docTable"/"row"/"col" หรือ "after":"ข้อความนำ" (+ "nth") · ติ๊กใน docx: "anchor":"ผ่าน"
use serde_json::Value;

/// Xlsx(ล้าง, เขียน, ลายมือชื่อ) · Docx(คำสั่ง, ลายมือชื่อ — ตัวกำกับ sig_marker(i) อยู่ในข้อความของคำสั่ง)
pub enum Plan { Xlsx(Vec<(String, String)>, Vec<(String, String, String)>, Vec<XSig>), Docx(Vec<DocOp>, Vec<DSig>) }

/// ตำแหน่ง {@xxxName} ในข้อความประกอบ → (เริ่ม, จบ, ผู้ลงนาม xxx)
fn name_slots(t: &str) -> Vec<(usize, usize, String)> {
    let mut out = vec![];
    let mut p = 0;
    while let Some(i) = t[p..].find("{@").map(|i| i + p) {
        let Some(j) = t[i..].find('}').map(|j| j + i) else { break };
        let key = &t[i + 2..j];
        if !key.contains('?') {
            let k = key.split(':').next().unwrap_or("");
            if let Some(s) = k.strip_suffix("Name").filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) { out.push((i, j + 1, s.to_string())); }
        }
        p = j + 1;
    }
    out
}
/// (ชีต, เซลล์) ของตำแหน่ง xlsx — t เป็น "C5" หรือ {"cell","sheet"} · ชีตจากรายการ e ถ้า t ไม่ระบุ
fn xsig_at(t: &Value, e: &Value) -> Option<(String, String)> {
    let cell = t.as_str().or_else(|| t["cell"].as_str())?;
    parse_a1(cell)?;
    Some((t["sheet"].as_str().or_else(|| e["sheet"].as_str()).unwrap_or("").to_string(), cell.to_string()))
}
/// ลายมือชื่อที่ตำแหน่งระบุเอง ("sign": target / {"meta":"preparedSignature", ...target})
fn put_sign(kind: &str, t: &Value, e: &Value, img: SigImg, xsigs: &mut Vec<XSig>, ds: &mut Vec<DocOp>, dsigs: &mut Vec<DSig>) -> Result<(), String> {
    let (dx, dy) = (t["dx"].as_f64().unwrap_or(0.0), t["dy"].as_f64().unwrap_or(0.0));
    if kind == "xlsx" {
        let (sheet, cell) = xsig_at(t, e).ok_or("ตำแหน่งลายมือชื่อต้องระบุ cell")?;
        xsigs.push(XSig { sheet, cell, text: String::new(), pre: String::new(), name: String::new(), img, dx, dy });
        return Ok(());
    }
    let m = sig_marker(dsigs.len()).to_string();
    if let Some(a) = t["after"].as_str().or_else(|| t["para"].as_str()) {
        ds.push(DocOp::After { anchor: a.to_string(), text: m, nth: t["nth"].as_u64().unwrap_or(0) as usize, trim_dots: false });
    } else {
        let n = |k: &str| t[k].as_u64().map(|x| x as usize).ok_or_else(|| format!("ตำแหน่งลายมือชื่อต้องระบุ {k}"));
        ds.push(DocOp::Cell { table: n("docTable")?, row: n("row")?, col: n("col")?, text: m, replace: false });
    }
    dsigs.push(DSig { img, name: String::new(), dx, dy });
    Ok(())
}

fn xlsx_opts(template: &Value) -> XlsxOpts {
    let keep = template["sheets"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let textboxes = match &template["dropTextboxes"] {
        Value::Bool(true) => vec![(String::new(), String::new())],
        Value::Array(a) => a.iter().map(|x| match x { Value::String(r) => (String::new(), r.clone()), o => (sv(&o["sheet"]), sv(&o["range"])) }).collect(),
        _ => vec![],
    };
    XlsxOpts { keep, textboxes }
}

const TH_MONTHS: [&str; 13] = ["", "ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.", "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค."];
/// YYYY-MM-DD (หรือ ISO datetime) → วันที่ไทย: short = 6/11/2569 · long = 6 พ.ย. 2569
pub fn th_date(v: &str, long: bool) -> String {
    let d = &v[..v.len().min(10)];
    let p: Vec<&str> = d.split('-').collect();
    if p.len() != 3 { return v.to_string(); }
    let (Ok(y), Ok(m), Ok(dd)) = (p[0].parse::<i64>(), p[1].parse::<usize>(), p[2].parse::<u32>()) else { return v.to_string() };
    if !(1..=12).contains(&m) { return v.to_string(); }
    if long { format!("{dd} {} {}", TH_MONTHS[m], y + 543) } else { format!("{dd}/{m}/{}", y + 543) }
}

fn sv(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(), Value::Null => String::new(), Value::Bool(b) => if *b { "✓".into() } else { String::new() },
        // ตัวเลือกหลายรายการ (lookup multiple / checkbox) พิมพ์คั่นด้วยจุลภาค
        Value::Array(a) => a.iter().map(sv).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "),
        o => o.to_string(),
    }
}
fn fmt_val(e: &Value, raw: &Value, field_type: &str) -> String {
    let t = sv(raw);
    // แปลงค่าเป็นข้อความบนกระดาษ เช่น "values": {"pass":"✓ ผ่าน","fail":"✗ ไม่ผ่าน"}
    let t = match e["values"].as_object().and_then(|m| m.get(&t)) { Some(v) => sv(v), None => t };
    let fmt = e["format"].as_str().unwrap_or(if matches!(field_type, "date") { "short" } else { "" });
    let t = match fmt { "short" => th_date(&t, false), "long" => th_date(&t, true), _ => t };
    if t.is_empty() { return t; }
    format!("{}{}{}", e["prefix"].as_str().unwrap_or(""), t, e["suffix"].as_str().unwrap_or(""))
}
fn selected(raw: &Value, opt: &str) -> bool {
    match raw { Value::Array(a) => a.iter().any(|x| x.as_str() == Some(opt)), Value::String(s) => s == opt, Value::Bool(b) => *b && (opt == "true" || opt == "yes"), _ => false }
}
fn field_type(schema: &Value, key: &str) -> String {
    schema["header_fields"].as_array().and_then(|a| a.iter().find(|f| f["key"] == key)).and_then(|f| f["type"].as_str()).unwrap_or("").to_string()
}

/// ตำแหน่งปลายทาง 1 จุด → คำสั่งเขียน
fn put(kind: &str, t: &Value, text: String, xs: &mut Vec<(String, String, String)>, ds: &mut Vec<DocOp>) -> Result<(), String> {
    if text.is_empty() { return Ok(()); }
    if kind == "xlsx" {
        let cell = t.as_str().or_else(|| t["cell"].as_str()).ok_or("ต้องระบุ cell")?;
        parse_a1(cell).ok_or_else(|| format!("ตำแหน่งเซลล์ไม่ถูกต้อง: {cell}"))?;
        xs.push((t["sheet"].as_str().unwrap_or("").to_string(), cell.to_string(), text));
    } else if let Some(a) = t["para"].as_str() {
        ds.push(DocOp::Para { anchor: a.to_string(), nth: t["nth"].as_u64().unwrap_or(0) as usize, text });
    } else if let Some(a) = t["after"].as_str() {
        ds.push(DocOp::After { anchor: a.to_string(), text, nth: t["nth"].as_u64().unwrap_or(0) as usize, trim_dots: t["trimDots"].as_bool().unwrap_or(true) });
    } else {
        let n = |k: &str| t[k].as_u64().map(|x| x as usize).ok_or_else(|| format!("ต้องระบุ {k}"));
        ds.push(DocOp::Cell { table: n("docTable")?, row: n("row")?, col: n("col")?, text, replace: t["append"].as_bool() != Some(true) });
    }
    Ok(())
}

const TH_MONTHS_FULL: [&str; 13] = ["", "มกราคม", "กุมภาพันธ์", "มีนาคม", "เมษายน", "พฤษภาคม", "มิถุนายน", "กรกฎาคม", "สิงหาคม", "กันยายน", "ตุลาคม", "พฤศจิกายน", "ธันวาคม"];

/// แทน {key} / {key:fmt} / {@metaKey} ในข้อความ — fmt ของวันที่: d · m · month · yyyy (พ.ศ.) · short · long
///   ค่าว่างแทนด้วย fill (ค่าเริ่มต้น "........") เพื่อให้เส้นประของแบบฟอร์มยังอยู่
pub fn compose(t: &str, data: &Value, meta: &Value, fill: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { out.push_str(&rest[i..]); return out };
        let key = &rest[i + 1..i + j];
        // {key=value?ถ้าเลือก|ถ้าไม่เลือก} — ติ๊กตัวเลือกในข้อความ เช่น {mat=black?☑|☐} ลวดเหล็กดำ
        if let Some((cond, rhs)) = key.split_once('?') {
            let (k, want) = cond.split_once('=').unwrap_or((cond, "true"));
            let (yes, no) = rhs.split_once('|').unwrap_or((rhs, ""));
            let raw = if let Some(m) = k.strip_prefix('@') { &meta[m] } else { &data[k] };
            out.push_str(if selected(raw, want) { yes } else { no });
            rest = &rest[i + j + 1..];
            continue;
        }
        let (k, fmt) = key.split_once(':').unwrap_or((key, ""));
        let raw = if let Some(m) = k.strip_prefix('@') { sv(&meta[m]) } else { sv(&data[k]) };
        let date = || -> Option<(i64, usize, u32)> {
            let p: Vec<&str> = raw.get(..10)?.split('-').collect();
            Some((p.first()?.parse().ok()?, p.get(1)?.parse().ok()?, p.get(2)?.parse().ok()?))
        };
        let v = match fmt {
            "d" => date().map(|x| x.2.to_string()),
            "m" => date().map(|x| x.1.to_string()),
            "month" => date().filter(|x| (1..=12).contains(&x.1)).map(|x| TH_MONTHS_FULL[x.1].to_string()),
            "mon" => date().filter(|x| (1..=12).contains(&x.1)).map(|x| TH_MONTHS[x.1].to_string()),
            "yyyy" => date().map(|x| (x.0 + 543).to_string()),
            "short" => Some(th_date(&raw, false)),
            "long" => Some(th_date(&raw, true)),
            _ => Some(raw.clone()),
        }.unwrap_or_default();
        out.push_str(if v.trim().is_empty() { fill } else { &v });
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

/// meta: { refNo, formCode, formRev, preparedName, preparedPosition, submittedAt, steps: [{step, actorName, actorPosition, at}] }
pub fn plan(template: &Value, schema: &Value, data: &Value, meta: &Value) -> Result<Plan, String> {
    // ขั้นอนุมัติแบบแบน: {@reviewName} {@reviewPosition} {@reviewAt:short} {@approveName} … (ครั้งล่าสุดที่ไม่ใช่การส่งกลับ)
    let mut meta = meta.clone();
    for st in meta["steps"].as_array().cloned().unwrap_or_default() {
        if st["action"].as_str() == Some("return") { continue; }
        let step = sv(&st["step"]);
        if step.is_empty() { continue; }
        meta[format!("{step}Name")] = st["actorName"].clone();
        meta[format!("{step}Position")] = st["actorPosition"].clone();
        meta[format!("{step}At")] = st["at"].clone();
        meta[format!("{step}Signature")] = st["signature"].clone();
    }
    let meta = &meta;
    // ลายมือชื่อ: วางรูปอัตโนมัติตรงที่พิมพ์ชื่อผู้ลงนาม (step name · meta xxxName · ข้อความ {@xxxName})
    //   ผู้ลงนามที่พิมพ์ชื่อหลายที่ วางเฉพาะตำแหน่งสุดท้ายในแต่ละชีต (ช่องลงนามท้ายใบ) · "sign": true บังคับวาง / false ไม่วางที่รายการนั้น
    //   ระบุตำแหน่งเอง: {"step":"approve","sign":<ตำแหน่ง>} · {"meta":"preparedSignature", <ตำแหน่ง>} (ผู้ลงนามนั้นไม่วางอัตโนมัติ) · template "signatures": false ปิดการวางอัตโนมัติ
    let sig_of = |s: &str| decode_sig(meta[format!("{s}Signature")].as_str().unwrap_or(""));
    let auto = template["signatures"].as_bool() != Some(false);
    let map = template["map"].as_array().cloned().unwrap_or_default();
    let mut explicit: std::collections::HashSet<String> = Default::default();
    // (ลำดับรายการ, ผู้ลงนาม, ชีต, บังคับ, เป็นบรรทัด "( ชื่อ )")
    let mut cands: Vec<(usize, String, String, bool, bool)> = vec![];
    for (i, e) in map.iter().enumerate() {
        let sheet = sv(&e["sheet"]);
        let (force, off) = (e["sign"].as_bool() == Some(true), e["sign"].as_bool() == Some(false));
        if let Some(step) = e["step"].as_str() {
            if e["sign"].is_object() || e["sign"].is_string() { explicit.insert(step.to_string()); }
            else if !e["name"].is_null() && !off { cands.push((i, step.to_string(), sheet, force, false)); }
        } else if let Some(mk) = e["meta"].as_str() {
            if let Some(s) = mk.strip_suffix("Signature") { explicit.insert(s.to_string()); }
            else if let Some(s) = mk.strip_suffix("Name").filter(|s| !s.is_empty()) { if !off { cands.push((i, s.to_string(), sheet, force, false)); } }
        } else if e["field"].is_null() && e["table"].is_null() && !off {
            let t = e["text"].as_str().unwrap_or("");
            for (a, _, s) in name_slots(t) { cands.push((i, s, sheet.clone(), force, t[..a].trim_end().ends_with('('))); }
        }
    }
    let mut chosen: std::collections::HashSet<(usize, String)> = Default::default();
    if auto {
        for (i, s, sh, f, _) in &cands {
            if explicit.contains(s) { continue; }
            let group: Vec<_> = cands.iter().filter(|c| &c.1 == s && &c.2 == sh).collect();
            // ตำแหน่งสุดท้าย — ถ้าเป็นบรรทัด "( ชื่อ )" ที่ตามหลังบรรทัดลงชื่อของคนเดียวกัน (ห่างไม่เกิน 5 รายการ) ใช้บรรทัดลงชื่อแทน (ลายมือชื่อไม่ทับบรรทัดลงชื่อ)
            let last = group.last().map(|c| {
                let prev = group.iter().rev().nth(1);
                match prev { Some(p) if c.4 && !p.4 && p.0 + 5 >= c.0 => p.0, _ => c.0 }
            });
            let keep = if group.iter().any(|c| c.3) { *f } else { last == Some(*i) };
            if keep { chosen.insert((*i, s.clone())); }
        }
    }
    let (mut xsigs, mut dsigs): (Vec<XSig>, Vec<DSig>) = (vec![], vec![]);
    let kind = template["file"].as_str().unwrap_or("xlsx");
    if !matches!(kind, "xlsx" | "docx") { return Err("template.file ต้องเป็น xlsx หรือ docx".into()); }
    let (mut xs, mut ds) = (vec![], vec![]);
    // ล้างค่าเดิมในต้นฉบับก่อน: xlsx "clear": ["A10:H30", {"sheet":"x","range":"B5:C6"}] · docx "clear": [{"docTable":0,"from":5,"to":20,"cols":[1,2]}] · "keepTables": 1
    let mut clears: Vec<(String, String)> = vec![];
    if kind == "docx" {
        if let Some(n) = template["keepTables"].as_u64() { ds.push(DocOp::KeepFirstTables { count: n as usize }); }
    }
    for c in template["clear"].as_array().cloned().unwrap_or_default() {
        if kind == "xlsx" {
            let (sh, r) = match &c { Value::String(r) => (String::new(), r.clone()), o => (sv(&o["sheet"]), sv(&o["range"])) };
            clears.push((sh, r));
        } else {
            let n = |k: &str| c[k].as_u64().map(|x| x as usize).ok_or_else(|| format!("clear ต้องระบุ {k}"));
            ds.push(DocOp::ClearRows { table: n("docTable")?, from: n("from")?, to: n("to")?, cols: c["cols"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|x| x as usize)).collect()) });
        }
    }
    for (idx, e) in map.into_iter().enumerate() {
        if e["field"].is_null() && e["table"].is_null() && e["meta"].is_null() && e["step"].is_null() {
            // ข้อความประกอบ: {"cell":"A4","text":"ผู้ส่งสินค้า : {supplier}"}
            let Some(t) = e["text"].as_str() else { return Err("รายการใน template.map ต้องมี field / table / meta / step / text".into()) };
            let fill = e["fill"].as_str().unwrap_or("........");
            let txt = compose(t, data, meta, fill);
            let slots: Vec<(usize, usize, SigImg)> = name_slots(t).into_iter()
                .filter(|(_, _, s)| chosen.contains(&(idx, s.clone()))).filter_map(|(a, b, s)| sig_of(&s).map(|img| (a, b, img))).collect();
            if slots.is_empty() || txt.is_empty() { put(kind, &e, txt, &mut xs, &mut ds)?; continue; }
            if kind == "xlsx" {
                for (a, b, img) in slots {
                    if let Some((sheet, cell)) = xsig_at(&e, &e) {
                        xsigs.push(XSig { sheet, cell, text: txt.clone(), pre: compose(&t[..a], data, meta, fill), name: compose(&t[a..b], data, meta, fill), img, dx: 0.0, dy: 0.0 });
                    }
                }
                put(kind, &e, txt, &mut xs, &mut ds)?;
            } else {
                let (mut out, mut last) = (String::new(), 0);
                for (a, b, img) in slots {
                    out.push_str(&compose(&t[last..a], data, meta, fill));
                    out.push(sig_marker(dsigs.len()));
                    dsigs.push(DSig { img, name: compose(&t[a..b], data, meta, fill), dx: 0.0, dy: 0.0 });
                    last = a;
                }
                out.push_str(&compose(&t[last..], data, meta, fill));
                put(kind, &e, out, &mut xs, &mut ds)?;
            }
            continue;
        }
        if let Some(key) = e["field"].as_str() {
            let raw = &data[key];
            if let Some(opt) = e["option"].as_str() {
                if !selected(raw, opt) { continue; }
                if kind == "docx" && e["anchor"].is_string() {
                    ds.push(DocOp::Replace { anchor: e["anchor"].as_str().unwrap_or("").into(), find: e["find"].as_str().unwrap_or("☐").into(),
                        with: e["with"].as_str().unwrap_or("☑").into(), nth: e["nth"].as_u64().unwrap_or(0) as usize });
                } else {
                    put(kind, &e, e["text"].as_str().unwrap_or("✓").to_string(), &mut xs, &mut ds)?;
                }
                continue;
            }
            let txt = fmt_val(&e, raw, &field_type(schema, key));
            put(kind, &e, txt, &mut xs, &mut ds)?;
        } else if let Some(tk) = e["table"].as_str() {
            let rows = data[tk].as_array().cloned().unwrap_or_default();
            let max = e["maxRows"].as_u64().unwrap_or(rows.len() as u64) as usize;
            if rows.len() > max { return Err(format!("ตาราง {tk} มี {} แถว เกินที่แบบฟอร์มรองรับ ({max} แถว)", rows.len())); }
            if e["across"].as_bool() == Some(true) && kind == "xlsx" {
                // ตารางแนวนอน: แถวที่ i ของข้อมูล → คอลัมน์ startCol + i*colStep · rows: {คีย์: เลขแถว}
                let sc = e["startCol"].as_str().and_then(|c| parse_a1(&format!("{c}1"))).map(|x| x.0).ok_or("ตารางแนวนอนต้องระบุ startCol")?;
                let cs = e["colStep"].as_u64().unwrap_or(1) as u32;
                let rowsmap = e["rows"].as_object().cloned().unwrap_or_default();
                for (i, r) in rows.iter().enumerate() {
                    let col = col_name(sc + i as u32 * cs);
                    for (ck, target) in &rowsmap {
                        let rn = target.as_u64().or_else(|| target["row"].as_u64()).ok_or("rows ต้องเป็นเลขแถว")?;
                        let text = if ck == "#" { (i + 1).to_string() } else { fmt_val(target, &r[ck.as_str()], "") };
                        let mut t = serde_json::json!({ "cell": format!("{col}{rn}") });
                        if let Some(sh) = e["sheet"].as_str() { t["sheet"] = serde_json::json!(sh); }
                        put(kind, &t, text, &mut xs, &mut ds)?;
                    }
                }
                continue;
            }
            let start = e["startRow"].as_u64().ok_or("ตารางต้องระบุ startRow")? as usize;
            let step = e["rowStep"].as_u64().unwrap_or(1) as usize;
            let cols = e["cols"].as_object().cloned().unwrap_or_default();
            let ctypes: std::collections::HashMap<String, String> = schema["table_sections"].as_array().and_then(|a| a.iter().find(|t| t["key"] == tk))
                .and_then(|t| t["columns"].as_array()).map(|cs| cs.iter().map(|c| (sv(&c["key"]), sv(&c["type"]))).collect()).unwrap_or_default();
            for (i, r) in rows.iter().enumerate() {
                let rn = start + i * step;
                for (ck, target) in &cols {
                    let text = if ck == "#" { (i + 1).to_string() } else { fmt_val(target, &r[ck.as_str()], ctypes.get(ck).map(|s| s.as_str()).unwrap_or("")) };
                    if kind == "xlsx" {
                        let col = target.as_str().or_else(|| target["col"].as_str()).ok_or("คอลัมน์ตารางต้องเป็นตัวอักษร เช่น \"B\"")?;
                        put(kind, &Value::String(format!("{col}{rn}")), text, &mut xs, &mut ds).map(|_| ())?;
                        if let Some(sh) = e["sheet"].as_str() { if let Some(last) = xs.last_mut() { last.0 = sh.to_string(); } }
                    } else {
                        let c = target.as_u64().or_else(|| target["col"].as_u64()).ok_or("คอลัมน์ตาราง docx ต้องเป็นลำดับ เช่น 0")?;
                        put(kind, &serde_json::json!({ "docTable": e["docTable"], "row": rn, "col": c }), text, &mut xs, &mut ds)?;
                    }
                }
            }
        } else if let Some(mk) = e["meta"].as_str() {
            if let Some(s) = mk.strip_suffix("Signature") {
                if let Some(img) = sig_of(s) { put_sign(kind, &e, &e, img, &mut xsigs, &mut ds, &mut dsigs)?; }
                continue;
            }
            let raw = &meta[mk];
            let mut txt = fmt_val(&e, raw, if mk.ends_with("At") || mk.ends_with("Date") { "date" } else { "" });
            if let Some(s) = mk.strip_suffix("Name").filter(|s| !txt.is_empty() && chosen.contains(&(idx, s.to_string()))) {
                if let Some(img) = sig_of(s) {
                    if kind == "xlsx" {
                        if let Some((sheet, cell)) = xsig_at(&e, &e) { xsigs.push(XSig { sheet, cell, text: txt.clone(), pre: String::new(), name: txt.clone(), img, dx: 0.0, dy: 0.0 }); }
                    } else {
                        dsigs.push(DSig { img, name: txt.clone(), dx: 0.0, dy: 0.0 });
                        txt = format!("{}{txt}", sig_marker(dsigs.len() - 1));
                    }
                }
            }
            put(kind, &e, txt, &mut xs, &mut ds)?;
        } else if let Some(step) = e["step"].as_str() {
            // ขั้นล่าสุดที่ผ่านของ step นี้ (ส่งกลับแล้วส่งใหม่ ใช้ครั้งล่าสุด)
            let st = meta["steps"].as_array().and_then(|a| a.iter().rev().find(|x| x["step"] == step && x["action"].as_str().map(|a| a != "return").unwrap_or(true)).cloned());
            let Some(st) = st else { continue };
            for (k, src) in [("name", "actorName"), ("position", "actorPosition"), ("date", "at")] {
                if e[k].is_null() { continue; }
                let mut txt = if k == "date" { th_date(&sv(&st[src]), e["format"].as_str() == Some("long")) } else { sv(&st[src]) };
                let mut t = e[k].clone();
                if let (Some(sh), Some(c)) = (e["sheet"].as_str(), t.as_str().map(String::from)) { t = serde_json::json!({ "cell": c, "sheet": sh }); }
                if k == "name" && !txt.is_empty() && chosen.contains(&(idx, step.to_string())) {
                    if let Some(img) = sig_of(step) {
                        if kind == "xlsx" {
                            if let Some((sheet, cell)) = xsig_at(&t, &e) { xsigs.push(XSig { sheet, cell, text: txt.clone(), pre: String::new(), name: txt.clone(), img, dx: 0.0, dy: 0.0 }); }
                        } else {
                            dsigs.push(DSig { img, name: txt.clone(), dx: 0.0, dy: 0.0 });
                            txt = format!("{}{txt}", sig_marker(dsigs.len() - 1));
                        }
                    }
                }
                put(kind, &t, txt, &mut xs, &mut ds)?;
            }
            if e["sign"].is_object() || e["sign"].is_string() {
                if let Some(img) = sig_of(step) { put_sign(kind, &e["sign"], &e, img, &mut xsigs, &mut ds, &mut dsigs)?; }
            }
        } else {
            return Err("รายการใน template.map ต้องมี field / table / meta / step".into());
        }
    }
    Ok(if kind == "xlsx" { Plan::Xlsx(clears, xs, xsigs) } else { Plan::Docx(ds, dsigs) })
}

/// เติมค่าลงไฟล์ต้นฉบับตาม template
pub fn render(template: &Value, schema: &Value, data: &Value, meta: &Value, src: &[u8]) -> Result<Vec<u8>, String> {
    match plan(template, schema, data, meta)? {
        // รูปลายมือชื่อใส่ก่อนลบชีต (ชีตที่ถูกลบพาไปทั้ง drawing ของมัน · ชีตที่เก็บไว้รูปคงอยู่)
        Plan::Xlsx(c, w, s) => apply_xlsx_opts(&add_xlsx_sigs(&fill_xlsx_clear(src, &c, &w)?, &s)?, &xlsx_opts(template)),
        Plan::Docx(o, s) => fill_docx_sigs(src, &o, &s),
    }
}

// ---------- ตารางลงนามท้ายหัวเอกสาร QP/WI: ผู้จัดทำ | ผู้ทบทวน | ผู้อนุมัติ ----------
//   วางตอนอนุมัติ DCR: รูปลายมือชื่อ + ( ชื่อ ) เหนือบรรทัดตำแหน่ง · ตำแหน่งตามระบบ · วันที่ลงนาม (แทนเส้นประ)
//   QP: หัวช่อง → แถวว่าง (ที่เซ็น) → แถวตำแหน่ง → แถว "วันที่ ..../..../...." · WI: หัวช่อง → ช่องเดียว (ว่าง ว่าง ตำแหน่ง)

/// ผู้ลงนามหนึ่งช่องในตารางลงนามของเอกสาร (date = วันที่แสดงแล้ว เช่น 4/12/2569)
#[derive(Clone, Debug, Default)]
pub struct TableSigner { pub name: String, pub position: String, pub date: String, pub img: Option<SigImg> }
pub const SIGN_ROLES: [&str; 3] = ["ผู้จัดทำ", "ผู้ทบทวน", "ผู้อนุมัติ"];

/// ช่องในแถว (เริ่ม, จบ, คอลัมน์กริดแรก, คอลัมน์กริดถัดจากช่อง)
fn row_cells(tr: &str) -> Vec<(usize, usize, u32, u32)> {
    let pr_end = tr.find("<w:tc").unwrap_or(0);
    let mut g = tr[..pr_end].find("<w:gridBefore").and_then(|i| attr(&tr[i..], "w:val")).and_then(|v| v.parse().ok()).unwrap_or(0u32);
    let off = "<w:tbl>".len();
    children(&format!("<w:tbl>{tr}</w:tbl>"), "w:tc").into_iter().map(|(s, e)| {
        let (s, e) = (s - off, e - off);
        let c = &tr[s..e];
        let pe = c.find("</w:tcPr>").unwrap_or(0);
        let span = c[..pe].find("<w:gridSpan").and_then(|i| attr(&c[i..], "w:val")).and_then(|v| v.parse().ok()).unwrap_or(1u32).max(1);
        let out = (s, e, g, g + span);
        g += span;
        out
    }).collect()
}

/// แก้ช่องที่ครอบคอลัมน์กริด col ในแถว
fn edit_cell(tr: &str, col: u32, f: impl FnOnce(&str) -> String) -> String {
    match row_cells(tr).into_iter().find(|c| c.2 <= col && col < c.3) {
        Some((s, e, _, _)) => format!("{}{}{}", &tr[..s], f(&tr[s..e]), &tr[e..]),
        None => tr.to_string(),
    }
}

/// ย่อหน้าใหม่ใช้รูปแบบย่อหน้า/ตัวอักษรของย่อหน้าต้นแบบ
fn para_like(model: &str, text: &str) -> String {
    let mut ppr = next_elem(model, "w:pPr", 0).map(|(a, b, _)| model[a..b].to_string()).unwrap_or_default();
    // ย่อหน้าต้นแบบบางช่องมีระยะเยื้องติดลบ (เกินขอบช่อง) — ชื่อยาวจะล้นออกนอกตาราง: ตัดระยะเยื้องออก
    while let Some((a, b, _)) = next_elem(&ppr, "w:ind", 0) { ppr.replace_range(a..b, ""); }
    let rpr = next_elem(model, "w:r", 0).map(|(a, b, _)| first_rpr(&model[a..b])).unwrap_or_default();
    format!("<w:p>{ppr}{}</w:p>", run_xml(&rpr, text))
}

/// ลงชื่อในช่องตำแหน่ง: ( ชื่อ ) เหนือตำแหน่ง · ตำแหน่งตามระบบ · วันที่ใต้ตำแหน่ง (เมื่อไม่มีแถววันที่)
fn sign_cell(cell: &str, s: &TableSigner, marker: Option<char>, with_date: bool) -> String {
    let mut paras = vec![];
    let mut p = 0;
    while let Some((a, b, _)) = next_elem(cell, "w:p", p) { paras.push((a, b)); p = b; }
    let txt: Vec<String> = paras.iter().map(|&(a, b)| plain(&cell[a..b]).trim().to_string()).collect();
    let name_i = txt.iter().position(|t| t.starts_with('('));
    let date_i = txt.iter().position(|t| t.starts_with("วันที่"));
    let Some(pos_i) = txt.iter().enumerate().position(|(i, t)| !t.is_empty() && Some(i) != name_i && Some(i) != date_i) else { return cell.to_string() };
    let model = &cell[paras[pos_i].0..paras[pos_i].1];
    let name_p = para_like(model, &format!("( {}{} )", marker.map(String::from).unwrap_or_default(), s.name));
    let pos_p = if s.position.trim().is_empty() { model.to_string() } else { para_like(model, s.position.trim()) };
    let date_p = para_like(model, &format!("วันที่ {}", s.date));
    // ประกอบใหม่: ย่อหน้าเดิมทั้งหมด แทนที่/แทรกเฉพาะชื่อ ตำแหน่ง วันที่
    let name_at = name_i.or_else(|| (pos_i > 0 && txt[pos_i - 1].is_empty() && !cell[paras[pos_i - 1].0..paras[pos_i - 1].1].contains("<w:drawing")).then(|| pos_i - 1));
    let mut out = String::new();
    let mut last = 0;
    for (i, &(a, b)) in paras.iter().enumerate() {
        out.push_str(&cell[last..a]);
        last = b;
        if Some(i) == name_at { out.push_str(&name_p); continue; }
        if i == pos_i {
            if name_at.is_none() { out.push_str(&name_p); }
            out.push_str(&pos_p);
            if with_date && date_i.is_none() { out.push_str(&date_p); }
            continue;
        }
        if Some(i) == date_i && with_date { out.push_str(&date_p); continue; }
        out.push_str(&cell[a..b]);
    }
    out.push_str(&cell[last..]);
    out
}

/// ลบรูปลายมือชื่อที่ระบบเคยวางไว้ (ฉบับก่อนหน้าที่ลงนามแล้ว ถูกนำมาแก้เป็น Rev. ใหม่)
fn drop_old_sigs(t: &str) -> String {
    let mut t = t.to_string();
    while let Some(k) = t.find("name=\"isosig") {
        let Some(ds) = t[..k].rfind("<w:drawing") else { break };
        let Some(rs) = [t[..ds].rfind("<w:r>"), t[..ds].rfind("<w:r ")].into_iter().flatten().max() else { break };
        let Some(re) = t[k..].find("</w:r>").map(|o| k + o + "</w:r>".len()) else { break };
        t.replace_range(rs..re, "");
    }
    t
}

/// เติมตารางลงนามใน document.xml — None = ไม่พบตาราง ผู้จัดทำ/ผู้ทบทวน/ผู้อนุมัติ
fn fill_sign_table(xml: &str, signers: &[Option<TableSigner>; 3]) -> Option<(String, Vec<DSig>, bool)> {
    for (ts, te) in top_tables(xml) {
        let t = &xml[ts..te];
        let rows = children(t, "w:tr");
        let Some(hi) = rows.iter().position(|&(a, b)| { let p = plain(&t[a..b]); SIGN_ROLES.iter().all(|r| p.contains(r)) }) else { continue };
        let head = &t[rows[hi].0..rows[hi].1];
        let mut cols = [None; 3];
        for (a, b, g0, _) in row_cells(head) {
            let p = plain(&head[a..b]);
            for k in 0..3 { if cols[k].is_none() && p.contains(SIGN_ROLES[k]) { cols[k] = Some(g0); } }
        }
        let [Some(c0), Some(c1), Some(c2)] = cols else { continue };
        let cols = [c0, c1, c2];
        let mut rx: Vec<String> = rows.iter().map(|&(a, b)| drop_old_sigs(&t[a..b])).collect();
        let role_text = |r: &str| row_cells(r).iter().filter(|c| cols.iter().any(|&g| c.2 <= g && g < c.3)).map(|c| plain(&r[c.0..c.1])).collect::<String>();
        // แถววันที่ = ทุกช่องขึ้นต้นด้วย "วันที่" (QP) · WI ที่ลงนามแล้วมีวันที่อยู่ในช่องเดียวกับตำแหน่ง
        let date_ri = (hi + 1..rx.len()).find(|&i| role_text(&rx[i]).trim().starts_with("วันที่"));
        let Some(pos_ri) = (hi + 1..rx.len()).find(|&i| { let p = role_text(&rx[i]); !p.trim().is_empty() && Some(i) != date_ri }) else { continue };
        let mut sigs = vec![];
        for k in 0..3 {
            let Some(s) = &signers[k] else { continue };
            let marker = s.img.as_ref().map(|img| { sigs.push(DSig { img: img.clone(), name: s.name.clone(), dx: 0.0, dy: 0.0 }); sig_marker(sigs.len() - 1) });
            rx[pos_ri] = edit_cell(&rx[pos_ri], cols[k], |c| sign_cell(c, s, marker, date_ri.is_none()));
            if let Some(di) = date_ri { rx[di] = edit_cell(&rx[di], cols[k], |c| put_in_cell(c, &format!("วันที่ {}", s.date), true)); }
        }
        let mut nt = String::new();
        let mut last = 0;
        for (i, &(a, b)) in rows.iter().enumerate() { nt.push_str(&t[last..a]); nt.push_str(&rx[i]); last = b; }
        nt.push_str(&t[last..]);
        // ไม่มีแถวว่างให้เซ็นระหว่างหัวช่องกับแถวตำแหน่ง (WI) → เว้นที่เหนือชื่อ
        let room = pos_ri == hi + 1;
        return Some((format!("{}{}{}", &xml[..ts], nt, &xml[te..]), sigs, room));
    }
    None
}

/// ลงนามในตารางผู้จัดทำ/ผู้ทบทวน/ผู้อนุมัติ ของ docx — Ok(None) = ไม่ใช่ docx ที่มีตารางลงนาม (ใช้ไฟล์เดิม)
pub fn sign_doc_table(src: &[u8], signers: &[Option<TableSigner>; 3]) -> Result<Option<Vec<u8>>, String> {
    let mut entries = read_zip(src)?;
    let Some(e) = entries.iter().position(|(k, _)| k == "word/document.xml") else { return Ok(None) };
    let xml = String::from_utf8(entries[e].1.clone()).map_err(|_| "เอกสารไม่ใช่ UTF-8")?;
    let Some((xml, sigs, room)) = fill_sign_table(&xml, signers) else { return Ok(None) };
    let (xml, used) = embed_doc_sigs(&xml, &sigs, room);
    entries[e].1 = xml.into_bytes();
    attach_doc_sigs(&mut entries, &sigs, &used);
    write_zip(&entries).map(Some)
}

#[cfg(test)]
mod sign_table_tests {
    use super::*;
    /// ทดลองกับไฟล์จริง: SIGN_DOCX=in.docx SIGN_OUT=out.docx cargo test sign_real -- --ignored
    #[test]
    #[ignore]
    fn sign_real() {
        let src = std::fs::read(std::env::var("SIGN_DOCX").unwrap()).unwrap();
        let img = decode_sig(&sample_signature(1));
        let mk = |n: &str, p: &str, i: bool| Some(TableSigner { name: n.into(), position: p.into(), date: "4/12/2569".into(), img: if i { img.clone() } else { None } });
        let out = sign_doc_table(&src, &[mk("สมชาย ใจดี", "ผู้จัดการแผนกผลิต", true), mk("สมหญิง รักงาน", "", true), mk("ประยุทธ์ มั่นคง", "กรรมการผู้จัดการ", true)]).unwrap().expect("ไม่พบตารางลงนาม");
        // ลงนามซ้ำบนไฟล์ที่ลงนามแล้ว (Rev. ถัดไป) ต้องไม่ซ้อนรูป/ชื่อ
        let again = sign_doc_table(&out, &[mk("ก ข", "", true), None, mk("ค ง", "", false)]).unwrap().unwrap();
        let z = zip::ZipArchive::new(Cursor::new(again.clone())).unwrap();
        drop(z);
        std::fs::write(std::env::var("SIGN_OUT").unwrap(), &out).unwrap();
        std::fs::write(format!("{}.again.docx", std::env::var("SIGN_OUT").unwrap()), &again).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planner() {
        use serde_json::json;
        let schema = json!({ "header_fields": [{ "key": "d", "type": "date" }], "table_sections": [{ "key": "items", "columns": [{ "key": "name" }, { "key": "qty" }] }] });
        let tpl = json!({ "file": "xlsx", "map": [
            { "field": "d", "cell": "C3" },
            { "field": "lot", "cell": "F3", "prefix": "Lot " },
            { "field": "res", "option": "pass", "cell": "B9", "text": "☑ ผ่าน" },
            { "field": "res", "option": "fail", "cell": "D9", "text": "☑ ไม่ผ่าน" },
            { "table": "items", "startRow": 6, "maxRows": 2, "cols": { "#": "A", "name": "B", "qty": "C" } },
            { "meta": "refNo", "cell": "H1" },
            { "step": "approve", "name": "B20", "date": "D20" } ] });
        let data = json!({ "d": "2026-11-06", "lot": "W1", "res": "fail", "items": [{ "name": "ลวด", "qty": "2" }, { "name": "แผง", "qty": "" }] });
        let meta = json!({ "refNo": "FM-X-2569-0001", "steps": [{ "step": "approve", "action": "approve", "actorName": "หัวหน้า", "at": "2026-11-07T03:00:00Z" }] });
        let Plan::Xlsx(_, w, _) = plan(&tpl, &schema, &data, &meta).unwrap() else { panic!() };
        let get = |c: &str| w.iter().find(|x| x.1 == c).map(|x| x.2.clone());
        assert_eq!(get("C3").as_deref(), Some("6/11/2569"));
        assert_eq!(get("F3").as_deref(), Some("Lot W1"));
        assert_eq!(get("B9"), None);
        assert_eq!(get("D9").as_deref(), Some("☑ ไม่ผ่าน"));
        assert_eq!((get("A7").as_deref(), get("B7").as_deref(), get("C7")), (Some("2"), Some("แผง"), None));
        assert_eq!(get("H1").as_deref(), Some("FM-X-2569-0001"));
        let Plan::Xlsx(_, w3, _) = plan(&json!({"file":"xlsx","map":[{"cell":"A1","text":"สำเนา {cc}"},{"field":"cc","cell":"A2","prefix":"ถึง "}]}), &schema, &json!({"cc":["QC","PD"]}), &meta).unwrap() else { panic!() };
        assert_eq!((w3[0].2.as_str(), w3[1].2.as_str()), ("สำเนา QC, PD", "ถึง QC, PD"));
        assert_eq!((get("B20").as_deref(), get("D20").as_deref()), (Some("หัวหน้า"), Some("7/11/2569")));
        assert_eq!(compose("วันที่ {d:d} เดือน {d:month} ปี {d:yyyy} ผู้ส่ง {sup} เลขที่ {@refNo}", &data, &meta, "...."),
            "วันที่ 6 เดือน พฤศจิกายน ปี 2569 ผู้ส่ง .... เลขที่ FM-X-2569-0001");
        let Plan::Xlsx(_, w2, _) = plan(&json!({"file":"xlsx","map":[{"cell":"A1","text":"ผู้อนุมัติ {@approveName} {@approveAt:short}"}]}), &schema, &data, &meta).unwrap() else { panic!() };
        assert_eq!(w2[0].2, "ผู้อนุมัติ หัวหน้า 7/11/2569");
        assert_eq!(compose("{res=pass?☑|☐} ผ่าน {res=fail?☑|☐} ไม่ผ่าน", &data, &meta, ""), "☐ ผ่าน ☑ ไม่ผ่าน");
        let too_many = json!({ "items": [{}, {}, {}] });
        assert!(plan(&tpl, &schema, &too_many, &meta).is_err());
    }
    #[test]
    fn clearing() {
        let x = r#"<sheetData><row r="5"><c r="A5" s="1" t="s"><v>3</v></c><c r="B5" s="2"><v>9</v></c><c r="C5"><v>1</v></c></row></sheetData>"#;
        let y = clear_sheet(x, &["A5:B5".into()]).unwrap();
        assert_eq!(y, r#"<sheetData><row r="5"><c r="A5" s="1"/><c r="B5" s="2"/><c r="C5"><v>1</v></c></row></sheetData>"#);
        let p = |t: &str| format!(r#"<w:p><w:r><w:t>{t}</w:t></w:r></w:p>"#);
        let row = |a: &str, b: &str| format!("<w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr>", p(a), p(b));
        let doc = format!("<w:body><w:tbl>{}{}</w:tbl>{}<w:tbl>{}</w:tbl><w:sectPr/></w:body>", row("หัว", "หัว2"), row("ชื่อเก่า", "x"), p("ท้าย"), row("หน้า2", ""));
        let out = patch_document(&doc, &[DocOp::ClearRows { table: 0, from: 1, to: 1, cols: Some(vec![0]) }, DocOp::KeepFirstTables { count: 1 }]).unwrap();
        assert!(!out.contains("ชื่อเก่า") && out.contains(">x<") && out.contains("หัว2") && !out.contains("หน้า2") && out.contains("<w:sectPr/>"), "{out}");
    }
    #[test]
    fn sheets_and_textboxes() {
        let wb = r#"<workbook><bookViews><workbookView activeTab="2"/></bookViews><sheets><sheet name="A" sheetId="1" r:id="rId1"/><sheet name="B" sheetId="2" state="hidden" r:id="rId2"/><sheet name="C" sheetId="3" r:id="rId3"/></sheets></workbook>"#;
        let o = keep_sheets(wb, &["B".into()]);
        assert!(o.contains(r#"name="A" sheetId="1" r:id="rId1" state="hidden"/>"#), "{o}");
        assert!(o.contains(r#"name="B" sheetId="2" r:id="rId2"/>"#), "{o}");
        assert!(o.contains(r#"activeTab="1""#), "{o}");
        let d = r#"<xdr:wsDr><xdr:twoCellAnchor><xdr:from><xdr:col>9</xdr:col><xdr:row>2</xdr:row></xdr:from><xdr:sp><xdr:txBody>15 11 2568</xdr:txBody></xdr:sp></xdr:twoCellAnchor><xdr:twoCellAnchor><xdr:from><xdr:col>0</xdr:col><xdr:row>0</xdr:row></xdr:from><xdr:pic>logo</xdr:pic></xdr:twoCellAnchor></xdr:wsDr>"#;
        let all = drop_textboxes(d, &[]);
        assert!(!all.contains("2568") && all.contains("logo"));
        assert!(drop_textboxes(d, &[(1, 1, 3, 3)]).contains("2568"));
        assert!(!drop_textboxes(d, &[(10, 3, 12, 5)]).contains("2568"));
    }
    #[test]
    fn removes_sheets() {
        let wb = r#"<workbook><bookViews><workbookView activeTab="2"/></bookViews><sheets><sheet name="A" sheetId="1" r:id="rId1"/><sheet name="B" sheetId="2" r:id="rId2"/><sheet name="C" sheetId="3" r:id="rId3"/></sheets><definedNames><definedName name="_xlnm.Print_Area" localSheetId="0">A!$A$1:$B$2</definedName><definedName name="_xlnm.Print_Area" localSheetId="2">C!$A$1:$C$9</definedName></definedNames></workbook>"#;
        let rels = r#"<Relationships><Relationship Id="rId1" Type="x/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="x/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="x/worksheet" Target="worksheets/sheet3.xml"/><Relationship Id="rId9" Type="x/calcChain" Target="calcChain.xml"/></Relationships>"#;
        let ct = r#"<Types><Override PartName="/xl/worksheets/sheet1.xml"/><Override PartName="/xl/worksheets/sheet3.xml"/><Override PartName="/xl/calcChain.xml"/></Types>"#;
        let entries = vec![("xl/workbook.xml".into(), wb.as_bytes().to_vec()), ("xl/_rels/workbook.xml.rels".into(), rels.as_bytes().to_vec()),
            ("[Content_Types].xml".into(), ct.as_bytes().to_vec()), ("xl/worksheets/sheet1.xml".into(), b"1".to_vec()), ("xl/worksheets/sheet3.xml".into(), b"3".to_vec()),
            ("xl/worksheets/_rels/sheet1.xml.rels".into(), b"r".to_vec()), ("xl/calcChain.xml".into(), b"c".to_vec())];
        let out = remove_sheets(entries, &["C".into()]).unwrap();
        let back = read_zip(&out).unwrap();
        let get = |n: &str| back.iter().find(|(k, _)| k == n).map(|(_, b)| String::from_utf8_lossy(b).to_string());
        let w = get("xl/workbook.xml").unwrap();
        assert!(!w.contains(r#"name="A""#) && w.contains(r#"name="C""#) && w.contains(r#"localSheetId="0">C!"#) && !w.contains("A!$A") && w.contains(r#"activeTab="0""#), "{w}");
        assert!(get("xl/worksheets/sheet1.xml").is_none() && get("xl/worksheets/_rels/sheet1.xml.rels").is_none() && get("xl/calcChain.xml").is_none() && get("xl/worksheets/sheet3.xml").is_some());
        assert!(!get("[Content_Types].xml").unwrap().contains("sheet1") && !get("xl/_rels/workbook.xml.rels").unwrap().contains("rId1"));
    }
    #[test]
    fn para_and_across() {
        use serde_json::json;
        let doc = r#"<w:body><w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>วันที่ 1 พฤศจิกายน 2565</w:t></w:r></w:p></w:body>"#;
        let out = patch_document(doc, &[DocOp::Para { anchor: "วันที่".into(), nth: 0, text: "วันที่ 6 พฤศจิกายน 2569".into() }]).unwrap();
        assert!(out.contains("2569") && !out.contains("2565") && out.contains(r#"<w:jc w:val="right"/>"#) && out.contains("<w:b/>"), "{out}");
        let tpl = json!({ "file": "xlsx", "map": [{ "table": "days", "across": true, "startCol": "C", "rows": { "who": 18, "ok": { "row": 19, "values": { "y": "✓" } } } }] });
        let data = json!({ "days": [{ "who": "ก", "ok": "y" }, { "who": "ข", "ok": "" }] });
        let Plan::Xlsx(_, w, _) = plan(&tpl, &json!({}), &data, &json!({})).unwrap() else { panic!() };
        let get = |c: &str| w.iter().find(|x| x.1 == c).map(|x| x.2.clone());
        assert_eq!((get("C18").as_deref(), get("D18").as_deref(), get("C19").as_deref(), get("D19")), (Some("ก"), Some("ข"), Some("✓"), None));
    }
    #[test]
    fn a1() {
        assert_eq!(parse_a1("B5"), Some((2, 5)));
        assert_eq!(parse_a1("$AA$10"), Some((27, 10)));
        assert_eq!(parse_a1("5B"), None);
        assert_eq!(col_name(27), "AA");
        assert_eq!(col_name(1), "A");
    }
    #[test]
    fn sheet_patch_existing_missing_and_new_row() {
        let x = r#"<worksheet><sheetData><row r="2"><c r="A2" s="1" t="s"><v>0</v></c><c r="C2" s="2"/></row><row r="4" spans="1:3"/></sheetData></worksheet>"#;
        let y = patch_sheet(x, &[("C2".into(), "ลวด <4>".into()), ("B2".into(), "x".into()), ("A3".into(), "new".into()), ("B4".into(), "r4".into()), ("A1".into(), "top".into())]).unwrap();
        assert!(y.contains(r#"<c r="C2" s="2" t="inlineStr"><is><t xml:space="preserve">ลวด &lt;4&gt;</t></is></c>"#), "{y}");
        // B2 อยู่ระหว่าง A2 กับ C2
        let (a, b, c) = (y.find(r#"r="A2""#).unwrap(), y.find(r#"r="B2""#).unwrap(), y.find(r#"r="C2""#).unwrap());
        assert!(a < b && b < c);
        // แถวใหม่ 3 อยู่ระหว่าง 2 กับ 4 · แถว 1 อยู่ก่อน 2
        assert!(y.find(r#"<row r="1">"#).unwrap() < y.find(r#"<row r="2">"#).unwrap());
        assert!(y.find(r#"<row r="3">"#).unwrap() < y.find(r#"<row r="4""#).unwrap());
        assert!(y.contains(r#"<row r="4" spans="1:3"><c r="B4" t="inlineStr">"#), "{y}");
        // ทับเซลล์ข้อความเดิม (t="s") ได้ และสไตล์คงเดิม
        let z = patch_sheet(&y, &[("A2".into(), "แทน".into())]).unwrap();
        assert!(z.contains(r#"<c r="A2" s="1" t="inlineStr"><is><t xml:space="preserve">แทน</t></is></c>"#), "{z}");
    }
    #[test]
    fn doc_ops() {
        let p = |t: &str| format!(r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Angsana New"/></w:rPr><w:t>{t}</w:t></w:r></w:p>"#);
        let cell = |t: &str| format!("<w:tc>{}</w:tc>", p(t));
        let doc = format!("<w:body>{}<w:tbl><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>{}</w:body>",
            p("ชื่อ ......"), cell("หัว1"), cell("หัว2"), cell(""), cell(""), p("☐ ผ่าน   ☐ ไม่ผ่าน"));
        let out = patch_document(&doc, &[
            DocOp::Cell { table: 0, row: 1, col: 1, text: "ค่า".into(), replace: true },
            DocOp::Replace { anchor: "ไม่ผ่าน".into(), find: "☐".into(), with: "☑".into(), nth: 0 },
            DocOp::After { anchor: "ชื่อ".into(), text: "สมชาย".into(), nth: 0, trim_dots: true },
        ]).unwrap();
        assert!(out.contains("☐ ผ่าน   ☑ ไม่ผ่าน"), "{out}");
        let out2 = patch_document(&doc, &[DocOp::Replace { anchor: "ผ่าน".into(), find: "☐".into(), with: "☑".into(), nth: 0 }]).unwrap();
        assert!(out2.contains("☑ ผ่าน   ☐ ไม่ผ่าน"), "{out2}");
        let sym = r#"<w:p><w:r><w:sym w:font="Wingdings" w:char="F0A8"/></w:r><w:r><w:t>มี</w:t></w:r><w:r><w:sym w:font="Wingdings" w:char="F0A8"/></w:r><w:r><w:t>ไม่มี</w:t></w:r></w:p>"#;
        let o3 = patch_document(sym, &[DocOp::Replace { anchor: "ไม่มี".into(), find: "☐".into(), with: "☑".into(), nth: 0 }]).unwrap();
        assert_eq!(o3.matches("F0FE").count(), 1);
        assert!(o3.find("F0FE").unwrap() > o3.find("F0A8").unwrap(), "{o3}");
        assert!(out.contains("สมชาย") && !out.contains("......"), "{out}");
        let t = &out[out.find("<w:tbl>").unwrap()..];
        let second_row = &t[t.rfind("<w:tr>").unwrap()..];
        assert!(second_row.find("ค่า").unwrap() > second_row.find("</w:tc>").unwrap(), "{second_row}");
        assert!(patch_document(&doc, &[DocOp::Cell { table: 3, row: 0, col: 0, text: "x".into(), replace: true }]).is_err());
    }

    // ---------- ลายมือชื่อ ----------
    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> { write_zip(&files.iter().map(|(n, b)| (n.to_string(), b.as_bytes().to_vec())).collect::<Vec<_>>()).unwrap() }
    fn xlsx_pkg(sheet_extra: &str, with_drawing: bool) -> Vec<u8> {
        let ct = r#"<Types><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="x"/></Types>"#;
        let wb = r#"<workbook><sheets><sheet name="F" sheetId="1" r:id="rId1"/><sheet name="G" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
        let rels = r#"<Relationships><Relationship Id="rId1" Type="x/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="x/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#;
        let sheet = format!(r#"<worksheet xmlns:r="{NS_R}"><sheetFormatPr defaultRowHeight="20"/><cols><col min="1" max="3" width="10"/></cols><sheetData><row r="1"><c r="A1" s="1"/></row><row r="5" ht="30"><c r="B5" s="1"/></row></sheetData><mergeCells count="1"><mergeCell ref="B5:D5"/></mergeCells><pageMargins/>{sheet_extra}</worksheet>"#);
        let styles = r#"<styleSheet><fonts count="1"><font><sz val="16"/><name val="Angsana New"/></font></fonts><cellXfs count="2"><xf fontId="0"/><xf fontId="0"><alignment horizontal="center"/></xf></cellXfs></styleSheet>"#;
        let mut f: Vec<(&str, String)> = vec![("[Content_Types].xml", ct.into()), ("xl/workbook.xml", wb.into()), ("xl/_rels/workbook.xml.rels", rels.into()),
            ("xl/worksheets/sheet1.xml", sheet), ("xl/worksheets/sheet2.xml", "<worksheet><sheetData/></worksheet>".into()), ("xl/styles.xml", styles.into())];
        if with_drawing {
            f.push(("xl/worksheets/_rels/sheet1.xml.rels", format!(r#"<Relationships><Relationship Id="rId3" Type="{REL_DRAWING}" Target="../drawings/drawing1.xml"/></Relationships>"#)));
            f.push(("xl/drawings/drawing1.xml", format!(r#"<xdr:wsDr xmlns:xdr="{NS_XDR}" xmlns:a="{NS_A}"><xdr:twoCellAnchor><xdr:pic>logo</xdr:pic></xdr:twoCellAnchor></xdr:wsDr>"#)));
            f.push(("xl/drawings/_rels/drawing1.xml.rels", format!(r#"<Relationships><Relationship Id="rId1" Type="{REL_IMAGE}" Target="../media/image1.png"/></Relationships>"#)));
            f.push(("xl/media/image1.png", "logo".into()));
        }
        zip_of(&f.iter().map(|(a, b)| (*a, b.as_str())).collect::<Vec<_>>())
    }
    fn unzip(b: &[u8]) -> std::collections::HashMap<String, String> { read_zip(b).unwrap().into_iter().map(|(k, v)| (k, String::from_utf8_lossy(&v).to_string())).collect() }
    fn sig_meta(prep: bool, approve: bool) -> Value {
        serde_json::json!({ "preparedName": "สมศรี", "preparedSignature": if prep { sample_signature(0) } else { String::new() },
            "steps": [{ "step": "approve", "action": "approve", "actorName": "หัวหน้า", "at": "2026-11-07", "signature": if approve { sample_signature(1) } else { String::new() } },
                      { "step": "review", "action": "return", "actorName": "คนส่งกลับ", "at": "2026-11-06", "signature": sample_signature(2) }] })
    }

    #[test]
    fn sig_decode_and_size() {
        let s = decode_sig(&sample_signature(0)).unwrap();
        assert_eq!((s.w, s.h), (300, 100));
        let (cx, cy) = s.emu();
        assert!((cx as f64 / EMU_CM - 3.2).abs() < 0.01 && (cy as f64 / EMU_CM - 3.2 / 3.0).abs() < 0.01, "{cx} {cy}");
        assert!(decode_sig("").is_none() && decode_sig("data:image/png;base64,AAAA").is_none() && decode_sig("data:image/jpeg;base64,/9j/").is_none());
        assert_eq!(name_slots("ผู้ตรวจแบบ\n{@reviewName} {@reviewAt:short} {@approveName:x} {@preparedPosition} {@aName=1?y|n}").iter().map(|x| x.2.as_str()).collect::<Vec<_>>(), vec!["review", "approve"]);
    }

    #[test]
    fn sig_xlsx_new_drawing() {
        let tpl = serde_json::json!({ "file": "xlsx", "map": [{ "step": "approve", "name": "B5" }, { "cell": "A1", "text": "ผู้จัดทำ {@preparedName}" }], "sheets": ["F"] });
        let out = render(&tpl, &serde_json::json!({}), &serde_json::json!({}), &sig_meta(true, true), &xlsx_pkg("", false)).unwrap();
        let z = unzip(&out);
        let sheet = &z["xl/worksheets/sheet1.xml"];
        // <drawing> หลัง pageMargins ก่อนปิด worksheet · ข้อความ/ความสูงแถวคงเดิม
        assert!(sheet.contains(r#"<pageMargins/><drawing r:id="rId1"/></worksheet>"#), "{sheet}");
        assert!(sheet.contains(r#"<row r="5" ht="30">"#) && sheet.contains("หัวหน้า") && sheet.contains("ผู้จัดทำ สมศรี"));
        assert!(z["xl/worksheets/_rels/sheet1.xml.rels"].contains("../drawings/drawing1.xml"));
        let d = &z["xl/drawings/drawing1.xml"];
        assert_eq!(d.matches("<xdr:oneCellAnchor").count(), 2, "{d}");
        assert_eq!(z["xl/drawings/_rels/drawing1.xml.rels"].matches("../media/isosig").count(), 2);
        assert!(z.contains_key("xl/media/isosig1.png") && z.contains_key("xl/media/isosig2.png"));
        let ct = &z["[Content_Types].xml"];
        assert!(ct.contains(r#"Extension="png""#) && ct.contains(r#"PartName="/xl/drawings/drawing1.xml""#), "{ct}");
        // ชื่อผู้อนุมัติอยู่แถว 5 (B5:D5 กลาง) → รูปเริ่มเหนือแถว 5 (แถว 3-4 เริ่ม 0) และอยู่ในช่วงคอลัมน์ B-D
        let first = &d[d.find("<xdr:from>").unwrap()..];
        let num = |t: &str| -> u32 { let i = first.find(&format!("<xdr:{t}>")).unwrap() + t.len() + 6; first[i..].split('<').next().unwrap().parse().unwrap() };
        assert!(num("row") >= 2 && num("row") <= 4 && num("col") >= 1 && num("col") <= 3, "{first}");
        // ชีตที่ถูกลบไม่กระทบ
        assert!(!z.contains_key("xl/worksheets/sheet2.xml"));
    }

    #[test]
    fn sig_xlsx_existing_drawing() {
        let tpl = serde_json::json!({ "file": "xlsx", "map": [{ "meta": "preparedName", "cell": "B5" }], "dropTextboxes": true });
        let out = render(&tpl, &serde_json::json!({}), &serde_json::json!({}), &sig_meta(true, false), &xlsx_pkg(r#"<drawing r:id="rId3"/>"#, true)).unwrap();
        let z = unzip(&out);
        assert_eq!(z["xl/worksheets/sheet1.xml"].matches("<drawing ").count(), 1);
        assert!(!z.contains_key("xl/drawings/drawing2.xml") && !z["xl/worksheets/_rels/sheet1.xml.rels"].contains("drawing2"));
        let d = &z["xl/drawings/drawing1.xml"];
        assert!(d.contains("logo") && d.matches("<xdr:oneCellAnchor").count() == 1 && d.ends_with("</xdr:oneCellAnchor></xdr:wsDr>"), "{d}");
        let r = &z["xl/drawings/_rels/drawing1.xml.rels"];
        assert!(r.contains(r#"Id="rId1""#) && r.contains(r#"Id="rId2""#) && r.contains("../media/isosig1.png"), "{r}");
        assert!(z.contains_key("xl/media/image1.png"));
    }

    #[test]
    fn sig_rules() {
        let schema = serde_json::json!({});
        let sigs = |tpl: Value, meta: Value| -> Vec<(String, String)> {
            match plan(&tpl, &schema, &serde_json::json!({}), &meta).unwrap() { Plan::Xlsx(_, _, s) => s.into_iter().map(|x| (x.sheet, x.cell)).collect(), _ => panic!() }
        };
        let c = |a: &str| (String::new(), a.to_string());
        // ข้อความประกอบ: ผู้ลงนามแต่ละคนวางที่ตำแหน่งสุดท้าย (หัวใบ A2 ไม่วาง)
        let tpl = serde_json::json!({ "file": "xlsx", "map": [{ "cell": "A2", "text": "ผู้ขอ {@preparedName}" }, { "cell": "B9", "text": "ลงชื่อ {@preparedName}" },
            { "cell": "C9", "text": "ผู้อนุมัติ {@approveName} {@approveAt:short}" }, { "cell": "D9", "text": "ผู้ตรวจ {@reviewName}" }] });
        assert_eq!(sigs(tpl.clone(), sig_meta(true, true)), vec![c("B9"), c("C9")]); // review ถูกส่งกลับ → ไม่มี
        // ลายมือชื่อว่าง = ไม่วาง
        assert_eq!(sigs(tpl.clone(), sig_meta(false, false)), vec![]);
        let Plan::Xlsx(_, w, _) = plan(&tpl, &schema, &serde_json::json!({}), &sig_meta(true, true)).unwrap() else { panic!() };
        assert!(w.iter().any(|x| x.1 == "C9" && x.2 == "ผู้อนุมัติ หัวหน้า 7/11/2569"));
        // ปิดทั้งแบบฟอร์ม
        let mut off = tpl.clone(); off["signatures"] = serde_json::json!(false);
        assert_eq!(sigs(off, sig_meta(true, true)), vec![]);
        // sign:false ที่รายการ / sign:true บังคับ
        let t2 = serde_json::json!({ "file": "xlsx", "map": [{ "cell": "A2", "text": "{@preparedName}", "sign": true }, { "cell": "B9", "text": "{@preparedName}" },
            { "step": "approve", "name": "C9", "sign": false }] });
        assert_eq!(sigs(t2, sig_meta(true, true)), vec![c("A2")]);
        // ระบุตำแหน่งเอง: ไม่วางอัตโนมัติซ้ำ · meta preparedSignature ไม่พิมพ์ข้อความ data URL
        let t3 = serde_json::json!({ "file": "xlsx", "map": [{ "step": "approve", "name": "C9", "sign": { "cell": "C7", "sheet": "S" } }, { "cell": "B9", "text": "{@preparedName}" },
            { "meta": "preparedSignature", "cell": "B7" }] });
        assert_eq!(sigs(t3.clone(), sig_meta(true, true)), vec![("S".to_string(), "C7".to_string()), c("B7")]);
        let Plan::Xlsx(_, w, _) = plan(&t3, &schema, &serde_json::json!({}), &sig_meta(true, true)).unwrap() else { panic!() };
        assert!(!w.iter().any(|x| x.2.contains("data:")) && w.iter().any(|x| x.1 == "C9"));
        // บรรทัด "( ชื่อ )" ที่ตามหลังบรรทัดลงชื่อของคนเดียวกัน → วางที่บรรทัดลงชื่อ · "( ชื่อ )" อย่างเดียว → วางที่นั่น
        let t5 = serde_json::json!({ "file": "xlsx", "map": [{ "step": "approve", "name": "C8" }, { "cell": "C9", "text": "( {@approveName} )" }, { "cell": "B9", "text": "( {@preparedName} )" }] });
        assert_eq!(sigs(t5, sig_meta(true, true)), vec![c("C8"), c("B9")]);
        // ชีตของ step ใช้กับตำแหน่งชื่อ
        let t4 = serde_json::json!({ "file": "xlsx", "map": [{ "step": "approve", "name": "C9", "sheet": "S2" }] });
        assert_eq!(sigs(t4, sig_meta(true, true)), vec![("S2".to_string(), "C9".to_string())]);
    }

    #[test]
    fn sig_xlsx_avoids_text_above() {
        // ชื่อในบรรทัดหัวใบ A8 มีข้อความแถว 7 อยู่เหนือ → รูปไปอยู่ท้ายบรรทัดแถว 8 (ช่วงขวา) ไม่ทับแถว 7
        let tpl = serde_json::json!({ "file": "xlsx", "map": [{ "cell": "A7", "text": "ผู้ส่ง : บริษัทตัวอย่าง จำกัด" }, { "cell": "A8", "text": "ผู้รับ : {@preparedName}" }, { "cell": "I8", "text": "x" }] });
        let z = unzip(&render(&tpl, &serde_json::json!({}), &serde_json::json!({}), &sig_meta(true, true), &xlsx_pkg("", false)).unwrap());
        let d = &z["xl/drawings/drawing1.xml"];
        let num = |t: &str| -> u32 { let i = d.find(&format!("<xdr:{t}>")).unwrap() + t.len() + 6; d[i..].split('<').next().unwrap().parse().unwrap() };
        let off = |t: &str| -> f64 { let i = d.find(&format!("<xdr:{t}Off>")).unwrap() + t.len() + 9; d[i..].split('<').next().unwrap().parse::<f64>().unwrap() };
        // x ≥ ท้ายข้อความ "ผู้รับ : สมศรี" (≈ 94 px) · y ≥ ขอบบนแถว 8 − ครึ่งรูป (บรรทัดเดียวกับชื่อ ไม่ขึ้นไปบนแถว 7)
        let x = if num("col") == 0 { 0.0 } else { 70.0 * num("col").min(3) as f64 + 68.0 * num("col").saturating_sub(3) as f64 } + off("col") / 9525.0;
        let y = [0.0, 20.0, 40.0, 60.0, 80.0, 110.0, 130.0][num("row") as usize] + off("row") / 12700.0;
        assert!(x >= 90.0 && y >= 140.0, "{x} {y} {d}");
    }

    fn docx_pkg(body: &str) -> Vec<u8> {
        let doc = format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#);
        zip_of(&[("[Content_Types].xml", r#"<Types><Default Extension="xml" ContentType="application/xml"/></Types>"#), ("word/document.xml", &doc),
            ("word/_rels/document.xml.rels", r#"<Relationships><Relationship Id="rId1" Type="x/styles" Target="styles.xml"/></Relationships>"#)])
    }

    #[test]
    fn sig_docx_cell_and_after() {
        let p = |t: &str| format!(r#"<w:p><w:r><w:rPr><w:sz w:val="32"/></w:rPr><w:t>{t}</w:t></w:r></w:p>"#);
        let body = format!("{}<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>{}", p("ลงชื่อ ............ ผู้จัดทำ"), p("ผู้อนุมัติ"), p(""), p("ลงชื่อผู้ตรวจ"));
        let tpl = serde_json::json!({ "file": "docx", "map": [
            { "meta": "preparedName", "after": "ลงชื่อ", "trimDots": true },
            { "docTable": 0, "row": 0, "col": 1, "text": "( {@approveName} )" },
            { "step": "review", "name": { "after": "ลงชื่อผู้ตรวจ" } } ] });
        let mut meta = sig_meta(true, true);
        meta["steps"].as_array_mut().unwrap().push(serde_json::json!({ "step": "review", "action": "approve", "actorName": "ผู้ตรวจ ก", "at": "2026-11-08", "signature": sample_signature(3) }));
        let out = render(&tpl, &serde_json::json!({}), &serde_json::json!({}), &meta, &docx_pkg(&body)).unwrap();
        let z = unzip(&out);
        let d = &z["word/document.xml"];
        assert_eq!(d.matches("<wp:anchor ").count(), 3, "{d}");
        assert!(d.contains(&format!("xmlns:wp=\"{NS_WP}\"")) && d.contains(&format!("xmlns:r=\"{NS_R}\"")));
        assert!(!d.chars().any(|c| (0xE000..0xE100).contains(&(c as u32))), "ตัวกำกับต้องถูกแทนหมด");
        // ข้อความยังครบ · รูปอยู่หน้าชื่อในเซลล์ (หลัง "( ")
        let cell = &d[d.find("ผู้อนุมัติ").unwrap()..];
        let (a, n) = (cell.find("<wp:anchor").unwrap(), cell.find("หัวหน้า").unwrap());
        assert!(a < n && cell[..a].contains("( "), "{cell}");
        assert!(d.contains("สมศรี") && d.contains("ผู้ตรวจ ก") && d.contains("ผู้จัดทำ") && !d.contains("....."));
        // run หลังรูปคงรูปแบบตัวอักษรเดิม
        assert!(d.contains(r#"</w:drawing></w:r><w:r><w:rPr><w:sz w:val="32"/></w:rPr><w:t xml:space="preserve">หัวหน้า )"#), "{d}");
        let rels = &z["word/_rels/document.xml.rels"];
        assert_eq!(rels.matches("media/isosig").count(), 3);
        for i in 0..3 { assert!(rels.contains(&format!("Id=\"{}\"", doc_sig_rid(i))) && d.contains(&format!("r:embed=\"{}\"", doc_sig_rid(i)))); }
        assert!(z.contains_key("word/media/isosig1.png") && z["[Content_Types].xml"].contains(r#"Extension="png""#));
    }

    #[test]
    fn sig_docx_explicit_and_off() {
        let p = |t: &str| format!(r#"<w:p><w:r><w:t>{t}</w:t></w:r></w:p>"#);
        let body = format!("<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>{}", p("ช่องลงนาม"), p("(ลงชื่อ)"));
        let tpl = serde_json::json!({ "file": "docx", "map": [
            { "para": "(ลงชื่อ)", "text": "( {@approveName} )" },
            { "step": "approve", "sign": { "docTable": 0, "row": 0, "col": 0, "dy": -0.2 } } ] });
        let z = unzip(&render(&tpl, &serde_json::json!({}), &serde_json::json!({}), &sig_meta(true, true), &docx_pkg(&body)).unwrap());
        let d = &z["word/document.xml"];
        assert_eq!(d.matches("<wp:anchor ").count(), 1, "{d}");
        assert!(d.find("<wp:anchor").unwrap() < d.find("</w:tbl>").unwrap() && d.contains("ช่องลงนาม") && d.contains("( หัวหน้า )"), "{d}");
        // ปิด / ลายมือชื่อว่าง → ไม่มีรูป ไม่มีไฟล์ media
        let mut off = tpl.clone(); off["map"] = serde_json::json!([{ "para": "(ลงชื่อ)", "text": "( {@approveName} )" }]); off["signatures"] = serde_json::json!(false);
        let z = unzip(&render(&off, &serde_json::json!({}), &serde_json::json!({}), &sig_meta(true, true), &docx_pkg(&body)).unwrap());
        assert!(!z["word/document.xml"].contains("wp:anchor") && !z.keys().any(|k| k.contains("media")));
        let z = unzip(&render(&tpl, &serde_json::json!({}), &serde_json::json!({}), &sig_meta(true, false), &docx_pkg(&body)).unwrap());
        assert!(!z["word/document.xml"].contains("wp:anchor") && !z["[Content_Types].xml"].contains("png"));
    }
}

#[cfg(test)]
mod room_tests {
    #[test]
    fn room_above_first_line_in_cell() {
        let m = super::sig_marker(0);
        let mut x = format!(r#"<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="1"/></w:tcPr><w:p w14:paraId="1"><w:pPr><w:snapToGrid w:val="0"/><w:rPr><w:color w:val="000000"/></w:rPr></w:pPr><w:r><w:rPr/><w:t xml:space="preserve">     ( {m}ผู้ดูแล )</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#);
        let k = x.find(m).unwrap();
        super::make_room_above(&mut x, k);
        assert!(x.contains(r#"<w:snapToGrid w:val="0"/><w:spacing w:before="640"/><w:rPr>"#), "{x}");
        // มีข้อความก่อนหน้าในช่องเดียวกัน → ไม่เปลี่ยน
        let mut y = format!(r#"<w:tc><w:p><w:r><w:t>ลงชื่อ......</w:t></w:r></w:p><w:p><w:r><w:t>( {m}ก )</w:t></w:r></w:p></w:tc>"#);
        let y0 = y.clone(); let k = y.find(m).unwrap(); super::make_room_above(&mut y, k); assert_eq!(y, y0);
    }
}
