<script>
  import { toViewable } from './lib/heic.js'
  // QC — ใบตรวจสอบคุณภาพต่อ Lot (ISO 9001:2015 ข้อ 8.6 / 8.7 · QP-QC-001, QP-QC-002)
  //   รายการแบบตาราง + แท็บสถานะ + แผงขวา (ดู/บันทึกผล/สร้างใบใหม่/ตั้งค่า) ตามแบบหน้า CAR/PAR
  //   ขั้นตอน: บันทึกผล (สุ่ม 2 ตัวอย่าง) → ส่งตรวจทาน (ออกเลข FM-QC-xxx-ปี-ลำดับ) → อนุมัติ/ส่งกลับ · ไม่ผ่าน → ตรวจซ้ำ (ใบใหม่เชื่อมใบเดิม)
  //   ผลบนหน้านี้เป็นการคำนวณล่วงหน้าเพื่อแสดงทันที — server ตัดสินผลจริงทุกครั้งที่บันทึก (api/src/qc.rs)
  import { onMount, tick, createEventDispatcher } from 'svelte'
  import { api, qcFileUrl, bytesToB64 } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DecisionDialog from './DecisionDialog.svelte'
  import QcSettings from './QcSettings.svelte'
  import Icon from './Icon.svelte'
  export let me = null
  export let focus = '' // เลขที่ใบตรวจที่ต้องเปิดทันที (จากงานของฉัน/กระดิ่ง)
  const dispatch = createEventDispatcher() // eslint-disable-line no-unused-vars — คงไว้ตามที่ App ฟัง on:goto

  const STATUS = { draft: 'ร่าง', review: 'รอตรวจทาน', returned: 'ส่งกลับแก้ไข', approved: 'อนุมัติแล้ว', cancelled: 'ยกเลิก' }
  const RESULT = { pass: 'ผ่าน', fail: 'ไม่ผ่าน', incomplete: 'ยังตรวจไม่ครบ', '': 'ยังไม่ได้ตรวจ' }
  const EVENT = { create: 'สร้างใบตรวจ', save: 'บันทึกผล', submit: 'ส่งตรวจทาน', approve: 'อนุมัติ', return: 'ส่งกลับแก้ไข', cancel: 'ยกเลิก',
    retest: 'เปิดใบตรวจซ้ำ', retest_of: 'ตรวจซ้ำจาก', file_add: 'แนบไฟล์', file_delete: 'ลบไฟล์' }
  const STEPS = ['บันทึกผล', 'ตรวจทาน', 'อนุมัติ']
  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)

  let meta = null, list = [], summary = null, loading = true, err = ''
  let tab = '', q = '', fProduct = ''
  async function load() {
    loading = !meta; err = ''
    try {
      const [m, l, s] = await Promise.all([meta ? Promise.resolve(meta) : api.qcMeta(), api.qcList(), api.qcSummary()])
      if (m.error || l.error || s.error) throw new Error(m.error || l.error || s.error)
      meta = m; list = l; summary = s
      if (!tab) tab = s.tasks?.length ? 'mine' : 'open'
      if (focus) {
        const x = list.find((y) => y.refNo === focus || String(y.id) === String(focus))
        focus = ''
        if (x) { tab = 'all'; openDetail(x.id) }
      }
    } catch (e) { err = 'โหลดข้อมูลไม่สำเร็จ: ' + e.message }
    loading = false
  }
  onMount(load)

  $: products = meta?.products || []
  $: prodByKey = Object.fromEntries(products.map((p) => [p.key, p]))
  $: activeSources = (meta?.sources || []).filter((x) => x.active)
  $: taskIds = new Set((summary?.tasks || []).map((t) => t.id))
  $: taskKind = Object.fromEntries((summary?.tasks || []).map((t) => [t.id, t.kind]))

  // ---- แท็บสถานะ (ใช้สถานะจริงของใบตรวจ) ----
  const isFail = (x) => ['review', 'approved'].includes(x.status) && x.result === 'fail'
  $: TABS = [
    ['mine', 'งานของฉัน', (x) => taskIds.has(x.id)],
    ['open', 'ร่าง/ส่งกลับ', (x) => ['draft', 'returned'].includes(x.status)],
    ['review', 'รอตรวจทาน', (x) => x.status === 'review'],
    ['fail', 'ไม่ผ่าน', isFail],
    ['approved', 'อนุมัติแล้ว', (x) => x.status === 'approved'],
    ['all', 'ทั้งหมด', () => true],
  ]
  $: needle = q.trim().toLowerCase()
  $: base = list.filter((x) => (!fProduct || x.product === fProduct)
    && (!needle || [x.refNo, x.lot, x.poNo, x.sourceName, x.inspectorName, x.productName].some((y) => (y || '').toLowerCase().includes(needle))))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = tab ? base.filter((TABS.find(([k]) => k === tab) || TABS[5])[2]).sort((a, b) => Number(a.status === 'cancelled') - Number(b.status === 'cancelled')) : []
  $: prodCount = Object.fromEntries(products.map((p) => [p.key, list.filter((x) => x.product === p.key && x.status !== 'cancelled').length]))

  // ---- ตัดสินผลล่วงหน้า (เหมือน server) ----
  const milli = (t) => { const s = String(t ?? '').trim(); if (!/^\d+(\.\d+)?$/.test(s)) return null; return Math.round(Number(s) * 1000) }
  function judge(it, r) {
    if (!r) return ''
    const spec = (r.spec || '').trim(), value = (r.value || '').trim(), choice = (r.choice || '').trim(), man = r.manual || ''
    if (it.kind === 'diameter') {
      if (!spec || !value) return ''
      const v = milli(value), n = milli(spec)
      if (v == null || n == null) return 'error'
      return Math.abs(v - n) <= Math.round(it.tol * 1000) ? 'pass' : 'fail'
    }
    if (it.kind === 'weight') {
      if (!spec || !value) return ''
      const t = milli(spec), a = milli(value)
      if (t == null || a == null || t === 0) return 'error'
      return Math.abs(a - t) <= Math.round(it.tol * 1000) ? 'pass' : 'fail'
    }
    if (it.kind === 'choice') { if (!choice) return ''; return it.passOpt ? (choice === it.passOpt ? 'pass' : 'fail') : man }
    if (it.kind === 'judge') return man
    if (it.kind === 'zinc') return value ? man : ''
    return ''
  }
  const itemRes = (rs) => rs.includes('fail') ? 'fail' : rs.length === (meta?.samples || 2) && rs.every((x) => x === 'pass') ? 'pass' : ''
  const manualKind = (it) => it.kind === 'judge' || it.kind === 'zinc' || (it.kind === 'choice' && !it.passOpt)

  // ---- แผงขวา: mode = view | create | settings ----
  let mode = '', d = null, sm = {}, hdr = {}, dirty = false, busy = false, msg = '', dErr = ''
  let ask = '' // ยืนยันในกล่องขั้นถัดไป: submit | approve | retest
  let deciding = '' // return | cancel → DecisionDialog (ต้องระบุเหตุผล)
  const rk = (key, n) => key + '|' + n
  const SAMPLES = () => Array.from({ length: meta?.samples || 2 }, (_, i) => i + 1)
  const blankRow = () => ({ spec: '', value: '', choice: '', text: '', manual: '', note: '' })
  function setDetail(x, keepRows = false) {
    d = x; mode = 'view'; ask = ''
    if (!keepRows) {
      const m = {}
      for (const it of prodByKey[x.product]?.items || []) for (const n of SAMPLES()) m[rk(it.key, n)] = blankRow()
      for (const r of x.rows || []) m[rk(r.itemKey, r.sample)] = { spec: r.spec, value: r.value, choice: r.choice, text: r.text, manual: r.manual, note: r.note }
      sm = m; dirty = false
      hdr = { sourceId: x.sourceId, lot: x.lot, poNo: x.poNo, qty: x.qty, inspectDate: x.inspectDate, note: x.note }
    }
  }
  async function openDetail(id) {
    if (mode === 'view' && dirty && d?.id !== id && !confirm('ยังไม่ได้บันทึกผลที่แก้ไข — ทิ้งการแก้ไขแล้วเปิดใบอื่น?')) return
    msg = ''; dErr = ''
    const r = await api.qcGet(id)
    if (r.error) { err = r.error; return }
    setDetail(r.inspection)
  }
  function closePanel() {
    if (mode === 'view' && dirty && !confirm('ยังไม่ได้บันทึกผลที่แก้ไข — ปิดโดยไม่บันทึก?')) return
    mode = ''; d = null; dirty = false; ask = ''
  }
  $: prod = d ? prodByKey[d.product] : null
  $: liveRes = d && prod ? Object.fromEntries(prod.items.map((it) => {
    const rs = SAMPLES().map((n) => judge(it, sm[rk(it.key, n)]))
    return [it.key, { per: rs, item: rs.includes('error') ? 'error' : itemRes(rs) }]
  })) : {}
  $: doneN = prod ? prod.items.filter((it) => ['pass', 'fail'].includes(liveRes[it.key]?.item)).length : 0
  $: editable = mode === 'view' && !!d?.can?.edit
  function touch() { dirty = true; sm = sm }
  function setSpecAll(key, v) { for (const n of SAMPLES()) sm[rk(key, n)].spec = v; touch() }
  function setManual(key, n, v) { const r = sm[rk(key, n)]; r.manual = r.manual === v ? '' : v; touch() }
  function setChoice(key, n, v) { const r = sm[rk(key, n)]; r.choice = r.choice === v ? '' : v; touch() }
  const filesOf = (key, n) => (d?.files || []).filter((f) => f.itemKey === key && f.sample === n)
  const isImg = (f) => /\.(jpe?g|png|webp|gif)$/i.test(f.filename)
  function jump(key) { document.getElementById('qi-' + key)?.scrollIntoView({ behavior: 'smooth', block: 'start' }) }

  function payloadRows() {
    const out = []
    for (const [k, r] of Object.entries(sm)) {
      if (!Object.values(r).some((v) => String(v || '').trim())) continue
      const [itemKey, n] = k.split('|')
      out.push({ itemKey, sample: Number(n), ...r })
    }
    return out
  }
  function done(r, text, keepRows = false) {
    if (!r.ok) { dErr = r.body.error || 'ไม่สำเร็จ'; return false }
    dErr = ''; setDetail(r.body.inspection, keepRows); msg = text; load(); return true
  }
  async function save(silent = false) {
    busy = true
    const r = await api.qcSave(d.id, { version: d.version, header: hdr, rows: payloadRows() })
    busy = false
    return done(r, silent ? '' : 'บันทึกแล้ว · ผล ' + RESULT[r.body?.inspection?.result || 'incomplete'])
  }
  async function askSubmit() {
    if (dirty && !(await save(true))) return
    if (d.gaps?.length) { dErr = 'ยังส่งไม่ได้ — กรอกรายการที่ขาดตามกรอบ “ขั้นถัดไปของคุณ” ก่อน'; return }
    ask = 'submit'
  }
  async function doAsk() {
    const what = ask
    ask = ''; busy = true
    let r
    if (what === 'submit') r = await api.qcSubmit(d.id, d.version)
    else if (what === 'approve') r = await api.qcReview(d.id, d.version, 'approve', '')
    else if (what === 'retest') r = await api.qcRetest(d.id)
    busy = false
    if (!r) return
    done(r, !r.ok ? '' : what === 'submit' ? `ส่งตรวจทานแล้ว · เลขที่ ${r.body.inspection.refNo}`
      : what === 'approve' ? 'อนุมัติแล้ว' : `เปิดใบตรวจซ้ำ ${r.body.inspection.refNo} แล้ว — บันทึกผลตัวอย่างใหม่ได้เลย`)
  }
  async function onDecide(ev) {
    const { comment, fail } = ev.detail
    const r = deciding === 'return' ? await api.qcReview(d.id, d.version, 'return', comment) : await api.qcCancel(d.id, d.version, comment)
    if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); return }
    const was = deciding
    deciding = ''
    done(r, was === 'return' ? 'ส่งกลับให้ผู้ตรวจแก้ไขแล้ว' : 'ยกเลิกใบตรวจแล้ว')
  }
  async function upload(e, key, n) {
    const files = [...(e.target.files || [])]
    e.target.value = ''
    for (let f of files) {
      f = await toViewable(f)
      if (f.size > 50 * 1024 * 1024) { dErr = `${f.name} ใหญ่เกิน 50MB`; continue }
      busy = true
      const data = bytesToB64(new Uint8Array(await f.arrayBuffer()))
      const r = await api.qcFileAdd(d.id, { itemKey: key, sample: n, filename: f.name, data })
      busy = false
      // เก็บค่าที่ยังไม่บันทึกไว้ — อัปเดตเฉพาะรายการไฟล์และ version
      if (!done(r, `แนบ ${f.name} แล้ว`, true)) return
    }
  }
  async function removeFile(f) {
    if (!confirm(`ลบไฟล์ ${f.filename}?`)) return
    busy = true
    const r = await api.qcFileDelete(f.id)
    busy = false
    done(r, 'ลบไฟล์แล้ว', true)
  }

  $: stepIdx = !d ? -1 : d.status === 'approved' ? 3 : d.status === 'review' ? 1 : 0
  $: mine = d && d.inspectorCode === me?.empCode
  $: next = !d ? null
    : d.status === 'cancelled' ? { tone: 'mut', text: `ยกเลิกแล้ว: ${d.cancelReason || '—'}` }
    : d.status === 'approved' && d.result === 'pass' ? { tone: 'ok', text: `ผ่าน · อนุมัติโดย ${d.reviewerName || '—'}${d.reviewedAt ? ' เมื่อ ' + fmtWhen(d.reviewedAt) : ''}` }
    : d.status === 'approved' && d.can?.retest ? { tone: 'act', text: `ไม่ผ่าน: ${d.failItems || '—'} · สุ่มตัวอย่างใหม่แล้วเปิดใบตรวจซ้ำ (ผลของใบนี้คงเดิม)${d.children?.length ? ` · มีใบตรวจซ้ำแล้ว ${d.children.length} ใบ` : ''}`, retest: true }
    : d.status === 'approved' ? { tone: 'mut', text: `ไม่ผ่าน: ${d.failItems || '—'} · อนุมัติโดย ${d.reviewerName || '—'}` }
    : d.can?.review ? { tone: 'act', text: `ตรวจทานผล: ${RESULT[d.result]}${d.result === 'fail' ? ' (' + d.failItems + ')' : ''} — ถูกต้องให้อนุมัติ ถ้าต้องแก้ให้ส่งกลับ`, review: true }
    : d.status === 'review' ? { tone: 'wait', text: mine ? 'รอหัวหน้า QC (ผู้อนุมัติ) ตรวจทาน — ผู้ตรวจอนุมัติใบของตนเองไม่ได้' : 'รอผู้อนุมัติตรวจทาน' }
    : d.can?.submit && d.gaps?.length ? { tone: 'act', text: `บันทึกผลให้ครบ: ${d.gaps.join(' · ')} แล้วกด “ส่งตรวจทาน”`, submit: true }
    : d.can?.submit ? { tone: 'act', text: `บันทึกผลครบแล้ว (${RESULT[d.result]}) ส่งให้หัวหน้า QC ตรวจทานได้เลย`, submit: true }
    : { tone: 'wait', text: `รอ ${d.inspectorName || 'ผู้ตรวจ'} บันทึกผล` }
  const ASK = {
    submit: (x) => `ส่งใบตรวจ Lot ${x.lot} ให้หัวหน้า QC ตรวจทาน? ระบบออกเลขที่ ${x.formCode} ให้ตอนส่งครั้งแรก`,
    approve: (x) => `อนุมัติใบตรวจ ${x.refNo} · ผล ${RESULT[x.result]}?`,
    retest: (x) => `เปิดใบตรวจซ้ำสำหรับ Lot ${x.lot}? (สุ่มตัวอย่างใหม่ · ผลของ ${x.refNo} คงเดิม)`,
  }

  // ---- สร้างใบตรวจ (แผงขวา) ----
  let c = null, cErr = '', lotErr = '', srcErr = '', cMore = false, lotEl
  function openCreate() {
    if (mode === 'view' && dirty && !confirm('ยังไม่ได้บันทึกผลที่แก้ไข — ทิ้งการแก้ไข?')) return
    d = null; dirty = false
    c = { product: fProduct || products[0]?.key || '', sourceId: activeSources[0]?.id || 0, lot: '', poNo: '', qty: '', inspectDate: today(), note: '' }
    cErr = ''; lotErr = ''; srcErr = ''; cMore = false; mode = 'create'
    tick().then(() => lotEl?.focus())
  }
  async function create() {
    srcErr = c.sourceId ? '' : 'กรุณาเลือกแหล่งที่มา'
    lotErr = c.lot.trim() ? '' : 'กรุณาระบุเลข Lot'
    if (!c.product) { cErr = 'กรุณาเลือกสินค้า'; return }
    if (lotErr) { lotEl?.focus(); return }
    if (srcErr) return
    busy = true
    const r = await api.qcCreate({ ...c, sourceId: Number(c.sourceId) })
    busy = false
    if (!r.ok) { cErr = r.body.error || 'สร้างไม่สำเร็จ'; return }
    c = null; setDetail(r.body.inspection); msg = `สร้างใบตรวจ ${r.body.inspection.refNo} แล้ว — กรอกผลทีละหัวข้อด้านล่าง`; tab = 'open'; load()
  }

  function onKey(k) { if (k.key === 'Escape' && !deciding && mode) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ตรวจสอบคุณภาพ (QC)</h1>
      <p class="pg-sub pg-flow">เลือก Lot → กรอกผล 2 ตัวอย่าง → ส่งตรวจทาน → อนุมัติ</p>
    </div>
    <div class="pg-act">
      {#if meta?.canAdmin}<button class="btn-sec" on:click={() => { if (mode !== 'view' || !dirty || confirm('ทิ้งการแก้ไขที่ยังไม่บันทึก?')) { d = null; dirty = false; mode = 'settings' } }}><Icon name="settings" size={16} /> ตั้งค่า</button>{/if}
      {#if meta?.canCreate}<button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> บันทึกผลตรวจ</button>{/if}
    </div>
  </div>

  {#if summary}
    <div class="kcards">
      <button class="kcard" class:on={tab === 'all'} on:click={() => (tab = 'all')}><span class="kc-ic"><Icon name="clipboard-check" size={19} /></span><b>{summary.qc.total}</b><span>ใบตรวจทั้งหมด · เดือนนี้ {summary.qc.thisMonth}</span></button>
      <button class="kcard" class:on={tab === 'open'} on:click={() => (tab = 'open')}><span class="kc-ic"><Icon name="pencil" size={19} /></span><b>{summary.qc.open}</b><span>ร่าง/ส่งกลับ ค้างบันทึก</span></button>
      <button class="kcard {summary.qc.review ? 'k-amber' : ''}" class:on={tab === 'review'} on:click={() => (tab = 'review')}><span class="kc-ic"><Icon name="clock" size={19} /></span><b>{summary.qc.review}</b><span>รอตรวจทาน</span></button>
      <button class="kcard {summary.qc.fail ? 'k-red' : ''}" class:on={tab === 'fail'} on:click={() => (tab = 'fail')}><span class="kc-ic"><Icon name="alert-triangle" size={19} /></span><b>{summary.qc.fail}</b><span>ไม่ผ่าน (NG)</span></button>
    </div>
  {/if}

  <div class="split qc-split {mode ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาเลขที่ Lot ใบสั่งซื้อ แหล่งที่มา ผู้ตรวจ" aria-label="ค้นหาใบตรวจ QC" /></label>
        <select class="lsel" bind:value={fProduct} aria-label="ประเภทสินค้า">
          <option value="">ทุกสินค้า</option>
          {#each products as p}<option value={p.key}>{p.name} ({prodCount[p.key] || 0})</option>{/each}
        </select>
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="clipboard-check" size={38} stroke={1.5} />
          <p>{needle || fProduct ? 'ไม่พบใบตรวจที่ตรงกับคำค้น' : !list.length ? 'ยังไม่มีใบตรวจ — กด “บันทึกผลตรวจ” เพื่อเริ่ม Lot แรก' : tab === 'mine' ? 'ไม่มีงาน QC ที่รอคุณ' : 'ไม่มีใบตรวจในแท็บนี้'}</p></div>
      {:else}
        <table class="dtable">
          <thead><tr><th>เลขที่</th><th>สินค้า · Lot</th><th class="c-who">ผู้ตรวจ</th><th class="c-due">วันที่ตรวจ</th><th>ผล</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as x (x.id)}
              <tr class:sel={d?.id === x.id} tabindex="0" on:click={() => openDetail(x.id)} on:keydown={(k) => k.key === 'Enter' && openDetail(x.id)}>
                <td class="c-ref"><span class="ref">{x.refNo}</span>{#if x.parentRef}<span class="sub">ตรวจซ้ำจาก {x.parentRef}</span>{/if}</td>
                <td class="c-title"><span class="t">{x.productName} · Lot {x.lot}</span><span class="s">{x.sourceName}{x.poNo ? ' · PO ' + x.poNo : ''}</span></td>
                <td class="c-who">{x.inspectorName}</td>
                <td class="c-due">{x.inspectDate}</td>
                <td class="c-res">{#if x.result === 'pass' || x.result === 'fail'}<span class="rp r-{x.result}">{RESULT[x.result]}</span>{#if x.result === 'fail' && x.failItems}<span class="fi">{x.failItems}</span>{/if}{:else}<span class="mutx">ยังตรวจไม่ครบ</span>{/if}</td>
                <td class="c-st"><span class="stp s-{x.status}">{STATUS[x.status]}</span>{#if taskKind[x.id]}<span class="me-dot" title="รอคุณดำเนินการ"></span>{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    {#if mode === 'settings' && meta}
      <QcSettings {meta} on:meta={(e) => (meta = e.detail)} on:close={closePanel} />
    {:else if mode === 'create' && c}
      <aside class="dpanel" aria-label="บันทึกผลตรวจใหม่">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>บันทึกผลตรวจ Lot ใหม่</h2><p>ผู้ตรวจ: {me?.name} · เลขที่ใบออกให้ตอนส่งตรวจทาน</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="fld"><span class="fl">สินค้า <em>*</em></span>
            <div class="pick">
              {#each products as p}
                <button class:on={c.product === p.key} on:click={() => (c.product = p.key)}><b>{p.name}</b><span>{p.formCode} · {p.items.length} หัวข้อ</span></button>
              {/each}
            </div>
          </div>
          <label class="fld"><span class="fl">เลข Lot <em>*</em></span><input bind:this={lotEl} bind:value={c.lot} on:input={() => (lotErr = '')} aria-invalid={!!lotErr} placeholder="เช่น W2611-01" />{#if lotErr}<span class="ferr">{lotErr}</span>{/if}</label>
          <div class="fgrid">
            <label class="fld"><span class="fl">สายการผลิต / แหล่งที่มา <em>*</em></span>
              <select bind:value={c.sourceId} on:change={() => (srcErr = '')} aria-invalid={!!srcErr}>
                {#if !activeSources.length}<option value={0}>— ยังไม่มี (ตั้งค่า) —</option>{/if}
                {#each activeSources as x}<option value={x.id}>{x.name}</option>{/each}
              </select>{#if srcErr}<span class="ferr">{srcErr}</span>{/if}</label>
            <label class="fld"><span class="fl">วันที่ตรวจ</span><input type="date" max={today()} bind:value={c.inspectDate} /></label>
          </div>
          <button class="more-tg" on:click={() => (cMore = !cMore)}><Icon name={cMore ? 'chevron-up' : 'chevron-down'} size={15} /> {cMore ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (ใบสั่งซื้อ จำนวน หมายเหตุ)'}</button>
          {#if cMore}
            <div class="fgrid">
              <label class="fld"><span class="fl">เลขที่ใบสั่งซื้อ / สั่งผลิต</span><input bind:value={c.poNo} /></label>
              <label class="fld"><span class="fl">จำนวนที่รับ/ตรวจ</span><input bind:value={c.qty} placeholder="เช่น 20 ขด" /></label>
            </div>
            <label class="fld"><span class="fl">หมายเหตุ</span><input bind:value={c.note} /></label>
          {/if}
          <p class="fh">สร้างแล้วกรอกผลตรวจ {meta?.samples || 2} ตัวอย่างต่อหัวข้อได้ทันทีในแผงนี้</p>
          {#if cErr}<div class="merr">{cErr}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={busy} on:click={create}>{busy ? 'กำลังสร้าง…' : 'สร้างและเริ่มกรอกผล'}</button>
        </footer>
      </aside>
    {:else if mode === 'view' && d}
      <aside class="dpanel" aria-label="ใบตรวจ {d.refNo}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{d.refNo} <span class="stp s-{d.status}">{STATUS[d.status]}</span>{#if d.result === 'pass' || d.result === 'fail'}<span class="rp r-{d.result}">{RESULT[d.result]}</span>{/if}</div>
            <h2>{d.productName} · Lot {d.lot}</h2>
            <p>{d.formCode} {d.formRev} · ผู้ตรวจ {d.inspectorName} · {fmtWhen(d.createdAt)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          {#if d.status !== 'cancelled'}
            <ol class="flow f3">
              {#each STEPS as l, i}
                <li class:done={stepIdx > i} class:cur={stepIdx === i}><span class="fn">{#if stepIdx > i}<Icon name="check" size={13} />{:else}{i + 1}{/if}</span>{l}</li>
              {/each}
            </ol>
          {/if}

          {#if msg}<div class="save-ok">{msg}</div>{/if}

          <div class="nextbox t-{next.tone}">
            <div class="nb-l">{next.tone === 'ok' ? 'เสร็จสิ้น' : next.tone === 'act' ? 'ขั้นถัดไปของคุณ' : 'สถานะ'}</div>
            <div class="nb-t">{next.text}</div>
            {#if d.status === 'returned' && d.reviewComment}<div class="nb-warn">ส่งกลับโดย {d.reviewerName}: {d.reviewComment}</div>{/if}
            {#if ask}
              <div class="nb-ask">{ASK[ask](d)}</div>
              <div class="flex gap-2 flex-wrap">
                <button class="btn-pri" disabled={busy} on:click={doAsk}><Icon name="check" size={15} /> ยืนยัน</button>
                <button class="btn-sec" on:click={() => (ask = '')}>ไม่ใช่ตอนนี้</button>
              </div>
            {:else if next.submit}
              <button class="btn-pri" disabled={busy} on:click={askSubmit}><Icon name="send" size={15} /> {dirty ? 'บันทึกและส่งตรวจทาน' : 'ส่งตรวจทาน'}</button>
            {:else if next.review}
              <div class="flex gap-2 flex-wrap">
                <button class="btn-pri" disabled={busy} on:click={() => (ask = 'approve')}><Icon name="check" size={15} /> อนุมัติ</button>
                <button class="btn-sec danger" disabled={busy} on:click={() => (deciding = 'return')}>ส่งกลับแก้ไข</button>
              </div>
            {:else if next.retest}
              <button class="btn-pri" disabled={busy} on:click={() => (ask = 'retest')}><Icon name="rotate-ccw" size={15} /> เปิดใบตรวจซ้ำ</button>
            {/if}
          </div>
          {#if dErr}<div class="merr">{dErr}</div>{/if}

          <details class="dsec" open>
            <summary>ผลตรวจ <span class="gap-n g-plain">{doneN}/{prod?.items.length || 0} หัวข้อ</span></summary>
            <div class="chips">
              {#each prod?.items || [] as it (it.key)}
                {@const r = liveRes[it.key]?.item}
                <button class="chip c-{r || 'none'}" on:click={() => jump(it.key)}>{it.label}</button>
              {/each}
            </div>
            {#each prod?.items || [] as it (it.key)}
              {@const lv = liveRes[it.key] || { per: [], item: '' }}
              <div class="qi {lv.item === 'fail' ? 'is-fail' : lv.item === 'pass' ? 'is-pass' : ''}" id="qi-{it.key}">
                <div class="qi-h">
                  <div class="min-w-0 flex-1"><b>{it.label}</b><span class="crit">เกณฑ์: {it.criteria || '—'}</span>
                    {#if it.pending}<span class="pend">รอยืนยันเกณฑ์ก่อนใช้งานจริง</span>{/if}</div>
                  {#if lv.item === 'error'}<span class="rp r-fail">ค่าไม่ถูกต้อง</span>{:else if lv.item}<span class="rp r-{lv.item}">{RESULT[lv.item]}</span>{:else}<span class="mutx">ยังไม่ครบ</span>{/if}
                </div>
                {#if it.kind === 'diameter'}
                  <div class="fld"><span class="fl">ขนาดที่กำหนด (มม.)</span>
                    <div class="seg flex-wrap">{#each it.sizes as z}<button disabled={!editable} class:on={sm[rk(it.key, 1)]?.spec === z} on:click={() => setSpecAll(it.key, z)}>{z}</button>{/each}</div>
                  </div>
                {/if}
                <div class="smp">
                  {#each SAMPLES() as n}
                    {@const r = sm[rk(it.key, n)]}
                    {@const res = lv.per[n - 1]}
                    <div class="sp">
                      <div class="sp-h"><span>ตัวอย่าง {n}</span>
                        {#if res === 'error'}<span class="rp r-fail">ค่าไม่ถูกต้อง</span>{:else if res}<span class="rp r-{res}">{RESULT[res]}</span>{/if}</div>
                      {#if r}
                        {#if it.kind === 'diameter'}
                          <label class="fld"><span class="fl">ค่าที่วัดจริง (มม.)</span><input inputmode="decimal" disabled={!editable} bind:value={sm[rk(it.key, n)].value} on:input={touch} placeholder={r.spec ? `${r.spec} ± ${it.tol}` : 'เลือกขนาดก่อน'} /></label>
                        {:else if it.kind === 'weight'}
                          <label class="fld"><span class="fl">น้ำหนักที่กำหนด (กก.)</span><input inputmode="decimal" disabled={!editable} bind:value={sm[rk(it.key, n)].spec} on:input={touch} /></label>
                          <label class="fld"><span class="fl">น้ำหนักจริง (กก.){#if res === 'pass' || res === 'fail'} · {res === 'pass' ? 'ครบ' : 'ไม่ครบ'} (± {it.tol}){/if}</span><input inputmode="decimal" disabled={!editable} bind:value={sm[rk(it.key, n)].value} on:input={touch} /></label>
                        {:else if it.kind === 'choice'}
                          <div class="seg flex-wrap">{#each it.options as o}<button disabled={!editable} class:on={r.choice === o} on:click={() => setChoice(it.key, n, o)}>{o}</button>{/each}</div>
                        {:else if it.kind === 'zinc'}
                          <div class="two">
                            <label class="fld"><span class="fl">ค่าที่วัด</span><input inputmode="decimal" disabled={!editable} bind:value={sm[rk(it.key, n)].value} on:input={touch} /></label>
                            <label class="fld"><span class="fl">หน่วย</span><select disabled={!editable} bind:value={sm[rk(it.key, n)].choice} on:change={touch}><option value="">—</option>{#each it.options as o}<option value={o}>{o}</option>{/each}</select></label>
                          </div>
                        {/if}
                        {#if it.textLabel}<label class="fld"><span class="fl">{it.textLabel}</span><input disabled={!editable} bind:value={sm[rk(it.key, n)].text} on:input={touch} /></label>{/if}
                        {#if manualKind(it)}
                          <div class="fld"><span class="fl">ผู้ตรวจตัดสิน</span>
                            <div class="pf">{#each [['pass', 'ผ่าน'], ['fail', 'ไม่ผ่าน']] as [k, l]}<button disabled={!editable} class="pf-{k}" class:on={r.manual === k} on:click={() => setManual(it.key, n, k)}>{l}</button>{/each}</div>
                          </div>
                        {/if}
                        <label class="fld"><span class="fl">หมายเหตุ{#if res === 'fail'} <em>*</em>{/if}</span><input disabled={!editable} bind:value={sm[rk(it.key, n)].note} on:input={touch} placeholder={res === 'fail' ? 'ไม่ผ่านต้องระบุหมายเหตุ' : ''} /></label>
                      {/if}
                      {#if editable || filesOf(it.key, n).length}
                        <div class="files">
                          {#each filesOf(it.key, n) as f (f.id)}
                            <div class="fthumb">
                              <a href={qcFileUrl(f.id)} target="_blank" rel="noopener" title={f.filename}>
                                {#if isImg(f)}<img src={qcFileUrl(f.id)} alt={f.filename} />{:else}<span class="fdoc"><Icon name="file-text" size={20} /></span>{/if}
                              </a>
                              {#if editable}<button class="fx" aria-label="ลบไฟล์ {f.filename}" on:click={() => removeFile(f)}><Icon name="x" size={12} /></button>{/if}
                            </div>
                          {/each}
                          {#if editable}
                            <label class="fadd" title="แนบรูปหลักฐาน"><Icon name="image" size={18} /><span>รูป</span><input type="file" accept="image/*,.pdf" capture="environment" multiple hidden on:change={(e) => upload(e, it.key, n)} /></label>
                          {/if}
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>
              </div>
            {/each}
          </details>

          <details class="dsec">
            <summary>ข้อมูล Lot</summary>
            {#if editable}
              <div class="fgrid">
                <label class="fld"><span class="fl">เลข Lot <em>*</em></span><input bind:value={hdr.lot} on:input={() => (dirty = true)} /></label>
                <label class="fld"><span class="fl">วันที่ตรวจ</span><input type="date" max={today()} bind:value={hdr.inspectDate} on:change={() => (dirty = true)} /></label>
              </div>
              <label class="fld"><span class="fl">สายการผลิต / แหล่งที่มา <em>*</em></span>
                <select bind:value={hdr.sourceId} on:change={() => (dirty = true)}>
                  {#each meta.sources.filter((x) => x.active || x.id === d.sourceId) as x}<option value={x.id}>{x.name}</option>{/each}
                </select></label>
              <div class="fgrid">
                <label class="fld"><span class="fl">ใบสั่งซื้อ / สั่งผลิต</span><input bind:value={hdr.poNo} on:input={() => (dirty = true)} /></label>
                <label class="fld"><span class="fl">จำนวนที่รับ/ตรวจ</span><input bind:value={hdr.qty} on:input={() => (dirty = true)} placeholder="เช่น 20 ขด" /></label>
              </div>
              <label class="fld"><span class="fl">หมายเหตุ</span><input bind:value={hdr.note} on:input={() => (dirty = true)} /></label>
            {:else}
              <dl class="kv">
                <dt>แหล่งที่มา</dt><dd>{d.sourceName}</dd>
                <dt>วันที่ตรวจ</dt><dd>{d.inspectDate}</dd>
                <dt>ใบสั่งซื้อ/สั่งผลิต</dt><dd>{d.poNo || '—'}</dd>
                <dt>จำนวน</dt><dd>{d.qty || '—'}</dd>
                {#if d.reviewerName}<dt>ตรวจทาน</dt><dd>{d.reviewerName} · {fmtWhen(d.reviewedAt)}</dd>{/if}
                {#if d.note}<dt>หมายเหตุ</dt><dd>{d.note}</dd>{/if}
              </dl>
            {/if}
            {#if d.parentId}<p class="fh mt-2">ตรวจซ้ำจาก <button class="lnk" on:click={() => openDetail(d.parentId)}>{d.parentRef}</button> — ผลของใบเดิมคงอยู่ครบ</p>{/if}
            {#if d.children?.length}<p class="fh mt-2">ใบตรวจซ้ำ: {#each d.children as ch, i}{i ? ', ' : ''}<button class="lnk" on:click={() => openDetail(ch.id)}>{ch.refNo}</button> ({STATUS[ch.status]}{ch.result !== 'incomplete' ? ' · ' + RESULT[ch.result] : ''}){/each}</p>{/if}
          </details>

          {#if d.history?.length}
            <details class="dsec">
              <summary>ประวัติ ({d.history.length})</summary>
              <ul class="hist">
                {#each [...d.history].reverse() as h}<li><span class="h-when">{fmtWhen(h.at)}</span><span><b>{h.actorName}</b> {EVENT[h.event] || h.event}{#if h.note} · {h.note}{/if}</span></li>{/each}
              </ul>
            </details>
          {/if}

          {#if d.can?.cancel}<button class="link-danger" on:click={() => (deciding = 'cancel')}>ยกเลิกใบตรวจนี้</button>{/if}
        </div>

        {#if editable}
          <footer class="dp-f">
            {#if dirty}<span class="dp-dirty">มีผลที่ยังไม่บันทึก</span>{/if}
            <button class="btn-sec" disabled={!dirty || busy} on:click={() => setDetail(d)}>ยกเลิกการแก้ไข</button>
            <button class="btn-pri" disabled={!dirty || busy} on:click={() => save()}><Icon name="save" size={15} /> {busy ? 'กำลังบันทึก…' : 'บันทึกผล'}</button>
          </footer>
        {/if}
      </aside>
    {/if}
  </div>
</div>
{#if mode}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if deciding && d}
  <DecisionDialog title={deciding === 'return' ? 'ส่งกลับให้ผู้ตรวจแก้ไข' : 'ยกเลิกใบตรวจ'} message="{d.refNo} · {d.productName} Lot {d.lot}" {me}
    commentLabel={deciding === 'return' ? 'เหตุผล / สิ่งที่ต้องแก้ไข' : 'เหตุผลที่ยกเลิก (ใบที่มีเลขแล้วจะยังอยู่ในระบบ)'} commentRequired withPin={false}
    confirmLabel={deciding === 'return' ? 'ส่งกลับ' : 'ยกเลิกใบตรวจ'} danger on:confirm={onDecide} on:cancel={() => (deciding = '')} />
{/if}

<style>
  @media (min-width: 1200px) { .split.qc-split.has-panel { grid-template-columns: minmax(0, 1fr) 540px; } }
  @media (max-width: 1199px) { .qc-split .dpanel { width: min(600px, 100%); } }
  .flow.f3 { grid-template-columns: repeat(3, 1fr); }
  .stp.s-draft { background: #E8EEF8; color: var(--brand); }
  .stp.s-review { background: #EEE9FB; color: #5B3FB0; }
  .stp.s-returned { background: #FDF3E1; color: var(--warn); }
  .stp.s-approved { background: #E5F5EC; color: var(--ok); }
  .stp.s-cancelled { background: var(--canvas); color: var(--faint); text-decoration: line-through; }
  .rp { display: inline-block; padding: 1px 9px; border-radius: 999px; font-size: 12.5px; font-weight: 600; white-space: nowrap; }
  .rp.r-pass { background: #E5F5EC; color: var(--ok); }
  .rp.r-fail { background: #FDECEA; color: var(--danger); }
  .mutx { font-size: 12.5px; color: var(--faint); white-space: nowrap; }
  .dtable .sub { display: block; font-size: 12px; color: var(--mut); margin-top: 2px; }
  .dtable .c-res .fi { display: block; font-size: 12px; color: var(--danger); margin-top: 3px; max-width: 200px; }
  .dtable .c-st { white-space: nowrap; }
  .me-dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: var(--warn); margin-left: 6px; vertical-align: middle; }
  .split.has-panel .dtable .c-due { display: none; }
  @media (max-width: 1199px) { .split.has-panel .dtable .c-due { display: table-cell; } }
  @media (max-width: 760px) {
    .dtable .c-res { grid-column: 1 / 3; }
    .split.has-panel .dtable .c-due { display: block; }
    .kc-ic { display: none; }
  }

  .nb-ask { font-size: 14px; font-weight: 500; color: var(--ink); }
  .g-plain { background: var(--canvas); color: var(--mut); }
  .kv { display: grid; grid-template-columns: max-content 1fr; gap: 6px 12px; margin: 0; font-size: 14px; }
  .kv dt { color: var(--mut); }
  .kv dd { margin: 0; color: var(--ink); min-width: 0; overflow-wrap: anywhere; }
  .lnk { color: var(--brand); text-decoration: underline; background: none; border: 0; padding: 0; font: inherit; cursor: pointer; }

  .pick { display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 8px; }
  .pick button { display: flex; flex-direction: column; gap: 2px; align-items: flex-start; text-align: left; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: #fff; font: inherit; cursor: pointer; min-width: 0; }
  .pick button b { font-size: 14px; font-weight: 600; color: var(--ink); }
  .pick button span { font-size: 12px; color: var(--mut); }
  .pick button.on { border-color: var(--brand); box-shadow: 0 0 0 2px var(--brand-light); background: #F5F8FD; }

  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 12px; }
  .chip { padding: 3px 10px; border-radius: 999px; border: 1px solid var(--line); background: #fff; font: inherit; font-size: 12.5px; color: var(--mut); cursor: pointer; }
  .chip.c-pass { background: #E5F5EC; border-color: #C3E6D2; color: var(--ok); }
  .chip.c-fail, .chip.c-error { background: #FDECEA; border-color: #F5C2BC; color: var(--danger); }
  .qi { border: 1px solid var(--line); border-left: 4px solid var(--line); border-radius: 10px; padding: 10px 12px; scroll-margin-top: 12px; display: flex; flex-direction: column; gap: 8px; }
  .qi + .qi { margin-top: 10px; }
  .qi.is-pass { border-left-color: var(--ok); }
  .qi.is-fail { border-left-color: var(--danger); background: #FFFAFA; }
  .qi-h { display: flex; gap: 10px; align-items: flex-start; }
  .qi-h b { display: block; font-size: 14.5px; font-weight: 600; color: var(--ink); }
  .crit { display: block; font-size: 12.5px; color: var(--mut); margin-top: 2px; }
  .pend { display: inline-block; margin-top: 4px; font-size: 11.5px; padding: 1px 8px; border-radius: 999px; background: #FDF3E1; color: var(--warn); }
  .smp { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 8px; }
  .sp { border: 1px dashed var(--line); border-radius: 8px; padding: 8px 10px; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .sp-h { display: flex; justify-content: space-between; align-items: center; font-size: 13px; font-weight: 600; color: var(--ink); }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .seg button:disabled { cursor: default; opacity: .85; }
  .pf { display: flex; gap: 6px; }
  .pf button { flex: 1; height: 38px; border: 1px solid var(--line); border-radius: 10px; background: #fff; font: inherit; font-size: 14px; color: var(--mut); cursor: pointer; }
  .pf button:disabled { cursor: default; }
  .pf .pf-pass.on { background: #E5F5EC; border-color: var(--ok); color: var(--ok); font-weight: 600; }
  .pf .pf-fail.on { background: #FDECEA; border-color: var(--danger); color: var(--danger); font-weight: 600; }
  .files { display: flex; gap: 6px; flex-wrap: wrap; }
  .fthumb { position: relative; width: 56px; height: 56px; border-radius: 8px; overflow: hidden; border: 1px solid var(--line); }
  .fthumb img { width: 100%; height: 100%; object-fit: cover; }
  .fdoc { display: flex; width: 100%; height: 100%; align-items: center; justify-content: center; color: var(--mut); }
  .fx { position: absolute; top: 2px; right: 2px; width: 18px; height: 18px; border-radius: 9px; border: 0; background: rgba(0,0,0,.55); color: #fff; display: flex; align-items: center; justify-content: center; cursor: pointer; padding: 0; }
  .fadd { width: 56px; height: 56px; border-radius: 8px; border: 1px dashed var(--faint); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; color: var(--mut); cursor: pointer; font-size: 11px; }
  .fadd:hover { border-color: var(--brand); color: var(--brand); }
</style>
