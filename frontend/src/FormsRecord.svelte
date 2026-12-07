<script>
  import { toViewable } from './lib/heic.js'
  import PdfView from './PdfView.svelte'
  import { needPdfJs } from './lib/pdfmode.js'
  // ใบบันทึกที่เปิดอยู่ (หน้ากว้าง): หัวใบ + ขั้นตอน + "ขั้นถัดไปของคุณ" + แผ่นแบบฟอร์ม + ข้างขวา (ไฟล์แนบ/QR/ประวัติ)
  //   กรอก → ส่งอนุมัติ → ลงนามตามขั้น (PIN) → อนุมัติแล้ว · ตีกลับ = ผู้จัดทำแก้แล้วส่งใหม่
  import { onDestroy, createEventDispatcher } from 'svelte'
  import { api, bytesToB64 } from './lib/api.js'
  import Icon from './Icon.svelte'
  import MyAccount from './MyAccount.svelte'
  import SignPad from './SignPad.svelte'
  import SignSlots from './SignSlots.svelte'
  import DecisionDialog from './DecisionDialog.svelte'
  import FormsPaper, { STATUS, blankFrom, tkey } from './FormsPaper.svelte'

  export let body
  export let me = null
  export let fresh = false // ใบร่างที่เพิ่งสร้าง: ออกโดยไม่ได้กรอกอะไร → ทิ้งให้อัตโนมัติ
  const dispatch = createEventDispatcher()

  let rec = null, schema = null, data = {}, dirty = false
  let msg = '', err = '', busy = false
  let places = [], lookups = {}, orig = null, showOriginal = true, fileInput

  $: isAdmin = me?.role === 'admin'
  $: mineRec = !!rec && (isAdmin || rec.preparedBy === me?.empCode)
  $: editable = !!rec && ['draft', 'returned'].includes(rec.status) && mineRec
  $: hasTemplate = !!schema?.template
  $: origOk = hasTemplate && orig?.usable === true
  $: neverSent = !!rec && rec.status === 'draft' && (rec.refNo || '').startsWith('DRAFT-') && !rec.submittedAt

  // ขั้นอนุมัติตาม approval_flow ของแบบฟอร์ม (เหมือน server: ขั้นแรกที่ยังไม่ผ่านนับจากการส่งครั้งล่าสุด)
  function flowOf(sc) {
    const f = (sc?.approval_flow || []).filter((x) => x.step !== 'submit')
    return f.length ? f : [{ step: 'approve', label: 'ผู้อนุมัติ' }]
  }
  function pendingStep(r, sc) {
    let passed = []
    for (const st of r?.steps || []) { if (st.action === 'submit' || st.action === 'return') passed = []; else if (st.action === 'pass') passed.push(st) }
    const flow = flowOf(sc)
    const cur = flow.find((f) => !passed.some((p) => p.step === f.step)) || flow[flow.length - 1]
    return { ...cur, idx: flow.indexOf(cur), prevActor: passed.length ? passed[passed.length - 1].actorCode : '' }
  }
  const flowLabel = (step) => (schema?.approval_flow || []).find((f) => f.step === step)?.label || ''
  const stepLabel = (s) => ({
    submit: 'ส่งอนุมัติ', return: 'ตีกลับ', cancel: 'ยกเลิก', amend: 'ขอแก้ไขบันทึก', import: 'นำเข้าจากเอกสารเดิม', create: 'สร้างบันทึก',
    pass: flowLabel(s.step) ? flowLabel(s.step) + ' ผ่าน' : s.step === 'approve' ? 'อนุมัติ' : 'ตรวจสอบผ่าน',
  }[s.action] || s.action)

  $: flow = flowOf(schema)
  $: pstep = rec && rec.status === 'approve' ? pendingStep(rec, schema) : null
  $: canSign = !!pstep && (me?.role === 'approver' || isAdmin) && (isAdmin || (rec.preparedBy !== me?.empCode && pstep.prevActor !== me?.empCode))
  $: lastOf = (a) => (rec?.steps || []).filter((s) => s.action === a).slice(-1)[0]
  $: lastReturn = rec && lastOf('return')
  // ขั้นตอนบนแถบด้านบน
  $: STEPS = ['กรอก', ...flow.map((f) => f.label || 'อนุมัติ'), 'เสร็จ']
  $: stepIdx = !rec ? -1 : ['draft', 'returned'].includes(rec.status) ? 0 : rec.status === 'approve' ? 1 + (pstep?.idx || 0) : rec.status === 'approved' ? STEPS.length : -1
  $: stCls = { draft: 'draft', approve: 'verify', approved: 'closed', returned: 'overdue', imported: 'open' }[rec?.status] || 'mut'

  // ขั้นถัดไป: ข้อความเดียว + ปุ่มที่ต้องกด
  $: next = !rec ? null
    : editable && rec.status === 'returned' ? { tone: 'act', text: `ถูกตีกลับโดย ${lastReturn?.actorName || 'ผู้อนุมัติ'} — แก้ตามเหตุผลนี้ แล้วกด “ลงนาม” ในช่องผู้จัดทำเพื่อส่งอีกครั้ง`, warn: lastReturn?.comment }
    : editable ? { tone: 'act', text: 'กรอกแบบฟอร์มด้านล่างให้ครบ แล้วกด “ลงนาม” ในช่องผู้จัดทำ (หรือ “ลงนามและส่งอนุมัติ” ที่แถบล่าง) · ระบบบันทึกร่างให้อัตโนมัติ' }
    : rec.status === 'returned' ? { tone: 'wait', text: `ตีกลับให้ ${rec.preparedName} แก้ไข`, warn: lastReturn?.comment }
    : rec.status === 'draft' ? { tone: 'wait', text: `ร่างของ ${rec.preparedName} — ยังไม่ได้ส่งอนุมัติ` }
    : canSign ? { tone: 'act', text: `ตรวจข้อมูลในใบ แล้วกด “ลงนาม” ในช่อง “${pstep.label || 'ผู้อนุมัติ'}” ด้านล่าง — ถ้าต้องแก้ ให้กด “ตีกลับ”`, sign: true }
    : rec.status === 'approve' ? { tone: 'wait', text: `รอ ${pstep?.label || 'ผู้อนุมัติ'} ลงนาม` }
    : rec.status === 'approved' ? { tone: 'ok', text: 'อนุมัติครบแล้ว · กด “พิมพ์ / PDF” เพื่อพิมพ์ได้', amend: mineRec }
    : rec.status === 'cancelled' ? { tone: 'mut', text: `ยกเลิกแล้ว${lastOf('cancel')?.comment ? ': ' + lastOf('cancel').comment : ''}` }
    : rec.status === 'superseded' ? { tone: 'mut', text: 'ใบนี้ถูกแทนที่ด้วยฉบับแก้ไขใหม่ — ดูฉบับอื่นได้ที่ “ประวัติ” ด้านข้าง' }
    : { tone: 'mut', text: STATUS[rec.status] || rec.status }

  async function checkOriginal(id) {
    orig = null
    try { const r = await fetch(`/api/forms/records/${id}/original/status`); orig = r.ok ? await r.json() : { usable: false, reason: '' } }
    catch (e) { orig = { usable: false, reason: '' } }
  }
  async function loadLookups(sc) {
    const srcs = new Set()
    for (const f of sc?.header_fields || []) if (f.source) srcs.add(f.source)
    for (const t of sc?.table_sections || []) for (const c of t.columns || []) if (c.source) srcs.add(c.source)
    if (!srcs.size) { lookups = {}; return }
    try { lookups = await api.formLookup([...srcs]) } catch (e) { lookups = {} }
  }
  async function openRec(b) {
    rec = b
    schema = b.schema
    data = b.data && Object.keys(b.data).length ? b.data : blankFrom(schema || {})
    for (const t of schema?.table_sections || []) if (!Array.isArray(data[tkey(t)])) data[tkey(t)] = []
    dirty = false
    if (schema?.template) checkOriginal(b.id); else orig = null
    api.formPlaces(b.formCode).then((p) => (places = p)).catch(() => (places = []))
    loadLookups(schema)
  }
  openRec(body)
  async function openId(id) {
    err = ''; msg = ''
    await leave(); left = false; fresh = false
    try { const b = await api.formGet(id); if (b.error) throw new Error(b.error); openRec(b) } catch (e) { err = e.message }
  }

  async function save(silent) {
    if (!rec || !editable) return true
    const { ok, body: b } = await api.formSave(rec.id, data)
    if (!ok) { if (!silent) err = b.error || 'บันทึกไม่ได้'; return false }
    dirty = false; fresh = false
    if (!silent) { msg = 'บันทึกร่างแล้ว'; err = '' }
    return true
  }
  const timer = setInterval(() => { if (dirty && editable) save(true) }, 30000)

  // ออกจากใบ: ร่างที่เพิ่งเปิดแล้วไม่ได้กรอกอะไร → ทิ้ง · มีการแก้ → บันทึกร่าง
  let left = false
  export async function leave() {
    if (left || !rec) return
    left = true
    if (fresh && !dirty && neverSent && !(rec.files || []).length) await api.formDiscard(rec.id).catch(() => {})
    else if (dirty && editable) await save(true)
    fresh = false
  }
  onDestroy(() => { clearInterval(timer); leave() })

  const changed = () => dispatch('changed')

  // ส่งอนุมัติ = ลงนามช่อง "ผู้จัดทำ" (ผู้ดูแล/ผู้อนุมัติเลือกลายเซ็นของผู้อื่นได้ — ต้องยืนยัน PIN)
  async function submitRec(signAs = '', pin = '') {
    err = ''; msg = ''; busy = true
    await save(true)
    const { ok, body: b } = await api.formSubmit(rec.id, signAs, pin)
    busy = false
    if (!ok) {
      const m = b.error || 'ส่งไม่สำเร็จ'
      if (b.staleForm) await openId(rec.id) // แบบฟอร์มออก Rev. ใหม่ระหว่างกรอก — โหลดใหม่ให้เห็นแถบย้ายฉบับ
      err = m
      return m
    }
    openRec(b); changed()
    msg = 'ลงนามผู้จัดทำและส่งอนุมัติแล้ว · เลขที่ ' + b.refNo
    scrollTop()
    return ''
  }
  async function upgradeRec() {
    err = ''
    await save(true)
    const { ok, body: b } = await api.formUpgrade(rec.id)
    if (!ok) { err = b.error || 'ย้ายฉบับไม่สำเร็จ'; return }
    await openRec(b)
    msg = `ย้ายไปแบบฟอร์ม ${b.formRev} แล้ว — ตรวจข้อมูลแล้วจึงส่ง`
  }
  async function discardDraft() {
    if (!confirm('ทิ้งใบร่างนี้? ข้อมูลที่กรอกไว้จะถูกลบ')) return
    const { ok, body: b } = await api.formDiscard(rec.id)
    if (!ok) { err = b.error || 'ทิ้งใบร่างไม่ได้'; return }
    fresh = false; dirty = false; left = true
    dispatch('close', { msg: 'ทิ้งใบร่างแล้ว' })
  }

  // ---- ช่องลงนามบนใบ: ผู้จัดทำ + ทุกขั้นใน approval_flow — กดช่อง → เลือกลายเซ็น (+PIN) → ลงนามทันที ----
  $: cycle = (() => {
    let passed = [], sub = null
    for (const st of rec?.steps || []) {
      if (st.action === 'submit') { passed = []; sub = st } else if (st.action === 'return') { passed = []; sub = null } else if (st.action === 'pass') passed.push(st)
    }
    return { sub, passed }
  })()
  const sigOf = (st) => st && { name: st.actorName, image: st.signature, at: st.at, byName: st.byName && st.byCode !== st.actorCode ? st.byName : '' }
  $: slots = !rec ? [] : [
    { key: 'submit', label: 'ผู้จัดทำ', signed: ['draft', 'returned'].includes(rec.status) ? null : sigOf(cycle.sub), action: editable && !rec.staleForm, wait: editable ? '' : 'รอผู้จัดทำส่ง' },
    ...flow.map((f) => {
      const done = cycle.passed.find((p) => p.step === f.step)
      return { key: f.step, label: f.label || 'ผู้อนุมัติ', signed: sigOf(done), action: !done && canSign && pstep?.step === f.step,
        wait: rec.status === 'approve' ? (pstep?.step === f.step ? `รอ${f.label || 'ผู้อนุมัติ'}` : 'รอขั้นก่อนหน้า') : 'ยังไม่ถึงขั้นนี้' }
    }),
  ]
  $: showSlots = !!rec && ['draft', 'returned', 'approve', 'approved'].includes(rec.status)
  let pad = null, showAccount = false // pad = slot ที่กำลังลงนาม
  function openPad(key) { pad = slots.find((s) => s.key === key) || null }
  const openSign = () => openPad(pstep?.step)
  async function padConfirm({ signAs, pin, comment }) {
    if (pad.key === 'submit') { const e = await submitRec(signAs, pin); if (!e) pad = null; return e }
    const { ok, body: b } = await api.formAct(rec.id, 'pass', comment, pin, signAs)
    if (!ok) return b.error || 'ลงนามไม่สำเร็จ'
    pad = null; openRec(b); changed()
    msg = 'ลงนามแล้ว — ลายเซ็นอยู่ในช่องลงนามและบนเอกสาร'
    return ''
  }

  // ---- ตีกลับ / ยกเลิก / ขอแก้ไข (ระบุเหตุผล) ----
  let deciding = ''
  const DECIDE = {
    return: { title: 'ตีกลับให้ผู้จัดทำแก้ไข', label: 'ตีกลับ', comment: 'เหตุผล / สิ่งที่ต้องแก้', danger: true },
    cancel: { title: 'ยกเลิกบันทึก', label: 'ยกเลิกบันทึก', comment: 'เหตุผลการยกเลิก', danger: true },
    amend: { title: 'ขอแก้ไขบันทึก', label: 'ขอแก้ไข', comment: 'เหตุผลที่ต้องแก้ไข' },
  }
  $: dd = deciding ? DECIDE[deciding] : null
  async function onDecide(ev) {
    const { comment, fail } = ev.detail
    const r = deciding === 'return' ? await api.formAct(rec.id, 'return', comment)
      : deciding === 'cancel' ? await api.formCancel(rec.id, comment) : await api.formAmend(rec.id, comment)
    if (!r.ok) { fail(r.body.error || 'ทำรายการไม่ได้'); return }
    const was = deciding
    deciding = ''
    openRec(r.body); changed()
    msg = { return: 'ตีกลับแล้ว', cancel: 'ยกเลิกบันทึกแล้ว', amend: 'เปิดฉบับแก้ไขแล้ว — แก้ข้อมูลแล้วส่งอนุมัติอีกครั้ง' }[was]
  }

  // ---- ไฟล์แนบ / พิมพ์ ----
  async function onFile(e) {
    let f = e.target.files?.[0]
    e.target.value = ''
    if (!f) return
    f = await toViewable(f)
    const buf = new Uint8Array(await f.arrayBuffer())
    const { ok, body: b } = await api.formFile(rec.id, f.name, bytesToB64(buf))
    if (!ok) { err = b.error || 'แนบไฟล์ไม่ได้'; return }
    fresh = false
    const keep = data, wasDirty = dirty
    const nb = await api.formGet(rec.id)
    rec = { ...rec, files: nb.files || [] } // คงข้อมูลที่กำลังกรอกไว้
    data = keep; dirty = wasDirty
    msg = `แนบ ${f.name} แล้ว`
  }
  async function getFile(f) {
    try {
      const b = await api.formFileBlob(f.id)
      const u = URL.createObjectURL(b); const a = document.createElement('a'); a.href = u; a.download = f.filename; a.click()
      setTimeout(() => URL.revokeObjectURL(u), 5000)
    } catch (e) { err = 'เปิดไฟล์ไม่ได้: ' + e.message }
  }
  // เปิดดูไฟล์แนบในแท็บใหม่: PDF/รูป เปิดตรง · Word/Excel แปลงเป็น PDF ก่อน · ชนิดอื่นดาวน์โหลด
  const VIEW_IMG = { jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', webp: 'image/webp', gif: 'image/gif' }
  const OFFICE = ['doc', 'docx', 'xls', 'xlsx']
  const canView = (f) => { const e = (f.filename || '').split('.').pop().toLowerCase(); return e === 'pdf' || !!VIEW_IMG[e] || OFFICE.includes(e) }
  // มือถือ: แสดงในหน้าต่างซ้อนในระบบ (แท็บใหม่ของ PDF บน Android จะกลายเป็นดาวน์โหลด)
  let pv = null // { name, url, img }
  function closePv() { if (pv?.url) URL.revokeObjectURL(pv.url); pv = null }
  async function viewFile(f) {
    const e = (f.filename || '').split('.').pop().toLowerCase()
    if (needPdfJs) {
      closePv(); pv = { name: f.filename, url: '', img: !!VIEW_IMG[e] }
      try {
        const b = OFFICE.includes(e) ? await api.formFilePdf(f.id) : await api.formFileBlob(f.id)
        if (pv?.name === f.filename) pv = { ...pv, url: URL.createObjectURL(new Blob([b], { type: VIEW_IMG[e] || 'application/pdf' })) }
      } catch (x) { closePv(); err = 'เปิดไฟล์ไม่ได้: ' + x.message }
      return
    }
    const w = window.open('', '_blank') // เปิดหน้าต่างก่อน await — กันเบราว์เซอร์บล็อกป๊อปอัป
    if (!w) { err = 'เบราว์เซอร์บล็อกหน้าต่างใหม่ — อนุญาตป๊อปอัปแล้วลองอีกครั้ง'; return }
    w.document.write('<p style="font-family:sans-serif;padding:24px;color:#555">กำลังเปิด ' + (f.filename || '').replace(/[<>&]/g, '') + (OFFICE.includes(e) ? ' (แปลงเป็น PDF ครู่หนึ่ง)' : '') + '…</p>')
    try {
      const b = OFFICE.includes(e) ? await api.formFilePdf(f.id) : await api.formFileBlob(f.id)
      const type = e === 'pdf' || OFFICE.includes(e) ? 'application/pdf' : VIEW_IMG[e]
      w.location.href = URL.createObjectURL(new Blob([b], { type }))
    } catch (x) { w.close(); err = 'เปิดไฟล์ไม่ได้: ' + x.message }
  }
  async function printRec() {
    if (dirty) await save(true)
    const html = await api.formPrint(rec.id)
    const w = window.open('', '_blank')
    if (!w) { err = 'เบราว์เซอร์บล็อกหน้าต่างพิมพ์'; return }
    w.document.write(html)
    w.document.close()
    w.focus()
    // รอฟอนต์ (Sarabun) และรูป (โลโก้/ลายเซ็น) โหลดครบก่อนสั่งพิมพ์
    const ready = Promise.all([
      w.document.fonts?.ready,
      ...[...w.document.images].map((im) => (im.complete ? null : new Promise((ok) => { im.onload = im.onerror = ok }))),
    ])
    Promise.race([ready, new Promise((ok) => setTimeout(ok, 2500))]).then(() => w.print())
  }

  let topEl
  const scrollTop = () => topEl?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  $: hasPeople = (schema?.table_sections || []).some((t) => tkey(t) === 'participants')
  $: showQr = hasPeople && ((rec?.checkinUrl && editable) || ['approve', 'approved'].includes(rec?.status))

  function onKey(k) {
    if (k.key !== 'Escape' || pad || dd || showAccount || document.querySelector('.sgbg')) return
    if (['INPUT', 'TEXTAREA', 'SELECT'].includes(k.target?.tagName)) { k.target.blur(); return }
    dispatch('close')
  }
</script>

<svelte:window on:keydown={onKey} />

{#if rec}
<div class="pg rv" bind:this={topEl}>
  <div class="rv-head">
    <button class="ibtn" aria-label="กลับไปรายการ" title="กลับไปรายการ" on:click={() => dispatch('close')}><Icon name="chevrons-left" size={20} /></button>
    <div class="min-w-0 flex-1">
      <div class="dp-ref"><span>{rec.refNo}</span><span class="stp s-{stCls}">{STATUS[rec.status] || rec.status}</span>{#if rec.revNo > 1}<span class="rv-rev">ฉบับแก้ครั้งที่ {rec.revNo}</span>{/if}</div>
      <h1 class="pg-title">{schema?.title || rec.title || rec.formCode}</h1>
      <p class="pg-sub">{rec.formCode} {rec.formRev || ''} · ผู้จัดทำ {rec.preparedName}{#if rec.preparedPosition} · {rec.preparedPosition}{/if}</p>
    </div>
    <button class="btn-sec" on:click={printRec}><Icon name="printer" size={16} /> <span class="rv-hide-s">พิมพ์ / PDF</span></button>
  </div>

  {#if stepIdx >= 0}
    <ol class="flow rv-flow" style="grid-template-columns: repeat({STEPS.length}, minmax(0, 1fr))">
      {#each STEPS as l, i}
        <li class:done={stepIdx > i} class:cur={stepIdx === i}><span class="fn">{#if stepIdx > i}<Icon name="check" size={13} />{:else}{i + 1}{/if}</span>{l}</li>
      {/each}
    </ol>
  {/if}

  <div class="rv-grid">
    <div class="rv-main">
      {#if msg}<div class="save-ok !mb-0">{msg}</div>{/if}

      <div class="nextbox t-{next.tone}">
        <div class="nb-l">{next.tone === 'ok' ? 'เสร็จสิ้น' : next.tone === 'act' ? 'ขั้นถัดไปของคุณ' : 'สถานะ'}</div>
        <div class="nb-t">{next.text}</div>
        {#if next.warn}<div class="nb-warn">เหตุผลที่ตีกลับ: {next.warn}</div>{/if}
        {#if rec.staleForm}
          <div class="nb-warn">ใบนี้กรอกบนแบบฟอร์ม <b>{rec.formRev}</b> แต่ฉบับใช้งานปัจจุบันคือ <b>{rec.currentFormRev}</b> — ต้องย้ายไปฉบับปัจจุบันก่อนจึงส่งได้ (ข้อมูลที่กรอกยังอยู่)</div>
          {#if editable}<button class="btn-pri" on:click={upgradeRec}><Icon name="refresh-cw" size={15} /> ย้ายไป {rec.currentFormRev}</button>{/if}
        {/if}
        {#if err}<div class="nb-warn" role="alert">{err}</div>{/if}
        {#if next.sign}
          <div class="flex gap-2 flex-wrap">
            <button class="btn-pri" on:click={openSign}><Icon name="pen-line" size={15} /> {pstep?.label ? pstep.label + ' — ลงนามผ่าน' : 'ลงนามอนุมัติ'}</button>
            <button class="btn-sec danger" on:click={() => (deciding = 'return')}>ตีกลับ</button>
          </div>
        {:else if next.amend}
          <button class="btn-sec" on:click={() => (deciding = 'amend')}><Icon name="pencil" size={15} /> ขอแก้ไขบันทึก</button>
        {/if}
      </div>

      {#if showSlots}<SignSlots {slots} title="ลงนาม" on:sign={(e) => openPad(e.detail)} />{/if}

      {#if schema && hasTemplate && orig && !orig.usable}
        <div class="rv-orig warn">
          <Icon name="alert-triangle" size={15} />
          <span>ยังแสดงบนเอกสารต้นฉบับ {schema.form_code} ไม่ได้ (ไฟล์ต้นฉบับเปลี่ยนไปจากที่ใช้วางตำแหน่งช่อง) — แสดงเป็นแบบฟอร์มมาตรฐานแทน พิมพ์ได้ตามปกติ
            {#if isAdmin}<br /><b>ผู้ดูแล:</b> ตรวจแม่แบบ {schema.form_code} → เปิดตัวอย่าง แล้วกดยืนยัน{/if}</span>
        </div>
      {:else if schema && hasTemplate}
        <div class="rv-orig">
          <Icon name="file-text" size={15} />
          <span class="rv-orig-t">{editable ? `กรอกด้านล่าง ระบบเติมลงต้นฉบับ ${schema.form_code} ${schema.form_rev} ให้ตอนแสดง/พิมพ์` : `เอกสารต้นฉบับ ${schema.form_code} ${schema.form_rev}`}</span>
          {#if origOk}
            {#if !editable}<button class="rv-lnk" on:click={() => (showOriginal = !showOriginal)}>{showOriginal ? 'ดูแบบฟอร์มกรอก' : 'ดูเอกสารต้นฉบับ'}</button>{/if}
            <a class="rv-lnk" href={`/api/forms/records/${rec.id}/original`} target="_blank" rel="noopener">เปิด PDF</a>
            <a class="rv-lnk" href={`/api/forms/records/${rec.id}/original?format=${schema.template.file}`}>ดาวน์โหลด .{schema.template.file}</a>
          {/if}
        </div>
      {/if}

      {#if schema && origOk && !editable && showOriginal}
        {#key rec.id + ':' + rec.status + ':' + (rec.steps || []).length}
          {#if needPdfJs}<div class="rv-pdfv"><PdfView src={`/api/forms/records/${rec.id}/original`} title="เอกสารต้นฉบับ" /></div>
          {:else}<iframe class="rv-iframe" title="เอกสารต้นฉบับ" src={`/api/forms/records/${rec.id}/original#view=FitH`}></iframe>{/if}
        {/key}
      {:else if schema && hasTemplate && !orig && !editable}
        <div class="loadwrap"><span class="spin"></span><p class="text-mut text-[13px]">กำลังเตรียมเอกสารต้นฉบับ…</p></div>
      {:else if schema}
        <FormsPaper {schema} {rec} {editable} {places} {lookups} bind:data bind:dirty on:edit={() => (msg = '')} on:err={(e) => (err = e.detail)} />
      {:else}
        <div class="merr">ไม่พบโครงแบบฟอร์มของใบนี้</div>
      {/if}
    </div>

    <aside class="rv-side">
      <details class="dsec" open>
        <summary>ไฟล์แนบ{#if (rec.files || []).length}<span class="lt-n">{rec.files.length}</span>{/if}</summary>
        {#if (rec.files || []).length}
          <ul class="rv-files">{#each rec.files as f}<li class="rv-f"><button title="ดาวน์โหลด" on:click={() => getFile(f)}><Icon name="download" size={14} /> <span>{f.filename}</span></button>{#if canView(f)}<button class="rv-view" title="เปิดดูในแท็บใหม่" on:click={() => viewFile(f)}><Icon name="eye" size={14} /> เปิดดู</button>{/if}</li>{/each}</ul>
        {:else}<p class="dtext text-mut">ไม่มีไฟล์แนบ</p>{/if}
        {#if editable}<button class="btn-sec mt-2" on:click={() => fileInput.click()}><Icon name="upload" size={15} /> แนบไฟล์</button><input bind:this={fileInput} type="file" class="hidden" on:change={onFile} />{/if}
      </details>

      {#if showQr}
        <details class="dsec" open={editable}>
          <summary>QR เช็คอินผู้เข้าอบรม</summary>
          <div class="w-32">{@html rec.checkinQr || ''}</div>
          <div class="text-[12px] text-mut break-all mt-1">{rec.checkinUrl || ''}</div>
        </details>
      {/if}

      <details class="dsec" open={!editable}>
        <summary>ประวัติการอนุมัติ{#if (rec.steps || []).length}<span class="lt-n">{rec.steps.length}</span>{/if}</summary>
        {#if (rec.steps || []).length}
          <ul class="hist">
            {#each rec.steps as s}
              <li class="h-{s.action}"><span class="h-when">{s.at?.slice(0, 16).replace('T', ' ')}</span><span><b>{stepLabel(s)}</b> · {s.actorName}{#if s.byName} <span class="text-mut">(ลงนามแทนโดย {s.byName})</span>{/if}</span>
                {#if s.signature}<img class="rv-sig" src={s.signature} alt="ลายเซ็น {s.actorName}" />{/if}{#if s.comment}<span class="text-mut">“{s.comment}”</span>{/if}</li>
            {/each}
          </ul>
        {:else}<p class="dtext text-mut">ยังไม่ได้ส่งอนุมัติ</p>{/if}
        {#if (rec.history || []).length > 1}
          <div class="rv-vers"><span class="fl">ฉบับอื่นของบันทึกนี้</span>
            {#each rec.history as h}<button class:on={h.id === rec.id} disabled={h.id === rec.id} on:click={() => openId(h.id)}>{h.refNo} ครั้งที่ {h.revNo} · {STATUS[h.status] || h.status}</button>{/each}
          </div>
        {/if}
      </details>

      {#if !['cancelled', 'imported', 'superseded', 'approved'].includes(rec.status) && mineRec}
        {#if neverSent}<button class="link-danger" on:click={discardDraft}>ทิ้งใบร่างนี้</button>
        {:else}<button class="link-danger" on:click={() => (deciding = 'cancel')}>ยกเลิกบันทึกนี้</button>{/if}
      {/if}
    </aside>
  </div>

  {#if editable}
    <div class="rv-bar">
      <span class="rv-state" class:dirty>{dirty ? 'มีการแก้ไขที่ยังไม่บันทึก' : fresh ? 'ใบใหม่ — ออกโดยไม่กรอก ระบบจะไม่เก็บไว้' : 'บันทึกร่างแล้ว'}</span>
      <button class="btn-sec" disabled={busy} on:click={() => save(false)}><Icon name="save" size={15} /> บันทึกร่าง</button>
      <button class="btn-pri" disabled={busy || rec.staleForm} on:click={() => openPad('submit')}><Icon name="pen-line" size={15} /> {busy ? 'กำลังส่ง…' : rec.status === 'returned' ? 'ลงนามและส่งอีกครั้ง' : 'ลงนามและส่งอนุมัติ'}</button>
    </div>
  {/if}
</div>
{/if}

{#if pad}
  <SignPad
    title={pad.key === 'submit' ? 'ลงนามผู้จัดทำและส่งอนุมัติ' : `ลงนามช่อง “${pad.label}”`}
    subtitle="{rec.refNo} · {rec.title || schema?.title || rec.formCode}"
    slotLabel={pad.label}
    confirmLabel={pad.key === 'submit' ? 'ลงนามและส่ง' : 'ลงนาม'}
    pinAlways={pad.key !== 'submit'}
    withComment={pad.key !== 'submit'}
    allowNoImage
    onConfirm={padConfirm}
    on:setup={() => { const k = pad.key; pad = null; showAccount = k }}
    on:close={() => (pad = null)} />
{/if}
{#if showAccount}
  <MyAccount {me} focusSign on:close={() => { const k = showAccount; showAccount = false; openPad(k) }} on:signature={(e) => { if (e.detail.has) { const k = showAccount; showAccount = false; openPad(k) } }} />
{/if}
{#if dd}
  <DecisionDialog title={dd.title} message="{rec.refNo} · {rec.title || schema?.title || rec.formCode}" {me} commentLabel={dd.comment} commentRequired
    withPin={false} confirmLabel={dd.label} danger={!!dd.danger} on:confirm={onDecide} on:cancel={() => (deciding = '')} />
{/if}

{#if pv}
  <div class="pv-bg" role="dialog" aria-modal="true" aria-label={pv.name}>
    <div class="pv-h"><b>{pv.name}</b><button class="mbtn gh" on:click={closePv} aria-label="ปิด"><Icon name="x" size={16} /></button></div>
    <div class="pv-body">
      {#if !pv.url}<div class="loadwrap !py-10"><span class="spin"></span><p class="mnote">กำลังเปิดไฟล์…</p></div>
      {:else if pv.img}<img src={pv.url} alt={pv.name} class="pv-img" />
      {:else}<PdfView src={pv.url} title={pv.name} />{/if}
    </div>
  </div>
{/if}

<style>
  .rv-head { display: flex; align-items: flex-start; gap: 10px; }
  .rv-head .pg-title { margin-top: 2px; }
  .rv-rev { font-weight: 400; }
  .rv-flow { max-width: 760px; }
  .rv-grid { display: grid; grid-template-columns: minmax(0, 1fr) 300px; gap: 16px; align-items: start; }
  .rv-main { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .rv-side { display: flex; flex-direction: column; gap: 12px; position: sticky; top: 16px; background: #fff; border: 1px solid var(--line); border-radius: var(--r); padding: 12px; min-width: 0; }
  .rv-side .dsec { border: 0; padding: 0; border-bottom: 1px solid var(--line); border-radius: 0; }
  .rv-side .dsec:last-of-type { border-bottom: 0; }
  .rv-side .dsec[open] { padding-bottom: 12px; }
  .rv-side .lt-n { font-size: 12px; font-weight: 500; padding: 0 7px; border-radius: 999px; background: var(--canvas); color: var(--mut); }
  .rv-files { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .rv-files button { display: flex; align-items: center; gap: 6px; width: 100%; border: 0; background: none; padding: 6px 4px; border-radius: 8px; font: inherit; font-size: 13.5px; color: var(--brand); text-align: left; cursor: pointer; }
  .rv-files button span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .rv-files button:hover { background: var(--canvas); }
  .rv-files .rv-f { display: flex; align-items: center; gap: 4px; }
  .rv-files .rv-f > button:first-child { flex: 1; min-width: 0; }
  .rv-pdfv { display: flex; flex-direction: column; min-height: 70vh; }
  .pv-bg { position: fixed; inset: 0; z-index: 80; background: #fff; display: flex; flex-direction: column; }
  .pv-h { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-bottom: 1px solid var(--line); }
  .pv-h b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; font-weight: 600; }
  .pv-h .mbtn { margin: 0; padding: 8px 10px; }
  .pv-body { flex: 1; min-height: 0; display: flex; flex-direction: column; padding: 8px; }
  .pv-img { max-width: 100%; margin: 0 auto; }
  .rv-files .rv-view { width: auto; flex-shrink: 0; white-space: nowrap; color: var(--mut); font-size: 13px; }
  .hist .h-return b, .hist .h-cancel b { color: var(--danger); }
  .hist .h-pass b { color: var(--ok); }
  .rv-sig { display: block; max-height: 40px; max-width: 150px; margin: 2px 0; }
  .rv-vers { display: flex; flex-direction: column; gap: 4px; margin-top: 12px; }
  .rv-vers button { text-align: left; border: 1px solid var(--line); border-radius: 8px; background: #fff; padding: 6px 10px; font: inherit; font-size: 13px; color: var(--brand); cursor: pointer; }
  .rv-vers button.on { background: var(--brand-light); color: var(--ink); cursor: default; }
  .rv-orig { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 12px; border: 1px solid #C9DAF4; background: #F5F8FE; border-radius: 10px; font-size: 13.5px; color: var(--ink); }
  .rv-orig.warn { align-items: flex-start; border-color: #f0d9a8; background: #fff6e0; color: #7a5200; line-height: 1.6; }
  .rv-orig-t { flex: 1 1 240px; min-width: 0; }
  .rv-lnk { border: 0; background: none; padding: 0; font: inherit; font-size: 13.5px; color: var(--brand); text-decoration: underline; cursor: pointer; }
  .rv-iframe { width: 100%; height: 80vh; border: 1px solid var(--line); border-radius: var(--r); background: #fff; }
  .rv-bar { position: sticky; bottom: 0; z-index: 5; display: flex; align-items: center; justify-content: flex-end; gap: 8px; flex-wrap: wrap; padding: 12px 16px; background: #fff; border: 1px solid var(--line); border-radius: var(--r); box-shadow: 0 -6px 20px rgba(16, 24, 40, .08); }
  .rv-state { margin-right: auto; font-size: 13px; color: var(--mut); }
  .rv-state.dirty { color: var(--warn); }
  .stp.s-draft { background: #EEF1F5; color: var(--mut); }
  .stp.s-verify { background: #FDF3E1; color: var(--warn); }
  .stp.s-mut { background: var(--canvas); color: var(--faint); }
  .nextbox.t-mut { opacity: .9; }
  @media (max-width: 1199px) {
    .rv-grid { grid-template-columns: minmax(0, 1fr); }
    .rv-side { position: static; }
  }
  @media (max-width: 760px) {
    .rv-hide-s { display: none; }
    .rv-bar { margin: 0 -4px; padding-bottom: calc(12px + env(safe-area-inset-bottom)); }
    .rv-state { flex-basis: 100%; }
    .rv-bar .btn-sec, .rv-bar .btn-pri { flex: 1; justify-content: center; }
    .rv-flow { font-size: 11.5px; }
  }
</style>
