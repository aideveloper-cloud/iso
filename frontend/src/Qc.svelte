<script>
  // QC — แดชบอร์ดงานตรวจสอบคุณภาพ (แท็บ ภาพรวม | QC)
  //   QC: ใบตรวจต่อ Lot สุ่ม 2 ตัวอย่าง → ส่งตรวจทาน (ออกเลข FM-QC-xxx-ปี-ลำดับ) → อนุมัติ/ส่งกลับ · ไม่ผ่าน → ตรวจซ้ำ (ใบใหม่เชื่อมใบเดิม)
  //   ผลบนหน้านี้เป็นการคำนวณล่วงหน้าเพื่อแสดงทันที — server ตัดสินผลจริงทุกครั้งที่บันทึก (api/src/qc.rs)
  //   NCR ยังไม่มีโมดูล — ใช้แบบฟอร์ม FM-QC-004 ในเมนูบันทึกแบบฟอร์ม (ซ่อนส่วน Phase 2 ออกแล้ว)
  import { onMount, createEventDispatcher } from 'svelte'
  import { api, qcFileUrl, bytesToB64 } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import Icon from './Icon.svelte'
  export let me = null
  export let focus = '' // เลขที่ใบตรวจที่ต้องการเปิด (จากกระดิ่งแจ้งเตือน)
  const dispatch = createEventDispatcher()

  const STATUS = { draft: 'ร่าง', review: 'รอตรวจทาน', returned: 'ส่งกลับแก้ไข', approved: 'อนุมัติแล้ว', cancelled: 'ยกเลิก' }
  const STATUS_CLS = { draft: 's-open', review: 's-verify', returned: 's-warning', approved: 's-closed', cancelled: 's-cancelled' }
  const RESULT = { pass: 'ผ่าน', fail: 'ไม่ผ่าน', incomplete: 'ยังตรวจไม่ครบ', '': 'ยังไม่ได้ตรวจ' }
  const EVENT = { create: 'สร้างใบตรวจ', save: 'บันทึกผล', submit: 'ส่งตรวจทาน', approve: 'อนุมัติ', return: 'ส่งกลับแก้ไข', cancel: 'ยกเลิก',
    retest: 'เปิดใบตรวจซ้ำ', retest_of: 'ตรวจซ้ำจาก', file_add: 'แนบไฟล์', file_delete: 'ลบไฟล์' }
  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)

  let view = 'overview'
  try { const v = localStorage.getItem('qcView'); if (['overview', 'qc'].includes(v)) view = v } catch (e) {}
  function setView(v) { view = v; try { localStorage.setItem('qcView', v) } catch (e) {} }

  let meta = null, list = [], summary = null, loading = true, err = ''
  async function load() {
    loading = true; err = ''
    try {
      const [m, l, s] = await Promise.all([meta ? Promise.resolve(meta) : api.qcMeta(), api.qcList(), api.qcSummary()])
      if (m.error || l.error || s.error) throw new Error(m.error || l.error || s.error)
      meta = m; list = l; summary = s
      if (focus) { const x = list.find((y) => y.refNo === focus); if (x) { setView('qc'); openDetail(x.id) } focus = '' }
    } catch (e) { err = 'โหลดข้อมูลไม่สำเร็จ: ' + e.message }
    loading = false
  }
  onMount(load)

  $: products = meta?.products || []
  $: prodByKey = Object.fromEntries(products.map((p) => [p.key, p]))
  $: activeSources = (meta?.sources || []).filter((x) => x.active)
  $: live = list.filter((x) => x.status !== 'cancelled')
  $: byProduct = products.map((p) => {
    const xs = live.filter((x) => x.product === p.key)
    return { ...p, n: xs.length, pass: xs.filter((x) => x.status === 'approved' && x.result === 'pass').length,
      fail: xs.filter((x) => ['review', 'approved'].includes(x.status) && x.result === 'fail').length,
      wait: xs.filter((x) => ['draft', 'returned', 'review'].includes(x.status)).length }
  })
  $: recentNg = live.filter((x) => ['review', 'approved'].includes(x.status) && x.result === 'fail').slice(0, 6)

  // ---- แท็บ QC: ตัวกรองของแท็บนี้เท่านั้น ----
  let q = '', fStatus = 'open', fProduct = ''
  const FILTERS = [
    ['open', 'ยังไม่เสร็จ', (x) => ['draft', 'returned', 'review'].includes(x.status)],
    ['review', 'รอตรวจทาน', (x) => x.status === 'review'],
    ['fail', 'ไม่ผ่าน', (x) => ['review', 'approved'].includes(x.status) && x.result === 'fail'],
    ['mine', 'ของฉัน', (x) => x.inspectorCode === me?.empCode && x.status !== 'cancelled'],
    ['approved', 'อนุมัติแล้ว', (x) => x.status === 'approved'],
    ['all', 'ทั้งหมด', (x) => x.status !== 'cancelled'],
    ['cancelled', 'ยกเลิก', (x) => x.status === 'cancelled'],
  ]
  $: counts = Object.fromEntries(FILTERS.map(([k, , fn]) => [k, list.filter((x) => (!fProduct || x.product === fProduct) && fn(x)).length]))
  $: needle = q.trim().toLowerCase()
  $: shown = list.filter(FILTERS.find(([k]) => k === fStatus)[2]).filter((x) => !fProduct || x.product === fProduct)
    .filter((x) => !needle || [x.refNo, x.lot, x.poNo, x.sourceName, x.inspectorName, x.productName].some((y) => (y || '').toLowerCase().includes(needle)))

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

  // ---- รายละเอียดใบตรวจ ----
  let d = null, rows = {}, dirty = false, busy = false, msg = '', dErr = ''
  const rk = (key, n) => key + '|' + n
  const SAMPLES = () => Array.from({ length: meta?.samples || 2 }, (_, i) => i + 1)
  function blankRow() { return { spec: '', value: '', choice: '', text: '', manual: '', note: '' } }
  function setDetail(x, keepRows = false) {
    d = x
    if (!keepRows) {
      const m = {}
      for (const it of prodByKey[x.product]?.items || []) for (const n of SAMPLES()) m[rk(it.key, n)] = blankRow()
      for (const r of x.rows || []) m[rk(r.itemKey, r.sample)] = { spec: r.spec, value: r.value, choice: r.choice, text: r.text, manual: r.manual, note: r.note }
      rows = m; dirty = false
      hdr = { sourceId: x.sourceId, lot: x.lot, poNo: x.poNo, qty: x.qty, inspectDate: x.inspectDate, note: x.note }
    }
  }
  let hdr = {}
  async function openDetail(id) {
    msg = ''; dErr = ''
    const r = await api.qcGet(id)
    if (r.error) { err = r.error; return }
    setDetail(r.inspection)
  }
  function closeDetail() {
    if (dirty && !confirm('ยังไม่ได้บันทึกการแก้ไข — ปิดโดยไม่บันทึก?')) return
    d = null
  }
  $: prod = d ? prodByKey[d.product] : null
  $: live_ = d && prod ? Object.fromEntries(prod.items.map((it) => {
    const rs = SAMPLES().map((n) => judge(it, rows[rk(it.key, n)]))
    return [it.key, { per: rs, item: rs.includes('error') ? 'error' : itemRes(rs) }]
  })) : {}
  $: editable = !!d?.can?.edit
  function touch() { dirty = true; rows = rows }
  function setSpecAll(key, v) { for (const n of SAMPLES()) rows[rk(key, n)].spec = v; touch() }
  function setManual(key, n, v) { const r = rows[rk(key, n)]; r.manual = r.manual === v ? '' : v; touch() }
  function setChoice(key, n, v) { const r = rows[rk(key, n)]; r.choice = r.choice === v ? '' : v; touch() }
  function filesOf(key, n) { return (d?.files || []).filter((f) => f.itemKey === key && f.sample === n) }
  const isImg = (f) => /\.(jpe?g|png|webp|gif)$/i.test(f.filename)

  function payloadRows() {
    const out = []
    for (const [k, r] of Object.entries(rows)) {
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
  async function submit() {
    if (dirty && !(await save(true))) return
    if (d.gaps?.length) { dErr = 'ยังส่งไม่ได้: ' + d.gaps.join(' · '); return }
    if (!confirm(`ส่งใบตรวจ Lot ${d.lot} ให้หัวหน้า QC ตรวจทาน? (ระบบออกเลขที่ ${d.formCode} ให้ตอนส่งครั้งแรก)`)) return
    busy = true
    const r = await api.qcSubmit(d.id, d.version)
    busy = false
    done(r, r.ok ? `ส่งตรวจทานแล้ว · เลขที่ ${r.body.inspection.refNo}` : '')
  }
  async function review(action) {
    let comment = ''
    if (action === 'return') { comment = prompt('เหตุผลที่ส่งกลับ / สิ่งที่ต้องแก้ไข') || ''; if (!comment.trim()) return }
    else if (!confirm(`อนุมัติใบตรวจ ${d.refNo} · ผล ${RESULT[d.result]}?`)) return
    busy = true
    const r = await api.qcReview(d.id, d.version, action, comment)
    busy = false
    done(r, action === 'approve' ? 'อนุมัติแล้ว' : 'ส่งกลับให้ผู้ตรวจแก้ไขแล้ว')
  }
  async function cancelIt() {
    const reason = prompt('เหตุผลที่ยกเลิกใบตรวจนี้ (ใบที่มีเลขแล้วจะยังอยู่ในระบบ)')
    if (!reason || !reason.trim()) return
    busy = true
    const r = await api.qcCancel(d.id, d.version, reason)
    busy = false
    done(r, 'ยกเลิกใบตรวจแล้ว')
  }
  async function retest() {
    if (!confirm(`เปิดใบตรวจซ้ำสำหรับ Lot ${d.lot}? (สุ่มตัวอย่างใหม่ · ผลของ ${d.refNo} คงเดิม)`)) return
    busy = true
    const r = await api.qcRetest(d.id)
    busy = false
    done(r, r.ok ? `เปิดใบตรวจซ้ำ ${r.body.inspection.refNo} แล้ว` : '')
  }
  async function upload(e, key, n) {
    const files = [...(e.target.files || [])]
    e.target.value = ''
    for (const f of files) {
      if (f.size > 8 * 1024 * 1024) { dErr = `${f.name} ใหญ่เกิน 8MB`; continue }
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

  // ---- สร้างใบตรวจ ----
  let c = null, cErr = ''
  function openCreate() { c = { product: products[0]?.key || '', sourceId: activeSources[0]?.id || 0, lot: '', poNo: '', qty: '', inspectDate: today(), note: '' }; cErr = '' }
  async function create() {
    if (!c.product || !c.sourceId || !c.lot.trim()) { cErr = 'กรุณาเลือกประเภทสินค้า แหล่งที่มา และระบุ Lot'; return }
    busy = true
    const r = await api.qcCreate({ ...c, sourceId: Number(c.sourceId) })
    busy = false
    if (!r.ok) { cErr = r.body.error || 'สร้างไม่สำเร็จ'; return }
    c = null; setView('qc'); setDetail(r.body.inspection); msg = `สร้างใบตรวจ ${r.body.inspection.refNo} แล้ว — บันทึกผลทีละหัวข้อ`; load()
  }

  // ---- ตั้งค่า (ผู้ดูแลระบบ) ----
  let showSet = false, setErr = '', forms = {}, newSrc = { name: '', supplierId: 0 }
  function openSettings() { showSet = true; setErr = ''; forms = Object.fromEntries(products.map((p) => [p.key, p.formCode])); newSrc = { name: '', supplierId: 0 } }
  $: srcMatch = newSrc.name.trim() && (meta?.suppliers || []).find((x) => x.name.toLowerCase().replace(/\W/g, '') === newSrc.name.toLowerCase().replace(/\W/g, ''))
  async function saveForms() {
    const r = await api.qcSettings(forms)
    if (!r.ok) { setErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    meta = r.body; setErr = ''; showSet = false
  }
  async function addSource() {
    const r = await api.qcSourceCreate({ name: newSrc.name, supplierId: Number(newSrc.supplierId) || 0 })
    if (!r.ok) { setErr = r.body.error || 'เพิ่มไม่สำเร็จ'; return }
    meta = { ...meta, sources: r.body.sources }; newSrc = { name: '', supplierId: 0 }; setErr = ''
  }
  async function updSource(x, patch) {
    const r = await api.qcSourceUpdate(x.id, patch)
    if (!r.ok) { setErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    meta = { ...meta, sources: r.body.sources }
  }
</script>

<div class="cat-head has-act">
  <div class="min-w-0">
    <h2 class="cat-title inline-flex items-center gap-2"><Icon name="badge-check" size={20} /> QC — ตรวจสอบคุณภาพ</h2>
    <p class="cat-desc">ISO 9001:2015 ข้อ 8.6 การปล่อยผลิตภัณฑ์ · 8.7 ผลิตภัณฑ์ที่ไม่เป็นไปตามข้อกำหนด — ตามระเบียบ QP-QC-001 และ QP-QC-002</p>
  </div>
  <div class="cat-act">{#if meta?.canAdmin}<button class="mbtn gh inline-flex items-center gap-1.5" on:click={openSettings}><Icon name="wrench" size={14} /> ตั้งค่า</button>{/if}{#if meta?.canCreate}<button class="mbtn accent inline-flex items-center gap-1.5" on:click={openCreate}><Icon name="plus" size={15} /> สร้างใบตรวจ QC</button>{/if}</div>
</div>

<div class="qtabs">
  <button class={view === 'overview' ? 'on' : ''} on:click={() => setView('overview')}>ภาพรวม</button>
  <button class={view === 'qc' ? 'on' : ''} on:click={() => setView('qc')}>QC{#if summary?.qc.review} <span class="qn">{summary.qc.review}</span>{/if}</button>
  <span class="flex-1"></span>
</div>

{#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}

{#if loading && !meta}
  <div class="loadwrap"><span class="spin"></span><p class="note m-0">กำลังโหลด…</p></div>
{:else if view === 'overview'}
  <div class="qcards">
    <button class="qcard" on:click={() => setView('qc')}>
      <div class="qc-h"><Icon name="clipboard-check" size={18} /> ตรวจสอบคุณภาพ (QC)<span class="flex-1"></span><Icon name="arrow-right" size={16} /></div>
      <div class="qc-nums">
        <div><b>{summary?.qc.total ?? 0}</b><span>ใบตรวจทั้งหมด</span></div>
        <div><b class={summary?.qc.review ? 'text-warn' : ''}>{summary?.qc.review ?? 0}</b><span>รอตรวจทาน</span></div>
        <div><b class={summary?.qc.fail ? 'text-danger' : ''}>{summary?.qc.fail ?? 0}</b><span>ไม่ผ่าน</span></div>
      </div>
      <div class="mut text-[12px]">เดือนนี้ {summary?.qc.thisMonth ?? 0} ใบ · ร่าง/ส่งกลับค้าง {summary?.qc.open ?? 0} ใบ</div>
    </button>
  </div>

  <div class="capa-grid">
    <section class="sec">
      <h2 class="!mb-2">งานของฉัน</h2>
      {#if summary?.tasks?.length}
        <ul class="qtask">
          {#each summary.tasks as t}
            <li><button on:click={() => { setView('qc'); openDetail(t.id) }}>
              <span class="status-badge {t.kind === 'review' ? 's-verify' : t.kind === 'returned' ? 's-warning' : t.kind === 'ng' ? 's-overdue' : 's-open'}">{{ review: 'ตรวจทาน', returned: 'ส่งกลับ', draft: 'ร่าง', ng: 'ไม่ผ่าน' }[t.kind]}</span>
              <span class="font-semibold">{t.refNo}</span> {t.title.split(': ').slice(1).join(': ')}
              <div class="mut text-[12px]">{t.detail}</div>
            </button></li>
          {/each}
        </ul>
      {:else}<p class="mnote">ไม่มีงาน QC ที่รอคุณ</p>{/if}
    </section>
    <section class="sec">
      <h2 class="!mb-2">แยกตามประเภทสินค้า</h2>
      <table class="chg-table">
        <thead><tr><th>สินค้า</th><th>แบบฟอร์ม</th><th class="text-right">ใบตรวจ</th><th class="text-right">ผ่าน</th><th class="text-right">ไม่ผ่าน</th><th class="text-right">ค้าง</th></tr></thead>
        <tbody>
          {#each byProduct as p}
            <tr class="cursor-pointer hover:bg-brand-light/40" on:click={() => { fProduct = p.key; fStatus = 'all'; setView('qc') }}>
              <td class="font-semibold">{p.name}</td><td class="nowrap text-[12.5px]">{p.formCode}</td>
              <td class="text-right">{p.n}</td><td class="text-right">{p.pass}</td>
              <td class="text-right {p.fail ? 'text-danger font-bold' : ''}">{p.fail}</td><td class="text-right">{p.wait}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  </div>

  <h3 class="rd-sub">ไม่ผ่าน (NG) ล่าสุด</h3>
  {#if recentNg.length}
    <div class="overflow-x-auto"><table class="chg-table">
      <thead><tr><th>เลขที่</th><th>สินค้า · Lot</th><th>แหล่งที่มา</th><th>หัวข้อที่ไม่ผ่าน</th><th>สถานะ</th></tr></thead>
      <tbody>{#each recentNg as x (x.id)}
        <tr class="cursor-pointer hover:bg-brand-light/40" on:click={() => { setView('qc'); openDetail(x.id) }}>
          <td class="nowrap font-semibold">{x.refNo}</td><td>{x.productName}<div class="mut text-[12px]">Lot {x.lot}</div></td><td>{x.sourceName}</td>
          <td class="text-danger text-[12.5px]">{x.failItems}</td><td class="nowrap"><span class="status-badge {STATUS_CLS[x.status]}">{STATUS[x.status]}</span>{#if x.retests}<div class="mut text-[11.5px]">ตรวจซ้ำแล้ว</div>{/if}</td>
        </tr>{/each}</tbody>
    </table></div>
  {:else}<p class="mnote">ยังไม่มีผลตรวจไม่ผ่าน</p>{/if}

{:else if view === 'qc'}
  <div class="type-tabs">
    <div class="relative flex-1 max-w-[420px]"><span class="search-ic"><Icon name="search" size={16} /></span><input class="cat-search !mb-0 pl-[38px]" placeholder="ค้นหาเลขที่ Lot ใบสั่งซื้อ แหล่งที่มา ผู้ตรวจ…" bind:value={q} /></div>
    <select class="qsel" bind:value={fProduct}><option value="">ทุกประเภทสินค้า</option>{#each products as p}<option value={p.key}>{p.name}</option>{/each}</select>
  </div>
  <div class="dept-chips">
    {#each FILTERS as [k, label]}<button class="dept-chip {fStatus === k ? 'active' : ''}" on:click={() => (fStatus = k)}>{label} <span class="dc-n">{counts[k]}</span></button>{/each}
  </div>
  {#if !shown.length}
    <div class="empty-state"><Icon name="clipboard-check" size={38} stroke={1.5} /><p>{list.length ? 'ไม่มีใบตรวจในหมวดนี้' : 'ยังไม่มีใบตรวจ QC — กด "สร้างใบตรวจ QC" เพื่อเริ่มบันทึกผลตรวจ Lot แรก'}</p></div>
  {:else}
    <div class="overflow-x-auto">
      <table class="chg-table">
        <thead><tr><th>เลขที่</th><th>สินค้า · Lot</th><th>แหล่งที่มา</th><th>วันที่ตรวจ</th><th>ผู้ตรวจ</th><th>ผล</th><th>สถานะ</th></tr></thead>
        <tbody>
          {#each shown as x (x.id)}
            <tr class="cursor-pointer hover:bg-brand-light/40" on:click={() => openDetail(x.id)}>
              <td class="nowrap font-semibold">{x.refNo}{#if x.parentRef}<div class="mut text-[11.5px] font-normal">ตรวจซ้ำจาก {x.parentRef}</div>{/if}</td>
              <td>{x.productName}<div class="mut text-[12px]">Lot {x.lot}{x.poNo ? ' · PO ' + x.poNo : ''}</div></td>
              <td>{x.sourceName}</td>
              <td class="nowrap">{x.inspectDate}</td>
              <td>{x.inspectorName}</td>
              <td class="nowrap">{#if x.result === 'incomplete'}<span class="mut">ยังตรวจไม่ครบ</span>{:else}<span class="res-badge r-{x.result}">{RESULT[x.result]}</span>{/if}
                {#if x.result === 'fail'}<div class="text-danger text-[11.5px] max-w-[220px]">{x.failItems}</div>{/if}</td>
              <td class="nowrap"><span class="status-badge {STATUS_CLS[x.status]}">{STATUS[x.status]}</span>{#if x.retests}<div class="mut text-[11.5px]">ตรวจซ้ำ {x.retests} ครั้ง</div>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

{/if}

{#if d}
  <div class="mbg" on:mousedown|self={closeDetail}>
    <div class="mbox wide">
      <header class="mhead">
        <div class="mt"><b>{d.refNo}</b> {d.productName} · Lot {d.lot}
          <div class="msub">{d.formCode} {d.formRev} · ผู้ตรวจ {d.inspectorName} · สร้าง {fmtWhen(d.createdAt)}</div>
        </div>
        <button class="mx inline-flex items-center justify-center" on:click={closeDetail}><Icon name="x" size={16} /></button>
      </header>
      <div class="mbody">
        {#if msg}<div class="save-ok">{msg}</div>{/if}
        {#if dErr}<div class="merr">{dErr}</div>{/if}
        {#if d.status === 'returned' && d.reviewComment}<div class="merr">ส่งกลับโดย {d.reviewerName}: {d.reviewComment}</div>{/if}
        {#if d.status === 'cancelled'}<div class="merr">ยกเลิกแล้ว: {d.cancelReason}</div>{/if}
        <div class="mr-bar">
          {#if editable}<button class="mbtn accent inline-flex items-center gap-1.5" disabled={busy || !dirty} on:click={() => save()}><Icon name="save" size={14} /> {dirty ? 'บันทึก' : 'บันทึกแล้ว'}</button>{/if}
          {#if d.can.submit}<button class="mbtn accent inline-flex items-center gap-1.5" disabled={busy} on:click={submit}><Icon name="send" size={14} /> ส่งตรวจทาน</button>{/if}
          {#if d.can.review}
            <button class="mbtn accent" disabled={busy} on:click={() => review('approve')}>อนุมัติ</button>
            <button class="mbtn gh" disabled={busy} on:click={() => review('return')}>ส่งกลับแก้ไข</button>
          {/if}
          {#if d.can.retest}<button class="mbtn gh inline-flex items-center gap-1.5" disabled={busy} on:click={retest}><Icon name="rotate-ccw" size={14} /> ตรวจซ้ำ</button>{/if}
          {#if d.can.cancel}<button class="mbtn gh" disabled={busy} on:click={cancelIt}>ยกเลิกใบ</button>{/if}
          <span class="mnote">สถานะ <span class="status-badge {STATUS_CLS[d.status]}">{STATUS[d.status]}</span> · ผล
            {#if d.result === 'incomplete'}<b>ยังตรวจไม่ครบ</b>{:else}<span class="res-badge r-{d.result}">{RESULT[d.result]}</span>{/if}
            {#if dirty}<span class="text-warn"> · มีการแก้ไขที่ยังไม่บันทึก</span>{/if}</span>
        </div>
        {#if editable && d.gaps?.length}<div class="qgaps">ก่อนส่งตรวจทาน: {d.gaps.join(' · ')}</div>{/if}
        {#if d.status === 'review' && !d.can.review && d.inspectorCode === me?.empCode}<p class="mnote">รอหัวหน้า QC (ผู้อนุมัติ) ตรวจทาน — ผู้ตรวจอนุมัติใบของตนเองไม่ได้</p>{/if}

        <section class="sec">
          <h2 class="!mb-2">ข้อมูลใบตรวจ</h2>
          {#if editable}
            <div class="grid grid-cols-2 md:grid-cols-3 gap-3">
              <div class="sgf"><label>สายการผลิต / แหล่งที่มา <em>*</em></label>
                <select bind:value={hdr.sourceId} on:change={() => (dirty = true)}>
                  {#each meta.sources.filter((x) => x.active || x.id === d.sourceId) as x}<option value={x.id}>{x.name}</option>{/each}
                </select></div>
              <div class="sgf"><label>Lot <em>*</em></label><input bind:value={hdr.lot} on:input={() => (dirty = true)} /></div>
              <div class="sgf"><label>วันที่ตรวจ</label><input type="date" max={today()} bind:value={hdr.inspectDate} on:change={() => (dirty = true)} /></div>
              <div class="sgf"><label>เลขที่ใบสั่งซื้อ / สั่งผลิต</label><input bind:value={hdr.poNo} on:input={() => (dirty = true)} /></div>
              <div class="sgf"><label>จำนวนที่รับ/ตรวจ</label><input bind:value={hdr.qty} on:input={() => (dirty = true)} placeholder="เช่น 20 ขด" /></div>
              <div class="sgf"><label>หมายเหตุ</label><input bind:value={hdr.note} on:input={() => (dirty = true)} /></div>
            </div>
          {:else}
            <div class="det-info">
              <div><b>แหล่งที่มา:</b> {d.sourceName}</div><div><b>วันที่ตรวจ:</b> {d.inspectDate}</div>
              <div><b>ใบสั่งซื้อ/สั่งผลิต:</b> {d.poNo || '—'}</div><div><b>จำนวน:</b> {d.qty || '—'}</div>
              {#if d.reviewerName}<div><b>ตรวจทาน:</b> {d.reviewerName} · {fmtWhen(d.reviewedAt)}</div>{/if}
              {#if d.note}<div class="col-span-2"><b>หมายเหตุ:</b> {d.note}</div>{/if}
            </div>
          {/if}
          {#if d.parentId}<p class="mnote">ตรวจซ้ำจาก <button class="lnk" on:click={() => openDetail(d.parentId)}>{d.parentRef}</button> — ผลของใบเดิมคงอยู่ครบ</p>{/if}
          {#if d.children?.length}<p class="mnote">ใบตรวจซ้ำ: {#each d.children as ch, i}{i ? ', ' : ''}<button class="lnk" on:click={() => openDetail(ch.id)}>{ch.refNo}</button> ({STATUS[ch.status]}{ch.result !== 'incomplete' ? ' · ' + RESULT[ch.result] : ''}){/each}</p>{/if}
        </section>

        <h3 class="rd-sub">หัวข้อตรวจ — สุ่ม {meta.samples} ตัวอย่าง บันทึกแยกตามตัวอย่าง</h3>
        {#each prod?.items || [] as it (it.key)}
          {@const lv = live_[it.key] || { per: [], item: '' }}
          <section class="qitem {lv.item === 'fail' ? 'is-fail' : lv.item === 'pass' ? 'is-pass' : ''}">
            <div class="qi-h">
              <b>{it.label}</b>
              <span class="mut text-[12px]">เกณฑ์: {it.criteria || '—'}</span>
              {#if it.pending}<span class="qpend">รอยืนยันเกณฑ์ก่อนใช้งานจริง</span>{/if}
              <span class="flex-1"></span>
              {#if lv.item === 'error'}<span class="status-badge s-overdue">ค่าไม่ถูกต้อง</span>
              {:else if lv.item}<span class="res-badge r-{lv.item}">{RESULT[lv.item]}</span>
              {:else}<span class="mut text-[12px]">ยังไม่ได้ตรวจ</span>{/if}
            </div>
            {#if it.kind === 'diameter'}
              <div class="sgf !mb-1.5"><label>ขนาดที่กำหนด (มม.)</label>
                <div class="seg flex-wrap">{#each it.sizes as z}<button disabled={!editable} class={rows[rk(it.key, 1)]?.spec === z ? 'on' : ''} on:click={() => setSpecAll(it.key, z)}>{z}</button>{/each}</div>
              </div>
            {/if}
            <div class="qsamples">
              {#each SAMPLES() as n}
                {@const r = rows[rk(it.key, n)]}
                {@const res = lv.per[n - 1]}
                <div class="qs">
                  <div class="qs-h">ตัวอย่างที่ {n}
                    {#if res === 'error'}<span class="text-danger text-[12px]">ค่าไม่ถูกต้อง</span>{:else if res}<span class="res-badge r-{res}">{RESULT[res]}</span>{:else}<span class="mut text-[12px]">ยังไม่ได้ตรวจ</span>{/if}
                  </div>
                  {#if r}
                    {#if it.kind === 'diameter'}
                      <div class="sgf"><label>ค่าที่วัดจริง (มม.)</label><input inputmode="decimal" disabled={!editable} bind:value={rows[rk(it.key, n)].value} on:input={touch} placeholder={r.spec ? `${r.spec} ± ${it.tol}` : 'เลือกขนาดก่อน'} /></div>
                    {:else if it.kind === 'weight'}
                      <div class="grid grid-cols-2 gap-2">
                        <div class="sgf"><label>น้ำหนักที่กำหนด (กก.)</label><input inputmode="decimal" disabled={!editable} bind:value={rows[rk(it.key, n)].spec} on:input={touch} /></div>
                        <div class="sgf"><label>น้ำหนักจริง (กก.)</label><input inputmode="decimal" disabled={!editable} bind:value={rows[rk(it.key, n)].value} on:input={touch} /></div>
                      </div>
                      {#if res === 'pass' || res === 'fail'}<div class="mut text-[12px] -mt-1 mb-1">{res === 'pass' ? 'ครบ' : 'ไม่ครบ'} (± {it.tol} กก.)</div>{/if}
                    {:else if it.kind === 'choice'}
                      <div class="seg flex-wrap mb-1.5">{#each it.options as o}<button disabled={!editable} class={r.choice === o ? 'on' : ''} on:click={() => setChoice(it.key, n, o)}>{o}</button>{/each}</div>
                    {:else if it.kind === 'zinc'}
                      <div class="grid grid-cols-2 gap-2">
                        <div class="sgf"><label>ค่าที่วัด</label><input inputmode="decimal" disabled={!editable} bind:value={rows[rk(it.key, n)].value} on:input={touch} /></div>
                        <div class="sgf"><label>หน่วย</label><select disabled={!editable} bind:value={rows[rk(it.key, n)].choice} on:change={touch}><option value="">—</option>{#each it.options as o}<option value={o}>{o}</option>{/each}</select></div>
                      </div>
                    {/if}
                    {#if it.textLabel}<div class="sgf"><label>{it.textLabel}</label><input disabled={!editable} bind:value={rows[rk(it.key, n)].text} on:input={touch} /></div>{/if}
                    {#if manualKind(it)}
                      <div class="sgf"><label>ผู้ตรวจตัดสิน</label>
                        <div class="seg">{#each [['pass', 'ผ่าน'], ['fail', 'ไม่ผ่าน']] as [k, l]}<button disabled={!editable} class={r.manual === k ? 'on r-' + k : ''} on:click={() => setManual(it.key, n, k)}>{l}</button>{/each}</div>
                      </div>
                    {/if}
                    <div class="sgf"><label>หมายเหตุ{res === 'fail' ? ' *' : ''}</label><input disabled={!editable} bind:value={rows[rk(it.key, n)].note} on:input={touch} placeholder={res === 'fail' ? 'ไม่ผ่านต้องระบุหมายเหตุ' : ''} /></div>
                  {/if}
                  <div class="qfiles">
                    {#each filesOf(it.key, n) as f (f.id)}
                      <div class="qf">
                        <a href={qcFileUrl(f.id)} target="_blank" rel="noopener" title={f.filename}>
                          {#if isImg(f)}<img src={qcFileUrl(f.id)} alt={f.filename} />{:else}<span class="qf-doc"><Icon name="file-text" size={20} /></span>{/if}
                        </a>
                        {#if editable}<button class="qf-x" title="ลบ" on:click={() => removeFile(f)}><Icon name="x" size={12} /></button>{/if}
                      </div>
                    {/each}
                    {#if editable}
                      <label class="qf-add" title="แนบรูปหลักฐาน"><Icon name="image" size={18} /><input type="file" accept="image/*,.pdf" capture="environment" multiple hidden on:change={(e) => upload(e, it.key, n)} /></label>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          </section>
        {/each}

        {#if d.history?.length}
          <h3 class="rd-sub">ประวัติ</h3>
          <table class="chg-table"><thead><tr><th>เมื่อ</th><th>ผู้ดำเนินการ</th><th>การดำเนินการ</th><th>รายละเอียด</th></tr></thead>
            <tbody>{#each [...d.history].reverse() as h}<tr><td class="nowrap">{fmtWhen(h.at)}</td><td>{h.actorName}</td><td>{EVENT[h.event] || h.event}</td><td>{h.note || '—'}</td></tr>{/each}</tbody></table>
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if c}
  <div class="sgbg" on:mousedown|self={() => (c = null)}>
    <div class="sgbox wide">
      <h3>สร้างใบตรวจ QC</h3>
      <div class="sgf"><label>ประเภทสินค้า <em>*</em></label>
        <div class="seg flex-wrap">{#each products as p}<button class={c.product === p.key ? 'on' : ''} on:click={() => (c.product = p.key)}>{p.name}</button>{/each}</div>
        {#if prodByKey[c.product]}<div class="mut text-[12px] mt-1">ใช้แบบฟอร์ม {prodByKey[c.product].formCode} {prodByKey[c.product].formName} · {prodByKey[c.product].items.length} หัวข้อ × {meta.samples} ตัวอย่าง</div>{/if}
      </div>
      <div class="grid grid-cols-2 gap-3">
        <div class="sgf"><label>สายการผลิต / แหล่งที่มา <em>*</em></label>
          <select bind:value={c.sourceId}>{#each activeSources as x}<option value={x.id}>{x.name}</option>{/each}</select></div>
        <div class="sgf"><label>Lot <em>*</em></label><input bind:value={c.lot} placeholder="เช่น W2611-01" /></div>
        <div class="sgf"><label>วันที่ตรวจ</label><input type="date" max={today()} bind:value={c.inspectDate} /></div>
        <div class="sgf"><label>เลขที่ใบสั่งซื้อ / สั่งผลิต</label><input bind:value={c.poNo} /></div>
        <div class="sgf"><label>จำนวนที่รับ/ตรวจ</label><input bind:value={c.qty} placeholder="เช่น 20 ขด" /></div>
        <div class="sgf"><label>หมายเหตุ</label><input bind:value={c.note} /></div>
      </div>
      {#if cErr}<div class="merr">{cErr}</div>{/if}
      <div class="sgact"><button class="mbtn gh" on:click={() => (c = null)}>ยกเลิก</button><button class="mbtn accent" disabled={busy} on:click={create}>{busy ? 'กำลังสร้าง…' : 'สร้างและเริ่มบันทึกผล'}</button></div>
    </div>
  </div>
{/if}

{#if showSet}
  <div class="sgbg" on:mousedown|self={() => (showSet = false)}>
    <div class="sgbox wide">
      <h3>ตั้งค่า QC</h3>
      <section class="sec !mb-3">
        <h2 class="!mb-1 !text-[13.5px]">แบบฟอร์มที่ใช้ต่อประเภทสินค้า</h2>
        <p class="mnote !mt-0">รอยืนยันกับผู้ควบคุมเอกสาร — มีผลกับใบตรวจที่สร้างใหม่เท่านั้น (ใบเดิมเก็บรหัสและ Rev. ณ เวลาสร้าง)</p>
        <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
          {#each products as p}
            <div class="sgf"><label>{p.name}</label><select bind:value={forms[p.key]}>{#each meta.forms as f}<option value={f.code}>{f.code} {f.name}</option>{/each}</select></div>
          {/each}
        </div>
        <div class="sgact !justify-start"><button class="mbtn accent" on:click={saveForms}>บันทึกแบบฟอร์ม</button></div>
      </section>
      <section class="sec !mb-2">
        <h2 class="!mb-1 !text-[13.5px]">สายการผลิต / แหล่งที่มา</h2>
        <p class="mnote !mt-0">ผูกกับทะเบียนผู้ขายเพื่อใช้ประเมินผู้ขายภายหลัง · ปิดใช้งานแทนการลบ เพื่อให้ใบตรวจเดิมอ้างถึงได้</p>
        <table class="chg-table">
          <thead><tr><th>ชื่อ</th><th>ผู้ขายในทะเบียน</th><th>ใช้งาน</th></tr></thead>
          <tbody>{#each meta.sources as x (x.id)}
            <tr class={x.active ? '' : 'opacity-60'}>
              <td>{x.name}</td>
              <td><select class="qsel" value={x.supplierId} on:change={(e) => updSource(x, { supplierId: Number(e.target.value) })}>
                <option value={0}>— ไม่ผูก (ภายในบริษัท) —</option>{#each meta.suppliers as p}<option value={p.id}>{p.code} {p.name}</option>{/each}</select></td>
              <td><input type="checkbox" checked={x.active} on:change={(e) => updSource(x, { active: e.target.checked })} /></td>
            </tr>{/each}</tbody>
        </table>
        <div class="grid grid-cols-1 md:grid-cols-[1fr_1fr_auto] gap-2 mt-2 items-end">
          <div class="sgf !mb-0"><label>เพิ่มแหล่งที่มาใหม่</label><input bind:value={newSrc.name} placeholder="ชื่อโรงงาน/ผู้ขาย" /></div>
          <div class="sgf !mb-0"><label>ผูกผู้ขาย</label><select bind:value={newSrc.supplierId}><option value={0}>{srcMatch ? `อัตโนมัติ: ${srcMatch.code} ${srcMatch.name}` : '— ไม่ผูก —'}</option>{#each meta.suppliers as p}<option value={p.id}>{p.code} {p.name}</option>{/each}</select></div>
          <button class="mbtn accent" disabled={!newSrc.name.trim()} on:click={addSource}>เพิ่ม</button>
        </div>
        {#if srcMatch}<p class="mnote">พบผู้ขายชื่อเดียวกันในทะเบียน ({srcMatch.code}) — ระบบจะผูกให้อัตโนมัติ ไม่สร้างรายการซ้ำ</p>{/if}
      </section>
      {#if setErr}<div class="merr">{setErr}</div>{/if}
      <div class="sgact"><button class="mbtn gh" on:click={() => (showSet = false)}>ปิด</button></div>
    </div>
  </div>
{/if}

<style>
  .qtabs { display: flex; align-items: center; gap: 6px; margin: 4px 0 14px; border-bottom: 1px solid var(--line, #e5e7eb); flex-wrap: wrap; }
  .qtabs > button:not(.mbtn) { padding: 8px 16px; font-weight: 600; font-size: 14px; color: var(--mut, #6b7280); border-bottom: 2px solid transparent; margin-bottom: -1px; background: none; }
  .qtabs > button.on { color: var(--brand, #1f3a68); border-bottom-color: var(--brand, #1f3a68); }
  .qtabs .mbtn { margin-bottom: 6px; }
  .qn { display: inline-block; min-width: 18px; padding: 0 5px; border-radius: 9px; background: #f59e0b; color: #fff; font-size: 11px; line-height: 18px; text-align: center; }
  .qcards { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 14px; margin-bottom: 16px; }
  .qcard { text-align: left; background: var(--card, #fff); border: 1px solid var(--line, #e5e7eb); border-radius: 12px; padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; transition: box-shadow .15s, border-color .15s; }
  .qcard:hover { border-color: var(--brand, #1f3a68); box-shadow: 0 2px 10px rgba(0,0,0,.06); }
  .qc-h { display: flex; align-items: center; gap: 8px; font-weight: 700; font-size: 15px; }
  .qc-nums { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .qc-nums > div { display: flex; flex-direction: column; }
  .qc-nums b { font-size: 26px; line-height: 1.1; }
  .qc-nums span { font-size: 12px; color: var(--mut, #6b7280); }
  .qtask { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .qtask button { width: 100%; text-align: left; padding: 8px 10px; border: 1px solid var(--line, #e5e7eb); border-radius: 8px; background: none; font-size: 13.5px; }
  .qtask button:hover { background: rgba(31,58,104,.05); }
  .qsel { padding: 7px 10px; border: 1px solid var(--line, #e5e7eb); border-radius: 8px; font-size: 13.5px; background: var(--card, #fff); max-width: 100%; }
  .qgaps { background: #fff7ed; border: 1px solid #fed7aa; color: #9a3412; border-radius: 8px; padding: 8px 12px; font-size: 13px; margin-bottom: 10px; }
  .qitem { border: 1px solid var(--line, #e5e7eb); border-left-width: 4px; border-radius: 10px; padding: 10px 12px; margin-bottom: 10px; }
  .qitem.is-pass { border-left-color: #16a34a; }
  .qitem.is-fail { border-left-color: #dc2626; background: rgba(220,38,38,.03); }
  .qi-h { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 8px; }
  .qpend { font-size: 11.5px; padding: 1px 8px; border-radius: 10px; background: #fef3c7; color: #92400e; border: 1px solid #fde68a; }
  .qsamples { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 10px; }
  .qs { border: 1px dashed var(--line, #e5e7eb); border-radius: 8px; padding: 8px 10px; }
  .qs-h { display: flex; justify-content: space-between; align-items: center; font-weight: 600; font-size: 13px; margin-bottom: 6px; }
  .qfiles { display: flex; gap: 6px; flex-wrap: wrap; }
  .qf { position: relative; width: 56px; height: 56px; border-radius: 6px; overflow: hidden; border: 1px solid var(--line, #e5e7eb); }
  .qf img { width: 100%; height: 100%; object-fit: cover; }
  .qf-doc { display: flex; width: 100%; height: 100%; align-items: center; justify-content: center; color: var(--mut, #6b7280); }
  .qf-x { position: absolute; top: 2px; right: 2px; width: 18px; height: 18px; border-radius: 9px; background: rgba(0,0,0,.55); color: #fff; display: flex; align-items: center; justify-content: center; }
  .qf-add { width: 56px; height: 56px; border-radius: 6px; border: 1px dashed var(--mut, #9ca3af); display: flex; align-items: center; justify-content: center; color: var(--mut, #6b7280); cursor: pointer; }
  .qf-add:hover { border-color: var(--brand, #1f3a68); color: var(--brand, #1f3a68); }
  .lnk { color: var(--brand, #1f3a68); text-decoration: underline; background: none; padding: 0; }
  .seg button:disabled { cursor: default; opacity: .85; }
</style>
