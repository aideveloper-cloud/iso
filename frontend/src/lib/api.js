// เรียก Rust API (ผ่าน Vite proxy /api)
function authHeaders(extra = {}) {
  const headers = { ...extra }
  const t = localStorage.getItem('isoToken') || ''
  if (t) headers.Authorization = 'Bearer ' + t
  return headers
}

function noteUnauth() {
  localStorage.removeItem('isoToken')
  window.dispatchEvent(new Event('iso-unauth'))
}

async function send(url, opts = {}) {
  const headers = authHeaders(opts.headers || {})
  const r = await fetch(url, { ...opts, headers })
  if (r.status === 401) {
    noteUnauth()
    const body = await r.json().catch(() => ({ error: 'กรุณาเข้าสู่ระบบ' }))
    const err = new Error(body.error || 'กรุณาเข้าสู่ระบบ')
    err.status = 401
    throw err
  }
  return r
}

async function postJson(url, payload, method = 'POST') {
  const r = await fetch(url, {
    method,
    headers: authHeaders({ 'Content-Type': 'application/json' }),
    body: JSON.stringify(payload ?? {}),
  })
  if (r.status === 401) noteUnauth()
  const body = await r.json().catch(() => ({}))
  return { ok: r.ok, status: r.status, body }
}

export const api = {
  docs: () => send('/api/docs').then((r) => r.json()),
  overview: () => send('/api/overview').then((r) => r.json()),
  overviewContent: (path, v) =>
    send(`/api/overview/content?path=${encodeURIComponent(path)}${v ? '&v=' + v : ''}`).then((r) => r.json()),
  overviewHistory: (path) => send(`/api/overview/history?path=${encodeURIComponent(path)}`).then((r) => r.json()),
  overviewLatest: () => send('/api/overview/latest').then((r) => r.json()),
  overviewSave: (payload) => postJson('/api/overview/save', payload),
  overviewAdd: (payload) => postJson('/api/overview/add', payload),
  overviewRemove: (path) => postJson('/api/overview/remove', { path }),
  overviewRename: (path, x) => postJson('/api/overview/rename', { path, ...x }),
  docPlans: () => send('/api/doc-plans').then((r) => r.json()),
  docPlanAdd: (p) => postJson('/api/doc-plans', p),
  docPlanRemove: (id) => postJson(`/api/doc-plans/${id}`, {}, 'DELETE'),
  links: () => send('/api/links').then((r) => r.json()),
  linksSave: (items) => postJson('/api/links', { items }, 'PUT'),
  store: () => send('/api/store').then((r) => r.json()),
  storeAdd: (payload) => postJson('/api/store', payload),
  storeRename: (id, name) => postJson(`/api/store/${id}`, { name }, 'PUT'),
  storeRemove: (id) => postJson(`/api/store/${id}`, {}, 'DELETE'),
  versions: (code) => send(`/api/docs/${encodeURIComponent(code)}/versions`).then((r) => r.json()),
  content: (code, v) =>
    send(`/api/docs/${encodeURIComponent(code)}/content${v ? '?v=' + v : ''}`).then((r) => r.json()),
  // คำขอเปลี่ยนแปลงเอกสาร (DCR) — เอกสารในทะเบียนแก้ได้ผ่านขั้นอนุมัติเท่านั้น
  docChanges: (code) => send(`/api/docs/${encodeURIComponent(code)}/changes`).then((r) => r.json()),
  changeCreate: (code, payload) => postJson(`/api/docs/${encodeURIComponent(code)}/changes`, payload),
  changes: () => send('/api/changes').then((r) => r.json()),
  change: (id) => send(`/api/changes/${id}`).then((r) => r.json()),
  changeContent: (id) => send(`/api/changes/${id}/content`).then((r) => r.json()),
  changeAct: (id, action, comment, pin) => postJson(`/api/changes/${id}/act`, { action, comment, pin }),
  changeResubmit: (id, payload) => postJson(`/api/changes/${id}/resubmit`, payload),
  changeCancel: (id, reason) => postJson(`/api/changes/${id}/cancel`, { reason }),
  // รอบแก้ไขเอกสารบนเว็บ (ONLYOFFICE) — ดู editsession.rs
  editMine: (code) => send(`/api/docs/${encodeURIComponent(code)}/edit`).then((r) => r.json()),
  editStart: (code, changeId) => postJson(`/api/docs/${encodeURIComponent(code)}/edit`, { changeId: changeId || null }),
  editStatus: (id) => send(`/api/edit/${id}`).then((r) => r.json()),
  editCancel: (id) => postJson(`/api/edit/${id}/cancel`, {}),
  editCommit: (id, note) => postJson(`/api/edit/${id}/commit`, { note }),
  ovEditMine: (path) => send(`/api/overview/edit?path=${encodeURIComponent(path)}`).then((r) => r.json()),
  ovEditStart: (path) => postJson('/api/overview/edit', { path }),
  // ควบคุมฉบับ / สำเนาเอกสาร (7.5.3.2) — ดู revcontrol.rs
  revControl: () => send('/api/revcontrol').then((r) => r.json()),
  copies: (q) => send('/api/copies?' + new URLSearchParams(q || {})).then((r) => r.json()),
  copyIssue: (code, payload) => postJson(`/api/docs/${encodeURIComponent(code)}/copies`, payload),
  copyClose: (id, result, note) => postJson(`/api/copies/${id}/close`, { result, note }),
  // ผู้ช่วย AI (OpenAI ฝั่งเซิร์ฟเวอร์) — เสนอแนะ ผู้ใช้เลือกทำตาม/ไม่ทำตามเอง · ดู aiassist.rs
  aiStatus: () => send('/api/ai/status').then((r) => r.json()),
  aiChat: (chatId, message) => postJson('/api/ai/chat', { chatId, message }),
  aiChats: () => send('/api/ai/chats').then((r) => r.json()),
  aiChatGet: (id) => send(`/api/ai/chats/${id}`).then((r) => r.json()),
  aiChatDelete: (id) => postJson(`/api/ai/chats/${id}`, {}, 'DELETE'),
  aiAction: (id) => send(`/api/ai/actions/${id}`).then((r) => r.json()),
  aiActions: () => send('/api/ai/actions').then((r) => r.json()),
  connections: () => send('/api/connections').then((r) => r.json()),
  connectionRevoke: (clientId) => postJson('/api/connections/revoke', { clientId }),
  aiActionConfirm: (id) => postJson(`/api/ai/actions/${id}/confirm`, {}),
  aiActionCancel: (id) => postJson(`/api/ai/actions/${id}/cancel`, {}),
  aiIndex: () => send('/api/ai/index').then((r) => r.json()),
  aiIndexNow: () => postJson('/api/ai/index', {}),
  aiLatest: (kind, subject) => send('/api/ai/reviews?' + new URLSearchParams({ kind, subject })).then((r) => r.json()),
  aiReviewDoc: (code) => postJson(`/api/ai/docs/${encodeURIComponent(code)}/review`, {}),
  aiReviewChange: (id) => postJson(`/api/ai/changes/${id}/review`, {}),
  aiDecide: (id, decision) => postJson(`/api/ai/suggestions/${id}/decide`, { decision }),
  aiApply: (reviewId, ids) => postJson(`/api/ai/reviews/${reviewId}/apply`, { ids }),
  verify: (token) => fetch('/api/public/verify/' + encodeURIComponent(token)).then(async (r) => ({ ok: r.ok, body: await r.json().catch(() => ({})) })),
  docRegister: (payload) => postJson('/api/docs/register', payload),
  docDelete: (code, reason, pin) => postJson(`/api/docs/${encodeURIComponent(code)}/delete`, { reason, pin }),
  docVersionDelete: (code, v, reason, pin) => postJson(`/api/docs/${encodeURIComponent(code)}/versions/${v}/delete`, { reason, pin }),
  docVersionAmend: (code, v, payload) => postJson(`/api/docs/${encodeURIComponent(code)}/versions/${v}/amend`, payload),
  docUnregister: (code, reason, pin) => postJson(`/api/docs/${encodeURIComponent(code)}/unregister`, { reason, pin }),
  docObsolete: (code, reason, pin) => postJson(`/api/docs/${encodeURIComponent(code)}/obsolete`, { reason, pin }),
  docReinstate: (code, reason, pin) => postJson(`/api/docs/${encodeURIComponent(code)}/reinstate`, { reason, pin }),
  actions: () => send('/api/actions').then((r) => r.json()),
  readiness: () => send('/api/readiness').then((r) => r.json()),
  readinessRuns: () => send('/api/readiness/runs').then((r) => r.json()),
  readinessSave: () => postJson('/api/readiness/runs', {}),
  // ทบทวนฝ่ายบริหาร (9.3)
  mrList: () => send('/api/mr').then((r) => r.json()),
  mrCreate: (fields) => postJson('/api/mr', fields),
  mrGet: (id) => send(`/api/mr/${id}`).then((r) => r.json()),
  mrUpdate: (id, version, fields) => postJson(`/api/mr/${id}`, { version, fields }, 'PUT'),
  mrInput: (id, version, input) => postJson(`/api/mr/${id}/input`, { version, input }, 'PUT'),
  mrSync: (id, version) => postJson(`/api/mr/${id}/sync`, { version }),
  mrAct: (id, version, action, comment, pin) => postJson(`/api/mr/${id}/act`, { version, action, comment, pin }),
  mrRevise: (id, version, reason) => postJson(`/api/mr/${id}/revision`, { version, reason }),
  mrActionCreate: (id, version, fields) => postJson(`/api/mr/${id}/actions`, { version, fields }),
  mrActionUpdate: (aid, version, fields) => postJson(`/api/mr/actions/${aid}`, { version, fields }, 'PUT'),
  mrExport: (id) => send(`/api/mr/${id}/export`).then((r) => r.json()),
  actionCreate: (payload) => postJson('/api/actions', payload),
  action: (id) => send(`/api/actions/${id}`).then((r) => r.json()),
  actionUpdate: (id, version, fields) => postJson(`/api/actions/${id}`, { version, fields }, 'PUT'),
  actionAct: (id, version, action, comment, pin, effective) => postJson(`/api/actions/${id}/act`, { version, action, comment, pin, effective }),
  // Training matrix (7.2)
  trainingMatrix: (dept) => send('/api/training/matrix' + (dept ? '?dept=' + dept : '')).then((r) => r.json()),
  trainingHistory: (code) => send(`/api/training/history/${encodeURIComponent(code)}`).then((r) => r.json()),
  trainingReqCreate: (f) => postJson('/api/training/reqs', f),
  trainingReqUpdate: (id, f) => postJson(`/api/training/reqs/${id}`, f, 'PUT'),
  trainingRecord: (payload) => postJson('/api/training/records', payload),
  // การแจกจ่ายและรับทราบเอกสาร (7.5.3)
  acksMine: () => send('/api/acks/mine').then((r) => r.json()),
  acksOverview: (status) => send('/api/acks' + (status ? '?status=' + status : '')).then((r) => r.json()),
  acksBulk: (codes) => postJson('/api/acks/bulk', { codes }),
  ackSign: (id, pin, comment) => postJson(`/api/acks/${id}/ack`, { pin, comment }),
  docAcks: (code) => send(`/api/docs/${encodeURIComponent(code)}/acks`).then((r) => r.json()),
  docDistribution: (code, targets) => postJson(`/api/docs/${encodeURIComponent(code)}/distribution`, { targets }, 'PUT'),
  docAckRequest: (code) => postJson(`/api/docs/${encodeURIComponent(code)}/acks/request`, {}),
  // ตรวจติดตามภายใน (9.2)
  iaList: (year) => send('/api/ia' + (year ? '?year=' + year : '')).then((r) => r.json()),
  iaCreate: (fields) => postJson('/api/ia', fields),
  iaGet: (id) => send(`/api/ia/${id}`).then((r) => r.json()),
  iaUpdate: (id, version, fields) => postJson(`/api/ia/${id}`, { version, fields }, 'PUT'),
  iaAct: (id, version, action, comment, pin) => postJson(`/api/ia/${id}/act`, { version, action, comment, pin }),
  iaItem: (id, item) => postJson(`/api/ia/${id}/items`, item),
  iaRaiseCar: (id, iid, payload) => postJson(`/api/ia/${id}/items/${iid}/car`, payload || {}),
  iaSetAuditor: (code, qualified) => postJson('/api/ia/auditors', { code, qualified }),
  // วัตถุประสงค์คุณภาพ / KPI (6.2, 9.1)
  kpiList: () => send('/api/kpi').then((r) => r.json()),
  kpiCreate: (fields) => postJson('/api/kpi', fields),
  kpiUpdate: (id, version, fields) => postJson(`/api/kpi/${id}`, { version, fields }, 'PUT'),
  kpiRetire: (id, version, reason) => postJson(`/api/kpi/${id}/retire`, { version, reason }),
  kpiRecord: (id, payload) => postJson(`/api/kpi/${id}/results`, payload),
  kpiCar: (id, period) => postJson(`/api/kpi/${id}/car`, { period }),
  // ทะเบียนความเสี่ยงและโอกาส (6.1)
  risks: () => send('/api/risks').then((r) => r.json()),
  risk: (id) => send(`/api/risks/${id}`).then((r) => r.json()),
  riskCreate: (fields) => postJson('/api/risks', fields),
  riskUpdate: (id, version, fields) => postJson(`/api/risks/${id}`, { version, fields }, 'PUT'),
  riskReview: (id, payload) => postJson(`/api/risks/${id}/review`, payload),
  riskAct: (id, version, action, reason) => postJson(`/api/risks/${id}/act`, { version, action, reason }),
  riskPar: (id) => postJson(`/api/risks/${id}/par`, {}),
  // เครื่องมือวัดและการสอบเทียบ (7.1.5)
  equipmentList: () => send('/api/equipment').then((r) => r.json()),
  equipment: (id) => send(`/api/equipment/${id}`).then((r) => r.json()),
  equipmentCreate: (payload) => postJson('/api/equipment', payload),
  equipmentUpdate: (id, version, fields) => postJson(`/api/equipment/${id}`, { version, fields }, 'PUT'),
  equipmentCalibrate: (id, payload) => postJson(`/api/equipment/${id}/calibrations`, payload),
  equipmentImpact: (id, cid, payload) => postJson(`/api/equipment/${id}/calibrations/${cid}/impact`, payload),
  equipmentCar: (id, cid) => postJson(`/api/equipment/${id}/calibrations/${cid}/car`, {}),
  equipmentAct: (id, version, action, reason) => postJson(`/api/equipment/${id}/act`, { version, action, reason }),
  // ผู้ขายและการประเมิน (8.4)
  suppliers: () => send('/api/suppliers').then((r) => r.json()),
  supplier: (id) => send(`/api/suppliers/${id}`).then((r) => r.json()),
  supplierCreate: (payload) => postJson('/api/suppliers', payload),
  supplierUpdate: (id, version, fields) => postJson(`/api/suppliers/${id}`, { version, fields }, 'PUT'),
  supplierEvaluate: (id, payload) => postJson(`/api/suppliers/${id}/evaluations`, payload),
  supplierCar: (id, vid) => postJson(`/api/suppliers/${id}/evaluations/${vid}/car`, {}),
  supplierStatus: (id, version, status, reason) => postJson(`/api/suppliers/${id}/status`, { version, status, reason }),
  // งานของฉัน / การแจ้งเตือน
  notify: () => send('/api/notify').then((r) => r.json()),
  notifySeen: () => postJson('/api/notify/seen', {}),
  notifySettings: (email, emailOn) => postJson('/api/notify/settings', { email, emailOn }, 'PUT'),
  notifyTest: () => postJson('/api/notify/test', {}),
  auditLog: (q) => send('/api/audit-log?' + new URLSearchParams(q || {})).then((r) => r.json()),
  login: (empCode, pin) => postJson('/api/auth/login', { empCode, pin }),
  logout: () => postJson('/api/auth/logout', {}),
  me: () => send('/api/auth/me').then((r) => r.json()),
  changePin: (oldPin, newPin) => postJson('/api/auth/pin', { old: oldPin, new: newPin }),
  changeName: (name, pin) => postJson('/api/auth/name', { name, pin }),
  departments: () => send('/api/departments').then((r) => r.json()),
  productionAccess: () => send('/api/production-sheet/access').then((r) => r.json()),
  productionAccessSave: (depts, users) => postJson('/api/production-sheet/access', { depts, users }, 'PUT'),
  productionSheet: (refresh) => send('/api/production-sheet' + (refresh ? '?refresh=1' : '')).then((r) => r.json()),
  departmentSave: (code, name) => postJson('/api/departments', { code, name }),
  signatureGet: () => send('/api/auth/signature').then(async (r) => ({ ok: r.ok, body: await r.json().catch(() => ({})) })),
  empSignatureGet: (code) => send(`/api/employees/${encodeURIComponent(code)}/signature`).then(async (r) => ({ ok: r.ok, body: await r.json().catch(() => ({})) })),
  empSignatureSave: (code, image, pin) => postJson(`/api/employees/${encodeURIComponent(code)}/signature`, { image, pin }, 'PUT'),
  signatureSave: (image, pin) => postJson('/api/auth/signature', { image, pin }, 'PUT'),
  // ลายเซ็นที่เลือกใช้ได้ (ผู้ดูแล/ผู้อนุมัติ = ทุกคนที่มีลายเซ็น · ทั่วไป = ของตนเอง) และขอรูปเพื่อใส่เอกสาร (บันทึก audit)
  signatures: () => send('/api/signatures').then((r) => r.json()),
  signatureUse: (code, pin, target) => postJson('/api/signatures/use', { code, pin, target }),
  signatureUpload: (b) => postJson('/api/signatures/upload', b),
  signaturePendingDelete: (code, pin) => postJson('/api/signatures/pending/delete', { code, pin }),
  employees: (q, dept, all) => {
    const p = new URLSearchParams()
    if (q) p.set('q', q)
    if (dept) p.set('dept', dept)
    if (all) p.set('all', '1')
    return send('/api/employees?' + p.toString()).then((r) => r.json())
  },
  employeeSave: (payload) => postJson('/api/employees', payload),
  employeeDocScope: (code, scope) => postJson(`/api/employees/${encodeURIComponent(code)}/doc-scope`, { scope }, 'PUT'),
  schemas: () => send('/api/forms/schemas').then((r) => r.json()),
  schema: (code) => send(`/api/forms/schemas/${encodeURIComponent(code)}`).then((r) => r.json()),
  schemaSave: (payload) => postJson('/api/forms/schemas', payload),
  formRecords: (q) => send('/api/forms/records?' + new URLSearchParams(q || {})).then((r) => r.json()),
  formLookup: (sources) => send(`/api/forms/lookup?sources=${encodeURIComponent(sources.join(','))}`).then((r) => r.json()),
  formLists: () => send('/api/forms/lists').then((r) => r.json()),
  formListSave: (key, payload) => postJson(`/api/forms/lists/${encodeURIComponent(key)}`, payload, 'PUT'),
  formCreate: (formCode) => postJson('/api/forms/records', { formCode }),
  formGet: (id) => send(`/api/forms/records/${id}?origin=${encodeURIComponent(location.origin)}`).then((r) => r.json()),
  formSave: (id, data) => postJson(`/api/forms/records/${id}`, { data }, 'PUT'),
  formSubmit: (id, signAs, pin) => postJson(`/api/forms/records/${id}/submit`, signAs ? { signAs, pin } : {}),
  formAct: (id, action, comment, pin, signAs) => postJson(`/api/forms/records/${id}/act`, { action, comment, pin, signAs: signAs || undefined }),
  formDiscard: (id) => postJson(`/api/forms/records/${id}`, {}, 'DELETE'),
  formDelete: (id, reason) => postJson(`/api/forms/records/${id}/delete`, { reason }),
  formCancel: (id, reason) => postJson(`/api/forms/records/${id}/cancel`, { reason }),
  formAmend: (id, reason) => postJson(`/api/forms/records/${id}/amend`, { reason }),
  formUpgrade: (id) => postJson(`/api/forms/records/${id}/upgrade`, {}),
  formPending: () => send('/api/forms/pending').then((r) => r.json()),
  formStats: () => send('/api/forms/stats').then((r) => r.json()),
  formTraining: (q) => send('/api/forms/training?' + new URLSearchParams({ q: q || '' })).then((r) => r.json()),
  formPlaces: (form) => send('/api/forms/places?form=' + encodeURIComponent(form || '')).then((r) => r.json()),
  formPrevious: (form) => send('/api/forms/previous?form=' + encodeURIComponent(form || '')).then((r) => r.json()),
  formFile: (id, filename, data) => postJson(`/api/forms/records/${id}/files`, { filename, data }),
  formBrowse: (form, q) => send('/api/forms/browse?' + new URLSearchParams(form ? { form, q: q || '' } : {})).then((r) => r.json()),
  formImport: (formCode, filename, data) => postJson('/api/forms/import', { formCode, filename, data }),
  formFileBlob: async (fid) => { const r = await send(`/api/forms/files/${fid}`); if (!r.ok) throw new Error('HTTP ' + r.status); return r.blob() },
  formFilePdf: async (fid) => { const r = await send(`/api/forms/files/${fid}/pdf`); if (!r.ok) { const j = await r.json().catch(() => ({})); throw new Error(j.error || 'HTTP ' + r.status) } return r.blob() },
  formPrint: async (id) => {
    const r = await send(`/api/forms/records/${id}/print?origin=${encodeURIComponent(location.origin)}`)
    return r.text()
  },
  // ตรวจสอบคุณภาพ QC — ดู api/src/qc.rs
  qcMeta: () => send('/api/qc/meta').then((r) => r.json()),
  qcSummary: () => send('/api/qc/summary').then((r) => r.json()),
  qcList: () => send('/api/qc/inspections').then((r) => r.json()),
  qcGet: (id) => send(`/api/qc/inspections/${id}`).then((r) => r.json()),
  qcCreate: (payload) => postJson('/api/qc/inspections', payload),
  qcSave: (id, payload) => postJson(`/api/qc/inspections/${id}`, payload, 'PUT'),
  qcSubmit: (id, version) => postJson(`/api/qc/inspections/${id}/submit`, { version }),
  qcReview: (id, version, action, comment) => postJson(`/api/qc/inspections/${id}/review`, { version, action, comment }),
  qcCancel: (id, version, reason) => postJson(`/api/qc/inspections/${id}/cancel`, { version, reason }),
  qcRetest: (id) => postJson(`/api/qc/inspections/${id}/retest`, {}),
  qcFileAdd: (id, payload) => postJson(`/api/qc/inspections/${id}/files`, payload),
  qcFileDelete: (fid) => postJson(`/api/qc/files/${fid}`, {}, 'DELETE'),
  qcSourceCreate: (payload) => postJson('/api/qc/sources', payload),
  qcSourceUpdate: (id, payload) => postJson(`/api/qc/sources/${id}`, payload, 'PUT'),
  qcSettings: (formCodes) => postJson('/api/qc/settings', { formCodes }, 'PUT'),
  checkinInfo: (token) => fetch('/api/public/checkin/' + encodeURIComponent(token)).then((r) => r.json()),
  checkin: (payload) => postJson('/api/public/checkin', payload),
}

// ลิงก์ดาวน์โหลด/พรีวิวใช้คุกกี้ HttpOnly ที่ server ออกให้ตอน login (ไม่ใส่ token ใน URL — กันรั่วใน log/ประวัติเบราว์เซอร์)
export const fileUrl = (code, v, dl) =>
  (`/api/docs/${encodeURIComponent(code)}/file?v=${v}${dl ? '&dl=1' : ''}`)
export const pdfUrl = (code, v) => (`/api/docs/${encodeURIComponent(code)}/pdf?v=${v}`)
export const ovPdfUrl = (p, v) => (`/api/overview/pdf?path=${encodeURIComponent(p)}${v ? `&v=${v}` : ''}`)
export const changeFileUrl = (id, dl) => (`/api/changes/${id}/file${dl ? '?dl=1' : ''}`)
export const changePdfUrl = (id) => `/api/changes/${id}/pdf`
// PDF สำเนาควบคุม (ประทับเลขสำเนา + QR) — เปิดแท็บใหม่เพื่อสั่งพิมพ์
export const qcFileUrl = (fid) => `/api/qc/files/${fid}`
export const copyPdfUrl = (id) => (`/api/copies/${id}/pdf`)
// ?s=<sha> เปลี่ยนทุกครั้งที่บันทึก — กันเบราว์เซอร์ใช้ PDF เก่าจากแคช
export const editPdfUrl = (id, sha) => (`/api/edit/${id}/pdf?s=${(sha || '').slice(0, 16)}`)
export const storeFileUrl = (id, dl) => `/api/store/${id}/file${dl ? '?dl=1' : ''}`
export const storePdfUrl = (id) => `/api/store/${id}/pdf`
export const ovFileUrl = (p, dl) =>
  (`/api/overview/file?path=${encodeURIComponent(p)}${dl ? '&dl=1' : ''}`)

export const bytesToB64 = (bytes) => {
  let s = ''
  const chunk = 0x8000
  for (let i = 0; i < bytes.length; i += chunk) {
    s += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk))
  }
  return btoa(s)
}
