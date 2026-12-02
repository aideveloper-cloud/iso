<script>
  // วาดลายเซ็นด้วยนิ้ว/เมาส์ หรืออัปโหลดรูป → PNG พื้นโปร่งใส ครอปขอบ ขนาดไม่เกิน 600×200
  import { onMount } from 'svelte'

  /** ค่า data URL ของ PNG ('' = ยังไม่มี) */
  export let value = ''

  let canvas, ctx, drawing = false, last = null, dirty = false, err = ''
  const W = 900, H = 300

  onMount(() => {
    ctx = canvas.getContext('2d')
    reset()
  })

  function reset() {
    ctx.clearRect(0, 0, W, H)
    ctx.lineCap = 'round'
    ctx.lineJoin = 'round'
    ctx.strokeStyle = '#10235a'
    ctx.lineWidth = 5
    dirty = false
    value = ''
  }

  function pos(e) {
    const r = canvas.getBoundingClientRect()
    return { x: ((e.clientX - r.left) / r.width) * W, y: ((e.clientY - r.top) / r.height) * H }
  }
  function down(e) {
    canvas.setPointerCapture?.(e.pointerId)
    drawing = true
    last = pos(e)
    ctx.beginPath()
    ctx.arc(last.x, last.y, 2.2, 0, Math.PI * 2)
    ctx.fillStyle = ctx.strokeStyle
    ctx.fill()
    dirty = true
  }
  function move(e) {
    if (!drawing) return
    const p = pos(e)
    ctx.beginPath()
    ctx.moveTo(last.x, last.y)
    ctx.lineTo(p.x, p.y)
    ctx.stroke()
    last = p
  }
  function up() {
    if (!drawing) return
    drawing = false
    value = exportPng()
  }

  /** ครอปเฉพาะส่วนที่มีหมึก แล้วย่อให้ไม่เกิน 600×200 */
  function exportPng() {
    const img = ctx.getImageData(0, 0, W, H)
    let x0 = W, y0 = H, x1 = -1, y1 = -1
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      if (img.data[(y * W + x) * 4 + 3] > 20) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y }
    }
    if (x1 < 0) return ''
    const pad = 8
    x0 = Math.max(0, x0 - pad); y0 = Math.max(0, y0 - pad); x1 = Math.min(W - 1, x1 + pad); y1 = Math.min(H - 1, y1 + pad)
    const w = x1 - x0 + 1, h = y1 - y0 + 1
    const s = Math.min(1, 600 / w, 200 / h)
    const out = document.createElement('canvas')
    out.width = Math.max(50, Math.round(w * s))
    out.height = Math.max(20, Math.round(h * s))
    out.getContext('2d').drawImage(canvas, x0, y0, w, h, (out.width - w * s) / 2, (out.height - h * s) / 2, w * s, h * s)
    return out.toDataURL('image/png')
  }

  /** อัปโหลดรูปลายเซ็นบนกระดาษขาว: ทำพื้นขาวให้โปร่งใส */
  async function onFile(e) {
    const f = e.target.files?.[0]
    e.target.value = ''
    if (!f) return
    if (!f.type.startsWith('image/')) { err = 'เลือกไฟล์รูปภาพ (PNG/JPG)'; return }
    err = ''
    const url = URL.createObjectURL(f)
    const im = new Image()
    im.onload = () => {
      reset()
      const s = Math.min(W / im.width, H / im.height)
      const w = im.width * s, h = im.height * s
      ctx.drawImage(im, (W - w) / 2, (H - h) / 2, w, h)
      const d = ctx.getImageData(0, 0, W, H)
      for (let i = 0; i < d.data.length; i += 4) {
        const lum = (d.data[i] + d.data[i + 1] + d.data[i + 2]) / 3
        if (lum > 185) d.data[i + 3] = 0
        else d.data[i + 3] = Math.min(d.data[i + 3], Math.round((185 - lum) * 2.2))
      }
      ctx.putImageData(d, 0, 0)
      URL.revokeObjectURL(url)
      dirty = true
      value = exportPng()
      if (!value) err = 'ไม่พบลายเซ็นในรูป — ใช้รูปเซ็นด้วยปากกาสีเข้มบนกระดาษขาว'
    }
    im.onerror = () => { err = 'เปิดรูปไม่ได้'; URL.revokeObjectURL(url) }
    im.src = url
  }
</script>

<div class="sp">
  <canvas bind:this={canvas} width={W} height={H}
    on:pointerdown|preventDefault={down} on:pointermove|preventDefault={move} on:pointerup={up} on:pointerleave={up} on:pointercancel={up}></canvas>
  {#if !dirty}<div class="sp-hint">เซ็นชื่อในกรอบนี้</div>{/if}
  <div class="sp-line"></div>
</div>
<div class="flex flex-wrap items-center gap-2 mt-2">
  <button type="button" class="mbtn gh" on:click={reset}>ล้าง</button>
  <label class="mbtn gh cursor-pointer">อัปโหลดรูปลายเซ็น<input type="file" accept="image/*" class="hidden" on:change={onFile} /></label>
  {#if err}<span class="text-danger text-[12.5px]">{err}</span>{/if}
</div>

<style>
  .sp { position: relative; border: 1.5px dashed #b8c2d3; border-radius: 10px; background: #fff; touch-action: none; }
  canvas { display: block; width: 100%; aspect-ratio: 3 / 1; touch-action: none; cursor: crosshair; }
  .sp-hint { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; color: #9aa3b2; pointer-events: none; font-size: 14px; }
  .sp-line { position: absolute; left: 8%; right: 8%; bottom: 22%; border-bottom: 1px solid #d5dbe6; pointer-events: none; }
</style>
