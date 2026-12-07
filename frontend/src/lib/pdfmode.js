// มือถือ (Android ไม่มีตัวแสดง PDF ในหน้าเว็บ · iPhone/iPad แสดงใน iframe ได้แค่หน้าแรก/เลื่อนลำบาก)
// และเบราว์เซอร์ที่ปิดตัวแสดง PDF → วาด PDF เองด้วย pdf.js แทน <iframe>
export const needPdfJs = typeof navigator !== 'undefined' && (
  navigator.pdfViewerEnabled === false ||
  /Android|iPhone|iPad|iPod/i.test(navigator.userAgent || '') ||
  (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1) // iPadOS แจ้งตัวเป็น Mac
)
