<script>
  // ผู้ดูแลระบบตั้งค่าลิงก์บนเมนู (เช่น Google Sheets ของคลังสินค้า) — วางชื่อ + URL https:// แล้วบันทึก
  import { createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import Icon from './Icon.svelte'
  export let links = []
  const dispatch = createEventDispatcher()

  let rows = links.length ? links.map((l) => ({ ...l })) : [{ title: 'คลังสินค้า (Google Sheets)', url: '' }]
  let busy = false, msg = ''
  const add = () => (rows = [...rows, { title: '', url: '' }])
  const del = (i) => (rows = rows.filter((_, j) => j !== i))
  const move = (i, d) => { const r = [...rows]; [r[i], r[i + d]] = [r[i + d], r[i]]; rows = r }
  async function save() {
    busy = true; msg = ''
    const { ok, body } = await api.linksSave(rows)
    busy = false
    if (!ok) { msg = body.error || 'บันทึกไม่สำเร็จ'; return }
    dispatch('saved', body.items)
  }
</script>

<svelte:window on:keydown={(e) => e.key === 'Escape' && dispatch('close')} />

<div class="sgbg" on:mousedown|self={() => dispatch('close')}>
  <div class="sgbox lk-box">
    <h3 class="!mt-0 inline-flex items-center gap-2"><Icon name="link" size={18} /> ลิงก์บนเมนู</h3>
    <p class="mut text-[12px] !mt-0">เช่น Google Sheets ของคลังสินค้า — คัดลอกลิงก์จากปุ่ม “แชร์” ของ Google Sheets มาวาง (ต้องขึ้นต้น https://) · ทุกคนที่เข้าระบบเห็นลิงก์นี้ แต่จะเปิดได้ตามสิทธิ์แชร์ใน Google</p>
    {#each rows as r, i}
      <div class="lk-row">
        <input class="lk-title" placeholder="ชื่อลิงก์" maxlength="80" bind:value={r.title} />
        <input class="lk-url" placeholder="https://docs.google.com/spreadsheets/..." bind:value={r.url} />
        <button class="ov-mini" title="เลื่อนขึ้น" disabled={i === 0} on:click={() => move(i, -1)}><Icon name="chevron-up" size={14} /></button>
        <button class="ov-mini" title="เลื่อนลง" disabled={i === rows.length - 1} on:click={() => move(i, 1)}><Icon name="chevron-down" size={14} /></button>
        <button class="ov-mini danger" title="ลบลิงก์" on:click={() => del(i)}><Icon name="x" size={14} /></button>
      </div>
    {/each}
    <button class="mbtn gh inline-flex items-center gap-1.5" on:click={add}><Icon name="plus" size={14} /> เพิ่มลิงก์</button>
    {#if msg}<div class="merr !mt-2"><span>{msg}</span></div>{/if}
    <div class="lk-act">
      <button class="mbtn gh" on:click={() => dispatch('close')}>ยกเลิก</button>
      <button class="mbtn inline-flex items-center gap-1.5" disabled={busy} on:click={save}><Icon name="save" size={14} /> {busy ? 'กำลังบันทึก…' : 'บันทึก'}</button>
    </div>
  </div>
</div>

<style>
  .lk-box { width: min(720px, 96vw); max-width: none; }
  .lk-row { display: flex; gap: 6px; align-items: center; margin-bottom: 8px; }
  .lk-row input { min-width: 0; padding: 8px 10px; border: 1px solid #d8dde7; border-radius: 8px; font: inherit; font-size: 13px; }
  .lk-title { flex: 0 0 200px; }
  .lk-url { flex: 1; }
  .lk-act { display: flex; justify-content: flex-end; gap: 8px; margin-top: 14px; }
  @media (max-width: 860px) {
    .lk-row { flex-wrap: wrap; }
    .lk-title, .lk-url { flex: 1 1 100%; }
  }
</style>
