// รูป HEIC/HEIF (จาก iPhone/Mac) เบราว์เซอร์ส่วนใหญ่แสดงไม่ได้ → แปลงเป็น JPG ในเครื่องผู้ใช้ก่อนอัปโหลด
// โหลดตัวแปลง (libheif) เฉพาะตอนเจอไฟล์ HEIC · แปลงไม่สำเร็จ = ส่งไฟล์เดิม (ยังดาวน์โหลดได้)
export const isHeic = (f) => /\.(heic|heif)$/i.test(f?.name || '') || /image\/hei[cf]/i.test(f?.type || '')
export async function toViewable(f) {
  if (!isHeic(f)) return f
  try {
    const { default: heic2any } = await import('heic2any')
    const out = await heic2any({ blob: f, toType: 'image/jpeg', quality: 0.85 })
    const b = Array.isArray(out) ? out[0] : out
    return new File([b], f.name.replace(/\.(heic|heif)$/i, '') + '.jpg', { type: 'image/jpeg' })
  } catch (e) {
    console.warn('แปลง HEIC ไม่สำเร็จ ส่งไฟล์เดิม', e)
    return f
  }
}
