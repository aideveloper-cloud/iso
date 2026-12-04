<script>
  // แผงขวา: การอบรมของพนักงานหนึ่งคน — ข้อกำหนดที่ต้องผ่าน + ขั้นถัดไปหนึ่งอย่าง + บันทึกการอบรม (ผู้อนุมัติขึ้นไป) + ประวัติ
  import { createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTNAME } from './lib/const.js'
  import { fmtDate } from './lib/changeNote.js'
  import Icon from './Icon.svelte'
  import TrainingRecordFields from './TrainingRecordFields.svelte'

  export let person // แถวพนักงานจาก matrix
  export let reqs = []
  export let employees = []
  export let me = null
  export let canManage = false
  export let docs = []
  const dispatch = createEventDispatcher()

  const CELL = { met: ['ผ่าน', 's-closed'], expired: ['หมดอายุ', 's-overdue'], pending: ['รอรับทราบ', 's-verify'], outdated: ['ต้องรับทราบฉบับใหม่', 's-in_progress'], missing: ['ยังขาด', 's-open'] }
  const ORDER = { expired: 0, missing: 1, outdated: 2, pending: 3, met: 9 }
  const SRC = { form: 'FM-HR-008', ack: 'รับทราบเอกสาร', manual: 'บันทึกตรง' }

  let hist = [], histFor = '', recording = null, rf, busy = false
  $: if (person && person.code !== histFor) { histFor = person.code; recording = null; loadHist() }
  async function loadHist() {
    const code = person.code
    try { const h = await api.trainingHistory(code); if (person?.code === code) hist = Array.isArray(h) ? h : [] } catch (x) { hist = [] }
  }
  export function refresh() { loadHist() }

  $: self = person?.code === me?.empCode
  $: items = reqs.filter((r) => person.cells[r.id]).map((r) => ({ r, c: person.cells[r.id] }))
    .sort((a, b) => ORDER[a.c.status] - ORDER[b.c.status] || a.r.title.localeCompare(b.r.title, 'th'))
  $: gaps = items.filter((x) => x.c.status !== 'met')
  $: hasExpired = gaps.some((x) => x.c.status === 'expired')
  $: pill = !items.length ? ['ไม่มีข้อกำหนด', ''] : !gaps.length ? ['ครบ', 's-closed'] : hasExpired ? [`หมดอายุ/ขาด ${gaps.length}`, 's-overdue'] : [`ขาด ${gaps.length}`, 's-open']
  $: hasHrForm = docs.some((d) => d.code === 'FM-HR-008')

  // ขั้นถัดไป: ข้อความเดียว + ปุ่มเดียว ตามช่องที่ขาดอันดับแรก
  $: first = gaps[0]
  $: rest = gaps.length > 1 ? ` (ยังขาดอีก ${gaps.length - 1} รายการด้านล่าง)` : ''
  $: next = !items.length ? { tone: 'mut', text: 'ตำแหน่ง/แผนกนี้ยังไม่มีข้อกำหนดการอบรม' }
    : !first ? { tone: 'ok', text: `ผ่านครบทุกข้อกำหนดแล้ว (${person.met}/${person.required})` }
    : first.r.kind === 'doc' ? (self
        ? { tone: 'act', text: `อ่านและลงนามรับทราบ ${first.r.docCode} — ${first.r.title}${rest}`, doc: first.r.docCode }
        : { tone: 'wait', text: `รอ ${person.name} อ่านและรับทราบ ${first.r.docCode} — ${first.c.detail}${rest}`, doc: first.r.docCode })
    : canManage ? { tone: 'act', text: `${first.r.title}: ${first.c.detail} — เมื่ออบรมแล้ว บันทึกผลที่นี่${rest}`, rec: first.r.id }
    : { tone: 'act', text: `เข้ารับการอบรม “${first.r.title}” (${first.c.detail}) แล้วส่งใบลงชื่ออบรม FM-HR-008 ให้ฝ่ายบุคคล/หัวหน้าบันทึกผล${rest}`, hr: hasHrForm }

  function startRecord(reqId = '') { recording = { reqId, empCodes: [person.code], k: Date.now() } }
  function onSaved(ev) { recording = null; dispatch('saved', { count: ev.detail.count, code: person.code }); loadHist() }
</script>

<aside class="dpanel" aria-label="การอบรมของ {person.name}">
  <header class="dp-h">
    <div class="min-w-0 flex-1">
      <div class="dp-ref">{person.code}{#if self}<span>· ของฉัน</span>{/if} <span class="stp {pill[1]}">{pill[0]}</span></div>
      <h2>{person.name}</h2>
      <p>{DEPTNAME[person.dept] || person.dept || '—'}{person.position ? ' · ' + person.position : ''} · ผ่าน {person.met}/{person.required}</p>
    </div>
    <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('close')}><Icon name="x" size={18} /></button>
  </header>

  <div class="dp-body">
    {#if person.required}
      <div class="tp-bar" title="ผ่าน {person.met}/{person.required}"><i style="width:{Math.round((person.met / person.required) * 100)}%"></i></div>
    {/if}

    {#if !recording}
      <div class="nextbox t-{next.tone}">
        <div class="nb-l">{next.tone === 'ok' ? 'เรียบร้อย' : next.tone === 'act' ? (self ? 'ขั้นถัดไปของคุณ' : 'ขั้นถัดไป') : 'สถานะ'}</div>
        <div class="nb-t">{next.text}</div>
        {#if next.doc && self}
          <button class="btn-pri" on:click={() => dispatch('open', next.doc)}><Icon name="book-open" size={15} /> อ่านและรับทราบ</button>
        {:else if next.doc}
          <button class="btn-sec" on:click={() => dispatch('open', next.doc)}><Icon name="file-text" size={15} /> เปิดเอกสาร</button>
        {:else if next.rec}
          <button class="btn-pri" on:click={() => startRecord(next.rec)}><Icon name="pen-line" size={15} /> บันทึกการอบรม</button>
        {:else if next.hr}
          <button class="btn-sec" on:click={() => dispatch('open', 'FM-HR-008')}><Icon name="file-text" size={15} /> เปิด FM-HR-008</button>
        {/if}
      </div>
    {:else}
      <section class="tp-rec" aria-label="บันทึกการอบรม">
        <h3>บันทึกการอบรมให้ {person.name}</h3>
        <p class="fh">อบรมภายนอก, OJT, ใบรับรองวิชาชีพ — บันทึกโดย {me?.name}</p>
        {#key recording.k}
          <TrainingRecordFields bind:this={rf} bind:busy {reqs} {employees} preset={recording} pick={false} on:saved={onSaved} />
        {/key}
      </section>
    {/if}

    <details class="dsec" open>
      <summary>ข้อกำหนดที่ต้องผ่าน ({person.met}/{person.required})</summary>
      {#if items.length}
        <ul class="tp-list">
          {#each items as { r, c } (r.id)}
            <li>
              <div class="tp-main">
                <b>{r.title}</b>
                <span>{r.kind === 'doc' ? 'รับทราบ ' + r.docCode : 'หลักสูตร'} · {c.detail}{c.date ? ' · ' + fmtDate(c.date) : ''}{c.expires && c.status === 'met' ? ' · หมดอายุ ' + fmtDate(c.expires) : ''}</span>
              </div>
              <span class="stp {CELL[c.status][1]}">{CELL[c.status][0]}</span>
              {#if r.kind === 'doc' && c.status !== 'met'}
                <button class="tp-act" on:click={() => dispatch('open', r.docCode)}>{self ? 'อ่าน' : 'เปิด'}</button>
              {:else if r.kind === 'course' && c.status !== 'met' && canManage}
                <button class="tp-act" on:click={() => startRecord(r.id)}>บันทึก</button>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}<p class="dtext">ไม่มีข้อกำหนดที่ใช้กับพนักงานคนนี้</p>{/if}
      {#if canManage && !recording}<button class="more-tg mt-2" on:click={() => startRecord('')}><Icon name="plus" size={15} /> บันทึกการอบรมอื่น (ไม่อยู่ในข้อกำหนด)</button>{/if}
    </details>

    <details class="dsec" open={!items.length}>
      <summary>ประวัติการอบรมทั้งหมด ({hist.length})</summary>
      {#if hist.length}
        <ul class="hist">
          {#each hist as h}
            <li><span class="h-when">{h.date ? fmtDate(h.date) : '—'} · {SRC[h.source] || h.source}{h.recordedBy ? ' · ' + h.recordedBy : ''}</span>
              <span><b>{h.course}</b> · {h.result}{h.ref ? ' · ' + h.ref : ''}</span>
              {#if h.note}<span class="fh">{h.note}</span>{/if}</li>
          {/each}
        </ul>
      {:else}<p class="dtext">ยังไม่มีประวัติการอบรม</p>{/if}
    </details>
  </div>

  {#if recording}
    <footer class="dp-f">
      <button class="btn-sec" disabled={busy} on:click={() => (recording = null)}>ยกเลิก</button>
      <button class="btn-pri" disabled={busy} on:click={() => rf.save()}>{busy ? 'กำลังบันทึก…' : 'บันทึกการอบรม'}</button>
    </footer>
  {/if}
</aside>

<style>
  .tp-bar { height: 8px; border-radius: 999px; background: var(--canvas); overflow: hidden; }
  .tp-bar i { display: block; height: 100%; background: var(--ok); border-radius: 999px; }
  .tp-rec { border: 1px solid #C9DAF4; background: #F7FAFE; border-radius: 12px; padding: 14px; display: flex; flex-direction: column; gap: 10px; }
  .tp-rec h3 { margin: 0; font-size: 15px; font-weight: 600; color: var(--ink); }
  .tp-rec .fh { margin: -6px 0 0; }
  .tp-list { list-style: none; margin: 0; padding: 0; }
  .tp-list li { display: flex; align-items: center; gap: 8px; padding: 9px 0; border-top: 1px solid var(--line); }
  .tp-list li:first-child { border-top: 0; padding-top: 0; }
  .tp-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .tp-main b { font-size: 14px; font-weight: 500; color: var(--ink); }
  .tp-main span { font-size: 12.5px; color: var(--mut); }
  .tp-act { flex-shrink: 0; border: 1px solid var(--line); background: #fff; border-radius: 8px; padding: 4px 10px; font: inherit; font-size: 13px; color: var(--brand); cursor: pointer; }
  .tp-act:hover { border-color: var(--brand-600); }
</style>
