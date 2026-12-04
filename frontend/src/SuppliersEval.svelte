<script>
  // ฟอร์มประเมินผู้ขายแบบฝังในแผงขวา: ให้คะแนน 4 หัวข้อ → เห็นคะแนนรวม/เกรด/สถานะที่แนะนำทันที → บันทึก
  import { createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  export let d // ผู้ขายที่กำลังประเมิน (รายละเอียดเต็ม)
  export let override = false // ผู้อนุมัติขึ้นไปกำหนดสถานะต่างจากที่แนะนำได้
  export let STATUS
  const dispatch = createEventDispatcher()

  const CRITERIA = [
    ['quality', 'คุณภาพ', 40, 'ของเสีย/การตีกลับ ตรงสเปก ใบรับรอง'],
    ['delivery', 'การส่งมอบ', 30, 'ตรงเวลา ครบจำนวน'],
    ['price', 'ราคา', 15, 'เหมาะสม แข่งขันได้ คงที่'],
    ['service', 'บริการ', 15, 'การตอบสนอง แก้ปัญหา เอกสาร'],
  ]
  const SCORE_TEXT = ['', 'แย่มาก', 'ต้องปรับปรุง', 'พอใช้', 'ดี', 'ดีมาก']
  // ต้องตรงกับ api/src/suppliers.rs (score/grade/recommended)
  const calcScore = (x) => Math.round(CRITERIA.reduce((a, [k, , w]) => a + Number(x[k]) * w, 0) / 5)
  const gradeOf = (sc) => (sc >= 85 ? 'A' : sc >= 70 ? 'B' : sc >= 50 ? 'C' : 'D')
  const minOf = (x) => Math.min(...CRITERIA.map(([k]) => Number(x[k])))
  const recommend = (g, mn) => (g === 'D' ? 'blocked' : g === 'C' || mn <= 1 ? 'conditional' : 'approved')
  const isPoor = (g, mn) => g === 'C' || g === 'D' || mn <= 1
  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  function addMonths(s, n) {
    if (!s || !n) return ''
    const [y, m, dd] = s.split('-').map(Number)
    const last = new Date(Date.UTC(y, m - 1 + Number(n) + 1, 0)).getUTCDate()
    return new Date(Date.UTC(y, m - 1 + Number(n), Math.min(dd, last))).toISOString().slice(0, 10)
  }

  let ev = { period: `ปี ${Number(today().slice(0, 4)) + 543}`, evalDate: today(), quality: 0, delivery: 0, price: 0, service: 0, status: '', nextEval: '', note: '' }
  let busy = false, err = '', periodErr = '', noteErr = '', scoreErr = '', periodEl, noteEl
  $: complete = CRITERIA.every(([k]) => ev[k] > 0)
  $: score = complete ? calcScore(ev) : 0
  $: grade = gradeOf(score)
  $: mn = complete ? minOf(ev) : 5
  $: rec = recommend(grade, mn)
  $: poor = complete && isPoor(grade, mn)
  $: status = ev.status || rec
  $: needNote = poor || (ev.status && ev.status !== rec)
  $: autoNext = status === 'blocked' ? '' : addMonths(ev.evalDate, status === 'approved' ? d.evalMonths : 3)

  async function save() {
    periodErr = noteErr = scoreErr = err = ''
    if (!complete) { scoreErr = 'ให้คะแนนให้ครบทั้ง 4 หัวข้อ'; return }
    if (!ev.period.trim()) { periodErr = 'กรุณาระบุรอบที่ประเมิน'; periodEl?.focus(); return }
    if (needNote && !ev.note.trim()) { noteErr = poor ? 'ผลต่ำ — กรุณาบันทึกปัญหาที่พบ' : 'กำหนดสถานะต่างจากที่แนะนำ — กรุณาระบุเหตุผล'; noteEl?.focus(); return }
    busy = true
    const r = await api.supplierEvaluate(d.id, { version: d.version, period: ev.period, evalDate: ev.evalDate, quality: Number(ev.quality), delivery: Number(ev.delivery),
      price: Number(ev.price), service: Number(ev.service), status: ev.status, nextEval: status === 'blocked' ? '' : ev.nextEval, note: ev.note })
    busy = false
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    dispatch('saved', r.body.supplier)
  }
</script>

<div class="evf">
  <div class="fgrid">
    <label class="fld"><span class="fl">รอบที่ประเมิน <em>*</em></span><input bind:this={periodEl} bind:value={ev.period} on:input={() => (periodErr = '')} aria-invalid={!!periodErr} placeholder="เช่น ม.ค.–มิ.ย. 2569" />{#if periodErr}<span class="ferr">{periodErr}</span>{/if}</label>
    <label class="fld"><span class="fl">วันที่ประเมิน</span><input type="date" max={today()} bind:value={ev.evalDate} /></label>
  </div>

  <ol class="crit">
    {#each CRITERIA as [k, label, w, hint]}
      <li>
        <div class="cr-l"><b>{label}</b> <span class="cr-w">{w}%</span><span class="cr-h">{hint}</span></div>
        <div class="scb" role="radiogroup" aria-label={label}>
          {#each [1, 2, 3, 4, 5] as n}<button type="button" role="radio" aria-checked={ev[k] === n} class="sc-{n}" class:on={ev[k] === n} title={SCORE_TEXT[n]} on:click={() => { ev[k] = n; scoreErr = '' }}>{n}</button>{/each}
        </div>
        <span class="cr-t">{SCORE_TEXT[ev[k]] || 'ยังไม่ให้คะแนน'}</span>
      </li>
    {/each}
  </ol>
  {#if scoreErr}<span class="ferr">{scoreErr}</span>{/if}

  <div class="tot" class:poor>
    {#if complete}
      <div class="tot-n"><b>{score}%</b><span class="gp g-{grade}">เกรด {grade}</span></div>
      <div class="tot-s">สถานะที่แนะนำ <span class="stp {({ approved: 's-closed', conditional: 's-in_progress', blocked: 's-overdue' })[rec]}">{STATUS[rec]}</span>{#if poor}<span class="tot-w">ผลต่ำ — เปิด CAR ได้หลังบันทึก</span>{/if}</div>
    {:else}
      <div class="tot-s">ให้คะแนนครบ 4 หัวข้อแล้วระบบคิดคะแนนรวมและเกรดให้ · A ≥ 85 · B 70–84 · C 50–69 · D &lt; 50</div>
    {/if}
  </div>

  <div class="fgrid">
    <label class="fld"><span class="fl">สถานะหลังประเมิน</span>
      {#if override}<select bind:value={ev.status}><option value="">ตามที่แนะนำ ({STATUS[rec]})</option>{#each Object.entries(STATUS) as [k, l]}<option value={k}>{l}</option>{/each}</select>
      {:else}<input value="{STATUS[rec]} (ตามผลประเมิน)" disabled />{/if}
    </label>
    <label class="fld"><span class="fl">ประเมินครั้งถัดไป</span>
      {#if status === 'blocked'}<input value="ระงับ — ไม่มีกำหนด" disabled />
      {:else}<input type="date" min={ev.evalDate} bind:value={ev.nextEval} /><span class="fh">ว่าง = {autoNext} ({status === 'approved' ? `รอบ ${d.evalMonths} เดือน` : 'มีเงื่อนไข 3 เดือน'})</span>{/if}
    </label>
  </div>
  <label class="fld"><span class="fl">ข้อมูลประกอบ / ปัญหาที่พบ{#if needNote} <em>*</em>{/if}</span>
    <textarea bind:this={noteEl} rows="2" bind:value={ev.note} on:input={() => (noteErr = '')} aria-invalid={!!noteErr} placeholder="เช่น ส่งตรงเวลา 92% (46/50) · ตีกลับ 2 ล็อต · ราคาปรับขึ้น 5%"></textarea>
    {#if noteErr}<span class="ferr">{noteErr}</span>{/if}</label>
  {#if err}<div class="merr">{err}</div>{/if}
  <div class="ev-act">
    <button class="btn-pri" disabled={busy} on:click={save}>{busy ? 'กำลังบันทึก…' : 'บันทึกผลประเมิน'}</button>
    <button class="btn-sec" on:click={() => dispatch('cancel')}>ยกเลิก</button>
  </div>
</div>

<style>
  .evf { display: flex; flex-direction: column; gap: 12px; width: 100%; }
  .crit { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .crit li { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 10px; align-items: center; padding: 10px 12px; background: #fff; border: 1px solid var(--line); border-radius: 10px; }
  .cr-l { min-width: 0; font-size: 14px; color: var(--ink); }
  .cr-w { font-size: 12px; color: var(--brand); font-weight: 600; margin-left: 4px; }
  .cr-h { display: block; font-size: 12px; color: var(--mut); }
  .cr-t { grid-column: 1 / 3; font-size: 12px; color: var(--mut); }
  .scb { display: flex; gap: 4px; }
  .scb button { width: 34px; height: 34px; border-radius: 8px; border: 1px solid var(--line); background: #fff; font: inherit; font-size: 14px; font-weight: 600; color: var(--mut); cursor: pointer; }
  .scb button:hover { border-color: var(--brand-600); color: var(--ink); }
  .scb button.on { color: #fff; border-color: transparent; }
  .scb button.on.sc-1 { background: var(--danger); }
  .scb button.on.sc-2 { background: #d9822b; }
  .scb button.on.sc-3 { background: var(--warn); }
  .scb button.on.sc-4 { background: #4f9d69; }
  .scb button.on.sc-5 { background: var(--ok); }
  .tot { padding: 12px 14px; border-radius: 10px; background: #fff; border: 1px solid var(--line); display: flex; flex-direction: column; gap: 6px; }
  .tot.poor { border-color: #F3C1BB; background: #FFF7F6; }
  .tot-n { display: flex; align-items: center; gap: 10px; }
  .tot-n b { font-size: 26px; font-weight: 600; color: var(--ink); line-height: 1.1; }
  .tot-s { font-size: 13px; color: var(--mut); display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .tot-w { color: var(--danger); font-weight: 600; }
  .gp { display: inline-block; padding: 2px 10px; border-radius: 999px; font-size: 13px; font-weight: 600; color: #fff; }
  .gp.g-A { background: var(--ok); }
  .gp.g-B { background: #4f9d69; }
  .gp.g-C { background: var(--warn); }
  .gp.g-D { background: var(--danger); }
  .ev-act { display: flex; gap: 8px; flex-wrap: wrap; }
  @media (max-width: 420px) { .crit li { grid-template-columns: 1fr; } .cr-t { grid-column: 1; } .scb button { width: 40px; height: 38px; } }
</style>
