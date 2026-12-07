export const DEPTS = ['MR', 'DCC', 'SA', 'PU', 'HR', 'PD', 'QC', 'MN', 'WH']
export const DEPTNAME = {
  MR: 'QMR ฝ่ายบริหารคุณภาพ', DCC: 'DCC ควบคุมเอกสาร', SA: 'SALES ขายและการตลาด',
  PU: 'PU จัดซื้อ', HR: 'HR ทรัพยากรมนุษย์', PD: 'PD ผลิต', QC: 'QC ควบคุมคุณภาพ',
  MN: 'MN ซ่อมบำรุง', WH: 'WH คลังสินค้า',
}
/** แผนกจากระบบ (ตาราง departments) — แก้ DEPTS/DEPTNAME ในที่เดิม เพื่อให้ทุกหน้าที่ import ไว้เห็นแผนกใหม่ */
export function setDepts(items) {
  if (!Array.isArray(items) || !items.length) return
  DEPTS.splice(0, DEPTS.length, ...items.map((d) => d.code))
  for (const d of items) DEPTNAME[d.code] = d.name
}
export const TYPE_ORDER = [
  ['QM', 'คู่มือคุณภาพ (QM)'], ['QP', 'ระเบียบปฏิบัติ (QP)'],
  ['WI', 'วิธีปฏิบัติงาน (WI)'], ['FM', 'แบบฟอร์ม (FM)'],
]
export const fmtKB = (b) =>
  !b ? '' : b >= 1048576 ? (b / 1048576).toFixed(1) + ' MB' : Math.max(1, Math.round(b / 1024)) + ' KB'

export function fileExt(f) {
  return (f.ext || f.path?.split('.').pop() || '').toLowerCase()
}

/** ชนิดไฟล์ที่แก้ด้วยตัวแก้ไขบนเว็บ (ONLYOFFICE) ได้ — ตรงกับ EDIT_EXTS ใน api/src/editsession.rs */
export const OFFICE_EXTS = ['docx', 'doc', 'xlsx', 'xls', 'pptx', 'ppt', 'pdf']

export function fileKind(e) {
  if (['xls', 'xlsx'].includes(e)) return { t: 'Excel', c: 'FM', icon: 'file-spreadsheet', label: 'ตาราง Excel' }
  if (['doc', 'docx'].includes(e)) return { t: 'Word', c: 'QP', icon: 'book-open', label: 'เอกสาร Word' }
  if (e === 'pdf') return { t: 'PDF', c: 'WI', icon: 'file-text', label: 'ไฟล์ PDF' }
  if (['ppt', 'pptx'].includes(e)) return { t: 'PowerPoint', c: 'WI', icon: 'file-text', label: 'งานนำเสนอ PowerPoint' }
  if (['jpg', 'jpeg', 'png'].includes(e)) return { t: 'รูป', c: 'QM', icon: 'image', label: 'รูปภาพ' }
  return { t: e.toUpperCase(), c: '', icon: 'file-text', label: e.toUpperCase() }
}

export function matchesQuery(d, q) {
  if (!q) return true
  const n = q.toLowerCase()
  return d.code.toLowerCase().includes(n) || d.name.toLowerCase().includes(n)
}

export function sortByField(rows, key, asc) {
  return rows.slice().sort((a, b) => {
    const x = (a[key] || '') + '', y = (b[key] || '') + ''
    // เรียงตัวเลขตามค่า — v10.0 ต้องอยู่หลัง v4.0
    const dir = x.localeCompare(y, 'th', { numeric: true })
    return asc ? dir : -dir
  })
}

// ประเภทเอกสารหลัก + ประเภทที่ขึ้นทะเบียนเพิ่มจากหน้าเว็บ (เช่น SD)
export const TYPES = ['QM', 'QP', 'WI', 'FM']
export const TYPE_LABEL = { QM: 'คู่มือคุณภาพ', QP: 'ระเบียบปฏิบัติ', WI: 'วิธีปฏิบัติงาน', FM: 'แบบฟอร์ม', SD: 'เอกสารสนับสนุน' }
export const typesOf = (docs) => [...TYPES, ...[...new Set(docs.map((d) => d.type))].filter((t) => t && !TYPES.includes(t)).sort()]
export const typeLabel = (t) => TYPE_LABEL[t] || t
export const deptsOf = (docs) => [...DEPTS, ...[...new Set(docs.map((d) => d.dept))].filter((d) => d && !DEPTS.includes(d)).sort()]
export const deptLabel = (dp, docs = []) => DEPTNAME[dp] || docs.find((d) => d.dept === dp)?.deptName || dp

// แบบฟอร์มที่มีเมนูของระบบทำงานแทนแล้ว — ไม่ให้กรอกซ้ำใน "บันทึกแบบฟอร์ม" (เลือกแล้วพาไปเมนูนั้น)
// [แท็บในระบบ, ชื่อเมนู]
export const MODULE_FORMS = {
  'FM-MR-003': ['risk', 'ความเสี่ยงและโอกาส'],
  'FM-MR-004': ['kpi', 'วัตถุประสงค์คุณภาพ (KPI)'],
  'FM-MR-006': ['kpi', 'วัตถุประสงค์คุณภาพ (KPI)'],
  'FM-MR-007': ['mr', 'ทบทวนฝ่ายบริหาร'],
  'FM-MR-008': ['mr', 'ทบทวนฝ่ายบริหาร'],
  'FM-MR-009': ['mr', 'ทบทวนฝ่ายบริหาร'],
  'FM-MR-010': ['ia', 'ตรวจติดตามภายใน'],
  'FM-MR-011': ['ia', 'ตรวจติดตามภายใน'],
  'FM-MR-012': ['ia', 'ตรวจติดตามภายใน'],
  'FM-MR-013': ['ia', 'ตรวจติดตามภายใน'],
  'FM-MR-014': ['act', 'CAR / DAR / PAR'],
  'FM-MR-015': ['act', 'CAR / DAR / PAR'],
  'FM-QC-005': ['cal', 'เครื่องมือวัดและสอบเทียบ'],
  'FM-QC-006': ['cal', 'เครื่องมือวัดและสอบเทียบ'],
  'FM-QC-007': ['cal', 'เครื่องมือวัดและสอบเทียบ'],
  'FM-QC-008': ['cal', 'เครื่องมือวัดและสอบเทียบ'],
  'FM-PU-001': ['sup', 'ผู้ขายและการประเมิน'],
  'FM-PU-002': ['sup', 'ผู้ขายและการประเมิน'],
  'FM-PU-004': ['sup', 'ผู้ขายและการประเมิน'],
}
