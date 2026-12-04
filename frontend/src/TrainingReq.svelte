<script>
  // แผงขวา: หลักสูตร/เอกสารที่ต้องผ่าน 1 ข้อ — ใครยังขาด + ขั้นถัดไป + ตั้งค่าข้อกำหนด (เพิ่ม/แก้/ยกเลิก)
  import { createEventDispatcher, tick } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import { fmtDate } from './lib/changeNote.js'
  import Icon from './Icon.svelte'

  export let req = null // null = เพิ่มข้อกำหนดใหม่
  export let employees = []
  export let docs = []
  export let positions = []
  const dispatch = createEventDispatcher()

  const TARGET = { all: 'ทุกคน', dept: 'แผนก', position: 'ตำแหน่ง', emp: 'พนักงานรายคน' }
  const CELL = { expired: ['หมดอายุ', 's-overdue'], pending: ['รอรับทราบ', 's-verify'], outdated: ['ต้องรับทราบฉบับใหม่', 's-in_progress'], missing: ['ยังขาด', 's-open'] }
  const blank = () => ({ id: null, title: '', kind: 'course', keywords: '', docCode: '', targetType: 'all', target: '', validityMonths: 0, clause: '7.2' })
  const KEYS = ['title', 'kind', 'keywords', 'docCode', 'targetType', 'target', 'validityMonths', 'clause']

  let e = null, forId, busy = false, formErr = '', err = {}, more = false, titleEl, docEl, targetEl
  $: if ((req?.id ?? 'new') !== forId) { forId = req?.id ?? 'new'; e = req ? { ...blank(), ...req } : blank(); err = {}; formErr = ''; more = false }
  $: isNew = !req
  $: dirty = !isNew && KEYS.some((k) => String(e[k] ?? '') !== String(req[k] ?? ''))

  $: needs = req ? employees.filter((x) => x.cells[req.id]) : []
  $: missing = needs.filter((x) => x.cells[req.id].status !== 'met')
    .sort((a, b) => (a.cells[req.id].status === 'expired' ? -1 : 0) - (b.cells[req.id].status === 'expired' ? -1 : 0) || a.name.localeCompare(b.name, 'th'))
  $: passed = needs.filter((x) => x.cells[req.id].status === 'met')
  const tgt = (r) => (r.targetType === 'all' ? 'ทุกคน' : `${TARGET[r.targetType]} ${r.targetType === 'dept' ? DEPTNAME[r.target] || r.target : r.target}`)
  const docName = (code) => docs.find((d) => d.code === code)?.name || ''

  async function save(off = false) {
    err = {}; formErr = ''
    if (!off) {
      if (!e.title.trim()) err.title = 'ตั้งชื่อข้อกำหนด เช่น อบรม ISO 9001 Awareness'
      if (e.kind === 'doc' && !e.docCode) err.doc = 'เลือกเอกสารที่ต้องรับทราบ'
      if (e.targetType !== 'all' && !String(e.target).trim()) err.target = `ระบุ${TARGET[e.targetType]}`
      if (err.title || err.doc || err.target) { await tick(); (err.title ? titleEl : err.doc ? docEl : targetEl)?.focus(); return }
    } else if (!confirm(`ยกเลิกข้อกำหนด “${req.title}”? พนักงานจะไม่ถูกนับว่าต้องผ่านข้อนี้อีก`)) return
    busy = true
    const f = { ...e, title: e.title.trim(), validityMonths: e.kind === 'doc' ? 0 : +e.validityMonths || 0, target: e.targetType === 'all' ? '' : String(e.target).trim() }
    delete f.id
    if (off) f.active = false
    const r = isNew ? await api.trainingReqCreate(f) : await api.trainingReqUpdate(req.id, f)
    busy = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    dispatch('saved', { msg: off ? 'ยกเลิกข้อกำหนดแล้ว' : isNew ? 'เพิ่มข้อกำหนดแล้ว' : 'บันทึกข้อกำหนดแล้ว', id: isNew ? r.body.id : req.id, off })
  }
  $: next = !req ? null
    : !needs.length ? { tone: 'mut', text: 'ยังไม่มีพนักงานในกลุ่มเป้าหมายนี้' }
    : !missing.length ? { tone: 'ok', text: `ทุกคนที่ต้องผ่านครบแล้ว (${passed.length} คน)` }
    : req.kind === 'doc' ? { tone: 'wait', text: `รอ ${missing.length} คนอ่านและลงนามรับทราบ ${req.docCode} ในระบบ (บันทึกแทนไม่ได้) — ระบบแจ้งเป็นงานของแต่ละคนแล้ว` }
    : { tone: 'act', text: `ยังขาด ${missing.length} จาก ${needs.length} คน — เมื่ออบรมแล้ว บันทึกผลให้ทั้งกลุ่มในครั้งเดียว`, rec: true }
</script>

<aside class="dpanel" aria-label={isNew ? 'เพิ่มข้อกำหนดการอบรม' : 'ข้อกำหนด ' + req.title}>
  <header class="dp-h">
    <div class="min-w-0 flex-1">
      {#if isNew}
        <h2>เพิ่มข้อกำหนดการอบรม</h2>
        <p>กำหนดว่าใครต้องผ่านหลักสูตรหรือรับทราบเอกสารอะไร (ข้อ 7.2)</p>
      {:else}
        <div class="dp-ref">{req.kind === 'doc' ? 'รับทราบเอกสาร' : 'หลักสูตรอบรม'} <span class="stp {missing.length ? 's-open' : 's-closed'}">{missing.length ? `ขาด ${missing.length} คน` : 'ครบ'}</span></div>
        <h2>{req.title}</h2>
        <p>{tgt(req)} · {req.kind === 'doc' ? req.docCode : req.validityMonths ? `ต้องอบรมทบทวนทุก ${req.validityMonths} เดือน` : 'ไม่หมดอายุ'}</p>
      {/if}
    </div>
    <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('close')}><Icon name="x" size={18} /></button>
  </header>

  <div class="dp-body">
    {#if !isNew}
      <div class="nextbox t-{next.tone}">
        <div class="nb-l">{next.tone === 'ok' ? 'เรียบร้อย' : next.tone === 'act' ? 'ขั้นถัดไป' : 'สถานะ'}</div>
        <div class="nb-t">{next.text}</div>
        {#if next.rec}
          <button class="btn-pri" on:click={() => dispatch('record', { reqId: req.id, empCodes: missing.map((x) => x.code) })}><Icon name="pen-line" size={15} /> บันทึกการอบรม ({missing.length} คน)</button>
        {:else if req.kind === 'doc'}
          <button class="btn-sec" on:click={() => dispatch('open', req.docCode)}><Icon name="file-text" size={15} /> เปิดเอกสาร {req.docCode}</button>
        {/if}
      </div>

      <details class="dsec" open={missing.length > 0}>
        <summary>ยังขาด ({missing.length})</summary>
        {#if missing.length}
          <ul class="rq-list">
            {#each missing as x (x.code)}
              {@const c = x.cells[req.id]}
              <li><button on:click={() => dispatch('person', x)}>
                <span class="rq-main"><b>{x.name}</b><span>{x.code} · {DEPTNAME[x.dept] || x.dept} · {c.detail}</span></span>
                <span class="stp {CELL[c.status]?.[1] || ''}">{CELL[c.status]?.[0] || c.status}</span>
              </button></li>
            {/each}
          </ul>
        {:else}<p class="dtext">ไม่มีคนที่ยังขาด</p>{/if}
      </details>

      <details class="dsec">
        <summary>ผ่านแล้ว ({passed.length})</summary>
        {#if passed.length}
          <ul class="rq-list">
            {#each passed as x (x.code)}
              {@const c = x.cells[req.id]}
              <li><button on:click={() => dispatch('person', x)}>
                <span class="rq-main"><b>{x.name}</b><span>{x.code} · {c.date ? fmtDate(c.date) : ''}{c.expires ? ' · หมดอายุ ' + fmtDate(c.expires) : ''}</span></span>
              </button></li>
            {/each}
          </ul>
        {:else}<p class="dtext">ยังไม่มีคนผ่าน</p>{/if}
      </details>
    {/if}

    <svelte:element this={isNew ? 'div' : 'details'} class={isNew ? 'rq-wrap' : 'dsec'}>
      {#if !isNew}<summary>ตั้งค่าข้อกำหนด</summary>{/if}
      <div class="rq-form">
        <label class="fld"><span class="fl">ชื่อข้อกำหนด <em>*</em></span>
          <input bind:this={titleEl} bind:value={e.title} on:input={() => (err.title = '')} aria-invalid={!!err.title} placeholder="เช่น อบรม ISO 9001 Awareness, ความปลอดภัยในการใช้เครื่องจักร" />
          {#if err.title}<span class="ferr">{err.title}</span>{/if}
        </label>
        <div class="fld"><span class="fl">ชนิด</span>
          <div class="seg w-full">
            <button type="button" class:on={e.kind === 'course'} on:click={() => (e.kind = 'course')}>หลักสูตรอบรม</button>
            <button type="button" class:on={e.kind === 'doc'} on:click={() => (e.kind = 'doc')}>รับทราบเอกสาร</button>
          </div>
        </div>
        {#if e.kind === 'doc'}
          <label class="fld"><span class="fl">เอกสารที่ต้องรับทราบ <em>*</em></span>
            <select bind:this={docEl} bind:value={e.docCode} on:change={() => (err.doc = '')} aria-invalid={!!err.doc}><option value="">— เลือก —</option>{#each docs as d}<option value={d.code}>{d.code} · {d.name}</option>{/each}</select>
            {#if err.doc}<span class="ferr">{err.doc}</span>{/if}
            {#if e.docCode}<span class="fh">{docName(e.docCode)}</span>{/if}
          </label>
        {/if}
        <div class="fgrid">
          <label class="fld"><span class="fl">ใครต้องผ่าน</span>
            <select bind:value={e.targetType} on:change={() => { e.target = ''; err.target = '' }}>{#each Object.entries(TARGET) as [k, l]}<option value={k}>{l}</option>{/each}</select>
          </label>
          {#if e.targetType !== 'all'}
            <label class="fld"><span class="fl">{TARGET[e.targetType]} <em>*</em></span>
              {#if e.targetType === 'dept'}<select bind:this={targetEl} bind:value={e.target} on:change={() => (err.target = '')} aria-invalid={!!err.target}><option value="">— เลือก —</option>{#each DEPTS as d}<option value={d}>{DEPTNAME[d]}</option>{/each}</select>
              {:else if e.targetType === 'position'}<select bind:this={targetEl} bind:value={e.target} on:change={() => (err.target = '')} aria-invalid={!!err.target}><option value="">— เลือก —</option>{#each positions as p}<option value={p}>{p}</option>{/each}</select>
              {:else}<input bind:this={targetEl} bind:value={e.target} on:input={() => (err.target = '')} aria-invalid={!!err.target} placeholder="รหัสพนักงาน" />{/if}
              {#if err.target}<span class="ferr">{err.target}</span>{/if}
            </label>
          {/if}
        </div>
        {#if e.kind === 'course'}
          <button type="button" class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนตัวเลือกเพิ่มเติม' : 'ตัวเลือกเพิ่มเติม (อายุใบรับรอง คำค้นจับคู่ FM-HR-008)'}</button>
          {#if more || !isNew}
            <div class="fgrid">
              <label class="fld"><span class="fl">ต้องอบรมทบทวนทุก (เดือน)</span><input type="number" min="0" max="120" bind:value={e.validityMonths} /><span class="fh">0 = ไม่หมดอายุ</span></label>
              <label class="fld"><span class="fl">คำค้นจับคู่หลักสูตรใน FM-HR-008</span><input bind:value={e.keywords} placeholder="เช่น ISO 9001, awareness" /><span class="fh">คั่นด้วย , · ว่าง = นับเฉพาะที่บันทึกตรงตามข้อนี้</span></label>
            </div>
          {/if}
        {/if}
        {#if !isNew}<button class="link-danger" disabled={busy} on:click={() => save(true)}>ยกเลิกข้อกำหนดนี้</button>{/if}
      </div>
    </svelte:element>
    {#if formErr}<div class="merr">{formErr}</div>{/if}
  </div>

  {#if isNew || dirty}
    <footer class="dp-f">
      {#if dirty}<span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>{/if}
      <button class="btn-sec" disabled={busy} on:click={() => (isNew ? dispatch('close') : (e = { ...blank(), ...req }))}>{isNew ? 'ยกเลิก' : 'ยกเลิกการแก้ไข'}</button>
      <button class="btn-pri" disabled={busy} on:click={() => save(false)}>{busy ? 'กำลังบันทึก…' : isNew ? 'เพิ่มข้อกำหนด' : 'บันทึก'}</button>
    </footer>
  {/if}
</aside>

<style>
  .rq-form { display: flex; flex-direction: column; gap: 12px; }
  .rq-list { list-style: none; margin: 0; padding: 0; }
  .rq-list li + li { border-top: 1px solid var(--line); }
  .rq-list button { display: flex; align-items: center; gap: 8px; width: 100%; padding: 9px 2px; border: 0; background: none; font: inherit; text-align: left; cursor: pointer; }
  .rq-list button:hover { background: #F8FAFC; }
  .rq-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .rq-main b { font-size: 14px; font-weight: 500; color: var(--ink); }
  .rq-main span { font-size: 12.5px; color: var(--mut); }
</style>
