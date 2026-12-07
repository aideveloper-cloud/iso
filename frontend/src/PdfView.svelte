<script>
  // แสดง PDF ด้วย pdf.js (วาดลง canvas ทีละหน้าเมื่อเลื่อนมาถึง) — ใช้บนมือถือที่เบราว์เซอร์แสดง PDF ในหน้าเว็บไม่ได้
  import { onDestroy } from 'svelte'
  import Icon from './Icon.svelte'
  export let src = ''          // blob: URL หรือ /api/... (ส่ง token ให้เอง)
  export let title = ''
  let box, pages = [], state = 'load', errMsg = '', zoom = 1, doc = null, loadedFor = '', task = null
  let io

  async function bytesOf(u) {
    const h = {}
    if (u.startsWith('/api/')) { const t = localStorage.getItem('isoToken'); if (t) h.Authorization = 'Bearer ' + t }
    const r = await fetch(u, { headers: h })
    if (!r.ok) { const j = await r.json().catch(() => ({})); throw new Error(j.error || 'HTTP ' + r.status) }
    return new Uint8Array(await r.arrayBuffer())
  }
  async function load(u) {
    loadedFor = u; state = 'load'; errMsg = ''; pages = []
    try {
      const pdfjs = await import('pdfjs-dist/legacy/build/pdf.mjs')
      if (!pdfjs.GlobalWorkerOptions.workerSrc) pdfjs.GlobalWorkerOptions.workerSrc = (await import('pdfjs-dist/legacy/build/pdf.worker.min.mjs?url')).default
      const data = await bytesOf(u)
      if (loadedFor !== u) return
      if (doc) { doc.destroy(); doc = null }
      task = pdfjs.getDocument({ data, isEvalSupported: false })
      doc = await task.promise
      if (loadedFor !== u) return
      const list = []
      for (let i = 1; i <= doc.numPages; i++) {
        const pg = await doc.getPage(i)
        const vp = pg.getViewport({ scale: 1 })
        list.push({ n: i, w: vp.width, h: vp.height, done: 0 })
      }
      pages = list; state = 'ok'
    } catch (e) { if (loadedFor === u) { state = 'fail'; errMsg = e.message || String(e) } }
  }
  $: if (src && src !== loadedFor) load(src)

  // วาดหน้าที่เลื่อนมาถึง (คมตามความละเอียดจอ)
  async function draw(cv, p) {
    if (!doc || !cv) return
    const width = box?.clientWidth ? box.clientWidth - 16 : 360
    const cssW = Math.round(width * zoom)
    const key = cssW
    if (p.done === key) return
    p.done = key
    const pg = await doc.getPage(p.n)
    const scale = cssW / p.w
    const dpr = Math.min(window.devicePixelRatio || 1, 2)
    const vp = pg.getViewport({ scale: scale * dpr })
    cv.width = Math.floor(vp.width); cv.height = Math.floor(vp.height)
    cv.style.width = cssW + 'px'; cv.style.height = Math.round(p.h * scale) + 'px'
    await pg.render({ canvasContext: cv.getContext('2d'), viewport: vp }).promise.catch(() => {})
  }
  function watch(cv, p) {
    if (!io) io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) draw(e.target, e.target.__p) }), { root: box, rootMargin: '400px 0px' })
    cv.__p = p
    // ขนาดจองที่ก่อนวาด ให้เลื่อนได้ถูกตำแหน่ง
    const width = (box?.clientWidth || 376) - 16
    cv.style.width = Math.round(width * zoom) + 'px'; cv.style.height = Math.round(p.h * width * zoom / p.w) + 'px'
    io.observe(cv)
    return { destroy() { io?.unobserve(cv) } }
  }
  function setZoom(z) {
    zoom = Math.min(3, Math.max(1, z))
    pages = pages.map((p) => ({ ...p, done: 0 }))
  }
  onDestroy(() => { io?.disconnect(); task?.destroy?.(); doc?.destroy?.() })
</script>

<div class="pdfv">
  {#if state === 'ok'}
    <div class="pdfv-bar">
      <span class="pdfv-n">{pages.length} หน้า</span>
      <button class="mbtn gh" on:click={() => setZoom(zoom - 0.5)} disabled={zoom <= 1} aria-label="ย่อ"><Icon name="minus" size={15} /></button>
      <button class="mbtn gh" on:click={() => setZoom(zoom + 0.5)} disabled={zoom >= 3} aria-label="ขยาย"><Icon name="plus" size={15} /></button>
    </div>
  {/if}
  <div class="pdfv-box" bind:this={box} aria-label={title}>
    {#if state === 'load'}<div class="loadwrap !py-10"><span class="spin"></span><p class="mnote">กำลังเปิดเอกสาร…</p></div>
    {:else if state === 'fail'}<p class="pdfv-err">แสดงเอกสารไม่สำเร็จ ({errMsg})</p>
    {:else}
      {#each pages as p (p.n + ':' + zoom)}<canvas class="pdfv-pg" use:watch={p}></canvas>{/each}
    {/if}
  </div>
</div>

<style>
  .pdfv { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .pdfv-bar { display: flex; align-items: center; gap: 6px; padding: 6px 8px; justify-content: flex-end; }
  .pdfv-n { margin-right: auto; font-size: 13px; color: var(--mut); }
  .pdfv-bar .mbtn { padding: 6px 10px; margin: 0; }
  .pdfv-box { flex: 1; min-height: 60vh; overflow: auto; background: #E9ECF1; padding: 8px; border-radius: 8px; -webkit-overflow-scrolling: touch; }
  .pdfv-pg { display: block; margin: 0 auto 8px; background: #fff; box-shadow: 0 1px 3px rgba(16,24,40,.15); }
  .pdfv-err { padding: 20px; color: var(--danger); font-size: 14px; }
</style>
