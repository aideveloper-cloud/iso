// ไฟล์ของแผนก — คำสั่งเพิ่มเติมของ PUT /api/store/:id (ขึ้นทะเบียน · ตีกลับ · ส่งใหม่ · แก้ชื่อ/รหัส)
//   แยกจาก lib/api.js เพื่อไม่ชนงานที่ค้างอยู่ในไฟล์นั้น — วิธีส่งเหมือน postJson ใน api.js
async function put(id, payload) {
  const t = localStorage.getItem('isoToken') || ''
  const r = await fetch(`/api/store/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json', ...(t ? { Authorization: 'Bearer ' + t } : {}) },
    body: JSON.stringify(payload ?? {}),
  })
  if (r.status === 401) { localStorage.removeItem('isoToken'); window.dispatchEvent(new Event('iso-unauth')) }
  const body = await r.json().catch(() => ({}))
  return { ok: r.ok, status: r.status, body }
}

export const deptFiles = {
  update: (id, name, code) => put(id, code === undefined ? { name } : { name, code }),
  register: (id, p) => put(id, { action: 'register', ...p }),
  sendBack: (id, note) => put(id, { action: 'return', note }),
  resubmit: (id) => put(id, { action: 'resubmit' }),
}

/** แผนกที่ผู้ใช้เห็นในหน้าไฟล์ของแผนก: '' = ส่วนกลาง · DCC/ผู้ดูแลเห็นทุกแผนก */
export function visibleDepts(me, all, depts) {
  if (all) return ['', ...depts]
  return ['', ...(me?.dept ? [me.dept] : [])]
}
