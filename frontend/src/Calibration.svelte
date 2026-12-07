<script>
  // เครื่องมือวัดและการสอบเทียบ (ISO 9001:2015 ข้อ 7.1.5)
  //   ตารางเครื่องมือ + แท็บตามกำหนดสอบเทียบ → แผงขวา: ขั้นถัดไป (บันทึกผลสอบเทียบในแผงเลย) · ผลไม่ผ่าน = หยุดใช้ + ประเมินผลกระทบ (7.1.5.2) → CAR
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DecisionDialog from './DecisionDialog.svelte'
  import CalibrationNew from './CalibrationNew.svelte'
  import Icon from './Icon.svelte'
  export let me = null
  export let focus = '' // รหัสเครื่องมือที่ต้องเปิดทันที (จากงานของฉัน/เตรียม Audit)
  const dispatch = createEventDispatcher()

  const SOON = 30 // ใกล้ครบกำหนด = ภายใน 30 วัน
  const METHOD = { external: 'ส่งสอบเทียบภายนอก', internal: 'ทวนสอบภายใน' }
  const RESULT = { pass: 'ผ่าน', fail: 'ไม่ผ่าน' }
  const IMPACT = { none: 'ไม่กระทบผลการวัด', affected: 'กระทบผลการวัด' }
  const EVENT = { create: 'ขึ้นทะเบียน', edit: 'แก้ไขข้อมูล', cal_pass: 'สอบเทียบผ่าน', cal_fail: 'สอบเทียบไม่ผ่าน', impact: 'ประเมินผลกระทบ', car: 'เปิด CAR',
    suspend: 'หยุดใช้งาน', resume: 'กลับมาใช้งาน', retire: 'ยกเลิกใช้งาน', reinstate: 'นำกลับเข้าทะเบียน' }
  const ST = {
    inuse: ['ใช้งาน', 's-closed'], oos: ['หยุดใช้งาน', 's-in_progress'], overdue: ['เลยกำหนด', 's-overdue'],
    impact: ['ค้างประเมินผลกระทบ', 's-overdue'], retired: ['ยกเลิกใช้งาน', 's-retired'],
  }
  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  function addMonths(d, n) {
    if (!d || !n) return ''
    const [y, m, dd] = d.split('-').map(Number)
    const last = new Date(Date.UTC(y, m - 1 + Number(n) + 1, 0)).getUTCDate()
    return new Date(Date.UTC(y, m - 1 + Number(n), Math.min(dd, last))).toISOString().slice(0, 10)
  }
  const dueText = (x) => x.daysLeft == null ? '' : x.daysLeft < 0 ? `เลย ${-x.daysLeft} วัน` : x.daysLeft === 0 ? 'ครบวันนี้' : `อีก ${x.daysLeft} วัน`
  const dueCls = (x) => x.status === 'retired' || x.daysLeft == null ? '' : x.daysLeft < 0 ? 'd-overdue' : x.daysLeft <= SOON && x.status === 'in_use' ? 'd-soon' : ''
  const stOf = (x) => x.status === 'retired' ? 'retired' : x.overdue ? 'overdue' : x.pendingImpact ? 'impact' : x.status === 'out_of_service' ? 'oos' : 'inuse'
  const attention = (x) => x.pendingImpact > 0 || x.affectedNoCar > 0
  $: writer = me && me.role !== 'viewer'
  $: myCode = me?.empCode || me?.code || ''

  let list = [], loading = true, err = '', first = true
  let tab = 'all', q = '', scope = '', dept = ''
  async function load() {
    loading = true; err = ''
    try {
      const r = await api.equipmentList()
      if (r.error) throw new Error(r.error)
      list = r
      if (first) { first = false; tab = list.some(TABS[1][2]) ? 'overdue' : list.some(TABS[0][2]) ? 'soon' : 'all' }
      if (focus) { const x = list.find((y) => y.code === focus); focus = ''; if (x) openDetail(x) }
    } catch (x) { err = 'โหลดทะเบียนไม่สำเร็จ: ' + x.message }
    loading = false
  }
  onMount(load)

  const TABS = [
    ['soon', 'ใกล้ครบกำหนด', (x) => x.status === 'in_use' && x.daysLeft != null && x.daysLeft >= 0 && x.daysLeft <= SOON],
    ['overdue', 'เลยกำหนด', (x) => x.status !== 'retired' && x.daysLeft != null && x.daysLeft < 0],
    ['oos', 'หยุดใช้งาน', (x) => x.status === 'out_of_service'],
    ['inuse', 'ใช้งาน', (x) => x.status === 'in_use'],
    ['all', 'ทั้งหมด', (x) => x.status !== 'retired'],
    ['retired', 'ยกเลิกแล้ว', (x) => x.status === 'retired'],
  ]
  const SCOPES = { mine: (x) => x.ownerCode === myCode, attn: attention }
  $: needle = q.trim().toLowerCase()
  $: base = list.filter((x) => (!scope || SCOPES[scope](x)) && (!dept || x.dept === dept)
    && (!needle || [x.code, x.name, x.assetNo, x.serialNo, x.maker, x.location, x.ownerName, DEPTNAME[x.dept]].some((s) => (s || '').toLowerCase().includes(needle))))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = base.filter(TABS.find(([k]) => k === tab)[2]).slice()
    .sort((a, b) => (a.nextDue || (a.status === 'retired' ? '9' : '0')).localeCompare(b.nextDue || (b.status === 'retired' ? '9' : '0')) || a.code.localeCompare(b.code))
  // การ์ดสรุปนับจากทะเบียนทั้งหมด (ไม่ขึ้นกับคำค้น)
  $: kc = Object.fromEntries(TABS.map(([k, , fn]) => [k, list.filter(fn).length]))
  $: kImpact = list.filter((x) => x.status !== 'retired' && attention(x)).length
  $: usedDepts = DEPTS.filter((k) => list.some((x) => x.dept === k))

  // ---- แผงขวา ----
  let d = null, e = null, creating = false, msg = '', formErr = '', saving = false, busy = false
  function openCreate() { d = null; e = null; cal = null; imp = null; msg = ''; creating = true }
  async function openDetail(x) {
    msg = ''; formErr = ''; cal = null; imp = null; creating = false
    const r = await api.equipment(x.id)
    if (r.error) { err = 'เปิดรายการไม่สำเร็จ: ' + r.error; return }
    setDetail(r.equipment)
  }
  function setDetail(x) { d = x; e = JSON.parse(JSON.stringify(x)); pq = x.ownerName || ''; people = [] }
  function closePanel() { d = null; e = null; creating = false; cal = null; imp = null }
  function done(r, text) {
    if (!r.ok) { formErr = r.body.error || 'ไม่สำเร็จ'; return false }
    setDetail(r.body.equipment); msg = text; load(); return true
  }
  function onCreated(ev) { creating = false; setDetail(ev.detail); msg = `ขึ้นทะเบียน ${ev.detail.code} แล้ว`; load() }

  // ---- แก้ไขข้อมูลเครื่องมือ (ในแผง) ----
  const EDIT_KEYS = ['name', 'assetNo', 'serialNo', 'maker', 'location', 'dept', 'ownerCode', 'rangeText', 'accuracy', 'acceptance', 'calMethod', 'intervalMonths', 'nextDue']
  $: editable = !!d?.can?.edit
  $: dirty = d && e && EDIT_KEYS.some((k) => String(e[k] ?? '') !== String(d[k] ?? ''))
  let people = [], pq = ''
  async function findPeople() {
    if (!pq.trim()) { people = []; return }
    try { people = (await api.employees(pq.trim())).slice(0, 8) } catch (x) { people = [] }
  }
  function pickPerson(p) { e.ownerCode = p.empCode; e.ownerName = p.nameTh; pq = p.nameTh; people = [] }
  async function saveDetail() {
    saving = true; formErr = ''
    const fields = Object.fromEntries(EDIT_KEYS.filter((k) => String(e[k] ?? '') !== String(d[k] ?? '')).map((k) => [k, k === 'intervalMonths' ? Number(e[k]) : e[k]]))
    const r = await api.equipmentUpdate(d.id, d.version, fields)
    saving = false
    done(r, 'บันทึกการแก้ไขแล้ว')
  }

  // ---- บันทึกผลสอบเทียบ (ในกล่องขั้นถัดไป) ----
  let cal = null, ce = {}, calErr = '', calMore = false
  let certEl, provEl, findEl, impEl, impActEl
  function startCal() {
    cal = { calDate: today(), method: d.calMethod, result: 'pass', certRef: '', provider: '', finding: '', nextDue: '', impactNow: false, impactResult: 'none', impact: '', impactAction: '' }
    ce = {}; calErr = ''; calMore = false; imp = null; msg = ''
    setTimeout(() => certEl?.focus(), 30)
  }
  $: calNext = cal && cal.result === 'pass' ? (cal.nextDue || addMonths(cal.calDate, d?.intervalMonths)) : ''
  async function saveCal() {
    ce = {}
    if (!cal.calDate || cal.calDate > today()) ce.date = 'วันที่สอบเทียบต้องไม่เกินวันนี้'
    if (!cal.certRef.trim()) ce.cert = 'กรุณาระบุเลขที่ใบรับรอง / รายงานผล'
    if (!cal.provider.trim()) ce.prov = 'กรุณาระบุผู้สอบเทียบ'
    if (cal.result === 'fail' && !cal.finding.trim()) ce.find = 'ผลไม่ผ่าน: บันทึกค่าที่วัดได้ / ความคลาดเคลื่อน'
    if (cal.result === 'fail' && cal.impactNow) {
      if (!cal.impact.trim()) ce.imp = 'กรุณาบันทึกการประเมินผลกระทบ'
      else if (cal.impactResult === 'affected' && !cal.impactAction.trim()) ce.impAct = 'ระบุการดำเนินการกับผลการวัด/ผลิตภัณฑ์'
    }
    const bad = [['cert', certEl], ['prov', provEl], ['find', findEl], ['imp', impEl], ['impAct', impActEl]].find(([k]) => ce[k])
    if (ce.date || bad) { ce = ce; bad?.[1]?.focus(); return }
    busy = true; calErr = ''
    const payload = { version: d.version, calDate: cal.calDate, method: cal.method, result: cal.result, certRef: cal.certRef, provider: cal.provider, finding: cal.finding, nextDue: cal.nextDue }
    if (cal.result === 'fail' && cal.impactNow) Object.assign(payload, { impactResult: cal.impactResult, impact: cal.impact, impactAction: cal.impactAction })
    const r = await api.equipmentCalibrate(d.id, payload)
    busy = false
    if (!r.ok) { calErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    const fail = cal.result === 'fail'
    cal = null
    setDetail(r.body.equipment)
    msg = fail ? 'บันทึกผลไม่ผ่านแล้ว — เครื่องมือถูกหยุดใช้งาน' : `บันทึกผลผ่านแล้ว · ครบกำหนดครั้งถัดไป ${d.nextDue}`
    load()
  }

  // ---- ประเมินผลกระทบ (ผลไม่ผ่าน) ----
  let imp = null, ie = {}, impErr = ''
  function startImpact(k) {
    imp = { id: k.id, calDate: k.calDate, since: k.affectedSince, impactResult: 'none', impact: '', impactAction: '' }
    ie = {}; impErr = ''; cal = null; msg = ''
    setTimeout(() => impEl?.focus(), 30)
  }
  async function saveImpact() {
    ie = {}
    if (!imp.impact.trim()) { ie.imp = 'กรุณาบันทึกการประเมินผลกระทบ'; impEl?.focus(); return }
    if (imp.impactResult === 'affected' && !imp.impactAction.trim()) { ie.act = 'ระบุการดำเนินการกับผลการวัด/ผลิตภัณฑ์ที่ได้รับผลกระทบ'; impActEl?.focus(); return }
    busy = true; impErr = ''
    const r = await api.equipmentImpact(d.id, imp.id, { impactResult: imp.impactResult, impact: imp.impact, impactAction: imp.impactAction })
    busy = false
    if (!r.ok) { impErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    imp = null; setDetail(r.body.equipment); msg = 'บันทึกการประเมินผลกระทบแล้ว'; load()
  }
  async function raiseCar(k) {
    if (!confirm(`เปิด CAR จากผลสอบเทียบไม่ผ่าน ${k.calDate}?\nผู้รับผิดชอบเครื่องมือจะเป็นผู้รับผิดชอบใบ · ติดตามต่อที่เมนู CAR / PAR`)) return
    busy = true; formErr = ''
    const r = await api.equipmentCar(d.id, k.id)
    busy = false
    if (done(r, '')) msg = `เปิด ${r.body.equipment.calibrations.find((x) => x.id === k.id)?.carRef || 'CAR'} แล้ว`
  }
  const gotoCar = (ref) => dispatch('goto', { tab: 'act', ref })

  // ---- เปลี่ยนสถานะการใช้งาน (ระบุเหตุผล) ----
  const ACT = {
    suspend: { title: 'หยุดใช้งานเครื่องมือ', comment: 'เหตุผลการหยุดใช้งาน (เช่น ชำรุด ตกหล่น ค่าเพี้ยน)', label: 'หยุดใช้งาน', danger: true },
    resume: { title: 'กลับมาใช้งาน', comment: 'หลักฐานว่ากลับมาใช้งานได้', label: 'กลับมาใช้งาน' },
    retire: { title: 'ยกเลิกใช้งาน (จำหน่าย/ชำรุดถาวร)', comment: 'เหตุผลการยกเลิกใช้งาน', label: 'ยกเลิกใช้งาน', danger: true },
    reinstate: { title: 'นำกลับเข้าทะเบียน', comment: 'เหตุผลการนำกลับเข้าทะเบียน', label: 'นำกลับเข้าทะเบียน' },
  }
  let acting = null
  $: ad = acting ? ACT[acting] : null
  async function onAct(ev) {
    const { comment, fail } = ev.detail
    const r = await api.equipmentAct(d.id, d.version, acting, comment)
    if (!r.ok) { fail(r.body.error || 'ไม่สำเร็จ'); return }
    const a = acting; acting = null
    setDetail(r.body.equipment); msg = EVENT[a] + 'แล้ว'; load()
  }

  // ---- ขั้นถัดไป: ข้อความเดียว + ปุ่มเดียว ----
  $: pendImp = d?.calibrations?.find((k) => k.result === 'fail' && !k.impactResult)
  $: needCar = d?.calibrations?.find((k) => k.result === 'fail' && k.impactResult === 'affected' && !k.carRef)
  $: urgent = d && (!d.lastResult || d.lastResult === 'fail' || (d.daysLeft != null && d.daysLeft <= SOON))
  $: calText = !d ? ''
    : !d.lastResult ? 'ยังไม่เคยสอบเทียบ — ต้องสอบเทียบผ่านก่อนนำไปใช้งาน'
    : d.lastResult === 'fail' ? `ผลสอบเทียบล่าสุดไม่ผ่าน (${d.lastCal}) — ซ่อม/ปรับตั้งแล้วสอบเทียบใหม่`
    : d.daysLeft != null && d.daysLeft < 0 ? `เลยกำหนดสอบเทียบ ${-d.daysLeft} วัน (ครบ ${d.nextDue})`
    : d.status === 'out_of_service' ? `หยุดใช้งาน${d.statusReason ? ': ' + d.statusReason : ''} · ผลล่าสุดผ่าน ครบกำหนด ${d.nextDue}`
    : d.daysLeft != null && d.daysLeft <= SOON ? `ครบกำหนดสอบเทียบ ${d.nextDue} (${dueText(d)})`
    : `ผ่าน · ใช้งานได้ถึง ${d.nextDue || '—'}${d.daysLeft != null ? ' (' + dueText(d) + ')' : ''}`
  $: next = !d ? null
    : d.status === 'retired' ? { tone: 'mut', label: 'สถานะ', text: `ยกเลิกใช้งานแล้ว${d.statusReason ? ': ' + d.statusReason : ''}` }
    : pendImp && pendImp.can?.impact ? { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: `สอบเทียบไม่ผ่าน ${pendImp.calDate} — ประเมินว่าผลการวัดที่ผ่านมากระทบหรือไม่ (7.1.5.2)`, impact: pendImp }
    : pendImp ? { tone: 'wait', label: 'สถานะ', text: `รอ ${d.ownerName || 'ผู้รับผิดชอบ'} ประเมินผลกระทบของผลสอบเทียบที่ไม่ผ่าน ${pendImp.calDate}` }
    : needCar && needCar.can?.car ? { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: `ผลการวัดได้รับผลกระทบ (สอบเทียบ ${needCar.calDate}) — เปิด CAR เพื่อแก้ต้นเหตุ`, car: needCar, cal: d.can?.calibrate }
    : d.can?.calibrate ? { tone: urgent ? 'act' : 'ok', label: urgent ? 'ขั้นถัดไปของคุณ' : 'สถานะ', text: calText, cal: true }
    : { tone: 'wait', label: 'สถานะ', text: calText + (urgent ? ` · รอ ${d.ownerName || 'ผู้รับผิดชอบ'} บันทึกผล` : '') }

  function onKey(k) {
    if (k.key !== 'Escape' || ad) return
    if (cal) { cal = null; return }
    if (imp) { imp = null; return }
    if (d || creating) closePanel()
  }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">เครื่องมือวัดและการสอบเทียบ</h1>
      <p class="pg-sub pg-flow">ขึ้นทะเบียน → สอบเทียบตามรอบ → ไม่ผ่าน = หยุดใช้ ประเมินผลกระทบ (ISO 9001 ข้อ 7.1.5)</p>
    </div>
    {#if writer}<div class="pg-act"><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> ขึ้นทะเบียนเครื่องมือ</button></div>{/if}
  </div>

  <div class="kcards">
    <button class="kcard {kc.soon ? 'k-amber' : ''}" class:on={tab === 'soon'} on:click={() => (tab = 'soon')}><span class="kc-ic"><Icon name="calendar" size={19} /></span><b>{kc.soon ?? 0}</b><span>ครบกำหนดใน {SOON} วัน</span></button>
    <button class="kcard {kc.overdue ? 'k-red' : ''}" class:on={tab === 'overdue'} on:click={() => (tab = 'overdue')}><span class="kc-ic"><Icon name="alert-triangle" size={19} /></span><b>{kc.overdue ?? 0}</b><span>เลยกำหนดสอบเทียบ</span></button>
    <button class="kcard" class:on={tab === 'oos'} on:click={() => (tab = 'oos')}><span class="kc-ic"><Icon name="wrench" size={19} /></span><b>{kc.oos ?? 0}</b><span>หยุดใช้งาน{kImpact ? ` · ค้างดำเนินการ ${kImpact}` : ''}</span></button>
    <button class="kcard" class:on={tab === 'all'} on:click={() => (tab = 'all')}><span class="kc-ic"><Icon name="gauge" size={19} /></span><b>{kc.all ?? 0}</b><span>เครื่องมือในทะเบียน</span></button>
  </div>

  <div class="split cal-split {d || creating ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัส ชื่อ เลขทะเบียน สถานที่ ผู้รับผิดชอบ" aria-label="ค้นหาเครื่องมือ" /></label>
        <select class="lsel" bind:value={scope} aria-label="แสดง">
          <option value="">ทุกเครื่อง</option>
          <option value="mine">ที่ฉันรับผิดชอบ</option>
          <option value="attn">ผลไม่ผ่าน · ค้างดำเนินการ</option>
        </select>
        {#if usedDepts.length > 1}
          <select class="lsel" bind:value={dept} aria-label="แผนก">
            <option value="">ทุกแผนก</option>
            {#each usedDepts as k}<option value={k}>{DEPTNAME[k] || k}</option>{/each}
          </select>
        {/if}
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading && !list.length}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="gauge" size={38} stroke={1.5} />
          <p>{!list.length ? 'ยังไม่มีทะเบียนเครื่องมือวัด — เริ่มจากเครื่องมือที่ใช้ตรวจรับ/ตรวจสอบผลิตภัณฑ์ (เวอร์เนียร์ ตลับเมตร เครื่องชั่ง เกจวัดความหนา)'
            : needle || scope || dept ? 'ไม่พบเครื่องมือที่ตรงกับคำค้น' : tab === 'soon' ? `ไม่มีเครื่องมือที่ครบกำหนดใน ${SOON} วัน` : tab === 'overdue' ? 'ไม่มีเครื่องมือที่เลยกำหนด' : 'ไม่มีเครื่องมือในแท็บนี้'}</p></div>
      {:else}
        <table class="dtable">
          <thead><tr><th>รหัส</th><th>เครื่องมือ</th><th class="c-who">แผนก / สถานที่</th><th class="c-last">สอบเทียบล่าสุด</th><th class="c-due">ครบกำหนด</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as x (x.id)}
              {@const st = stOf(x)}
              <tr class:sel={d?.id === x.id} tabindex="0" on:click={() => openDetail(x)} on:keydown={(k) => k.key === 'Enter' && openDetail(x)}>
                <td class="c-ref"><span class="ref">{x.code}</span></td>
                <td class="c-title"><span class="t">{x.name}</span><span class="s">{[x.rangeText, x.assetNo && 'ทะเบียน ' + x.assetNo, x.serialNo && 'S/N ' + x.serialNo].filter(Boolean).join(' · ') || '—'}</span></td>
                <td class="c-who">{x.dept ? DEPTNAME[x.dept] || x.dept : '—'}{#if x.location}<span class="s2">{x.location}</span>{/if}</td>
                <td class="c-last">{#if x.lastCal}{x.lastCal} <span class="rp r-{x.lastResult}">{RESULT[x.lastResult]}</span>{:else}<span class="mutx">ยังไม่เคย</span>{/if}</td>
                <td class="c-due">{#if x.nextDue}<span class="dd">{x.nextDue}</span>{#if x.status !== 'retired'}<span class="due-pill {dueCls(x)}">{dueText(x)}</span>{/if}{:else}—{/if}</td>
                <td class="c-st"><span class="stp {ST[st][1]}" title={x.statusReason || ''}>{ST[st][0]}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    {#if creating}
      <CalibrationNew {me} {METHOD} {addMonths} {today} on:close={closePanel} on:created={onCreated} />
    {:else if d && e}
      {@const st = stOf(d)}
      <aside class="dpanel" aria-label="รายละเอียด {d.code}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{d.code} <span class="stp {ST[st][1]}">{ST[st][0]}</span>{#if d.nextDue && d.status !== 'retired'}<span class="due-pill {dueCls(d)}">ครบ {d.nextDue}</span>{/if}</div>
            <h2>{d.name}</h2>
            <p>{[d.dept && (DEPTNAME[d.dept] || d.dept), d.location, d.ownerName && 'ผู้รับผิดชอบ ' + d.ownerName].filter(Boolean).join(' · ')}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          {#if msg}<div class="save-ok">{msg}</div>{/if}

          <div class="nextbox t-{next.tone}">
            <div class="nb-l">{cal ? 'บันทึกผลสอบเทียบ' : imp ? 'ประเมินผลกระทบ (7.1.5.2)' : next.label}</div>
            {#if cal}
              <div class="cal-form">
                <div class="fgrid">
                  <label class="fld"><span class="fl">วันที่สอบเทียบ <em>*</em></span><input type="date" max={today()} min={d.lastCal || undefined} bind:value={cal.calDate} aria-invalid={!!ce.date} />{#if ce.date}<span class="ferr">{ce.date}</span>{/if}</label>
                  <div class="fld"><span class="fl">ผล <em>*</em></span>
                    <div class="seg w-full rs">
                      {#each Object.entries(RESULT) as [k, l]}<button class:on={cal.result === k} class="r-{k}" on:click={() => { cal.result = k; ce.find = '' }}>{l}</button>{/each}
                    </div>
                  </div>
                  <label class="fld"><span class="fl">เลขที่ใบรับรอง / รายงาน <em>*</em></span><input bind:this={certEl} bind:value={cal.certRef} on:input={() => (ce.cert = '')} aria-invalid={!!ce.cert} placeholder="เช่น CERT-2026-0412" />{#if ce.cert}<span class="ferr">{ce.cert}</span>{/if}</label>
                  <label class="fld"><span class="fl">ผู้สอบเทียบ <em>*</em></span><input bind:this={provEl} bind:value={cal.provider} on:input={() => (ce.prov = '')} aria-invalid={!!ce.prov} placeholder="ห้องปฏิบัติการ / ผู้ทวนสอบ" />{#if ce.prov}<span class="ferr">{ce.prov}</span>{/if}</label>
                </div>
                {#if cal.result === 'pass'}
                  <div class="nd-auto"><Icon name="calendar" size={15} /> ครบกำหนดครั้งถัดไป <b>{calNext || '—'}</b> <span class="mutx">{cal.nextDue ? '(กำหนดเอง)' : `(อัตโนมัติ ทุก ${d.intervalMonths} เดือน)`}</span></div>
                {:else}
                  <div class="nb-warn">ไม่ผ่าน = เครื่องมือจะถูกหยุดใช้งานทันทีจนกว่าจะสอบเทียบผ่าน</div>
                {/if}
                <label class="fld"><span class="fl">ผลที่พบ / ความคลาดเคลื่อน{#if cal.result === 'fail'} <em>*</em>{/if}</span>
                  <textarea bind:this={findEl} rows="2" bind:value={cal.finding} on:input={() => (ce.find = '')} aria-invalid={!!ce.find} placeholder={d.acceptance ? 'เกณฑ์ยอมรับ: ' + d.acceptance : 'ค่าที่วัดได้ เทียบกับเกณฑ์ยอมรับ'}></textarea>
                  {#if ce.find}<span class="ferr">{ce.find}</span>{/if}</label>
                {#if cal.result === 'fail'}
                  <label class="chk"><input type="checkbox" bind:checked={cal.impactNow} /> ประเมินผลกระทบต่อผลการวัดที่ผ่านมาเลย (หรือทำภายหลังได้)</label>
                  {#if cal.impactNow}
                    <div class="seg w-full is">{#each Object.entries(IMPACT) as [k, l]}<button class:on={cal.impactResult === k} class="i-{k}" on:click={() => (cal.impactResult = k)}>{l}</button>{/each}</div>
                    <label class="fld"><span class="fl">การประเมินผลกระทบ <em>*</em></span><textarea bind:this={impEl} rows="2" bind:value={cal.impact} on:input={() => (ce.imp = '')} aria-invalid={!!ce.imp} placeholder="ผลการวัดตั้งแต่สอบเทียบผ่านครั้งก่อน ({d.lastResult === 'pass' ? d.lastCal : 'เริ่มใช้งาน'}) ยังเชื่อถือได้หรือไม่ ใช้วัดงาน/ล็อตใด"></textarea>{#if ce.imp}<span class="ferr">{ce.imp}</span>{/if}</label>
                    {#if cal.impactResult === 'affected'}<label class="fld"><span class="fl">การดำเนินการกับผลการวัด/ผลิตภัณฑ์ <em>*</em></span><textarea bind:this={impActEl} rows="2" bind:value={cal.impactAction} on:input={() => (ce.impAct = '')} aria-invalid={!!ce.impAct} placeholder="เช่น ตรวจซ้ำล็อตที่วัดด้วยเครื่องนี้ แจ้งลูกค้า กักกันสินค้า"></textarea>{#if ce.impAct}<span class="ferr">{ce.impAct}</span>{/if}</label>{/if}
                  {/if}
                {/if}
                <button class="more-tg" on:click={() => (calMore = !calMore)}><Icon name={calMore ? 'chevron-up' : 'chevron-down'} size={15} /> {calMore ? 'ซ่อน' : 'วิธีสอบเทียบ / กำหนดวันครบเอง'}</button>
                {#if calMore}
                  <div class="fgrid">
                    <label class="fld"><span class="fl">วิธี</span><select bind:value={cal.method}>{#each Object.entries(METHOD) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
                    {#if cal.result === 'pass'}<label class="fld"><span class="fl">ครบกำหนดครั้งถัดไป</span><input type="date" bind:value={cal.nextDue} min={cal.calDate} /><span class="fh">ว่าง = อัตโนมัติ</span></label>{/if}
                  </div>
                {/if}
                {#if calErr}<div class="merr">{calErr}</div>{/if}
                <div class="nb-btns">
                  <button class="btn-pri" disabled={busy} on:click={saveCal}><Icon name="save" size={15} /> {busy ? 'กำลังบันทึก…' : 'บันทึกผล'}</button>
                  <button class="btn-sec" on:click={() => (cal = null)}>ยกเลิก</button>
                </div>
              </div>
            {:else if imp}
              <div class="cal-form">
                <div class="nb-t">ช่วงผลการวัดที่อาจได้รับผลกระทบ: <b>{imp.since || 'เริ่มใช้งาน'} – {imp.calDate}</b></div>
                <div class="seg w-full is">{#each Object.entries(IMPACT) as [k, l]}<button class:on={imp.impactResult === k} class="i-{k}" on:click={() => (imp.impactResult = k)}>{l}</button>{/each}</div>
                <label class="fld"><span class="fl">การประเมิน / เหตุผล <em>*</em></span><textarea bind:this={impEl} rows="3" bind:value={imp.impact} on:input={() => (ie.imp = '')} aria-invalid={!!ie.imp} placeholder="เครื่องนี้ใช้วัดอะไร ความคลาดเคลื่อนทำให้ตัดสินผิดหรือไม่ ตรวจซ้ำด้วยเครื่องสำรองแล้วผลเป็นอย่างไร"></textarea>{#if ie.imp}<span class="ferr">{ie.imp}</span>{/if}</label>
                {#if imp.impactResult === 'affected'}<label class="fld"><span class="fl">การดำเนินการกับผลการวัด/ผลิตภัณฑ์ที่ได้รับผลกระทบ <em>*</em></span><textarea bind:this={impActEl} rows="2" bind:value={imp.impactAction} on:input={() => (ie.act = '')} aria-invalid={!!ie.act}></textarea>{#if ie.act}<span class="ferr">{ie.act}</span>{/if}</label>{/if}
                {#if impErr}<div class="merr">{impErr}</div>{/if}
                <div class="nb-btns">
                  <button class="btn-pri" disabled={busy} on:click={saveImpact}>{busy ? 'กำลังบันทึก…' : 'บันทึกการประเมิน'}</button>
                  <button class="btn-sec" on:click={() => (imp = null)}>ยกเลิก</button>
                </div>
              </div>
            {:else}
              <div class="nb-t">{next.text}</div>
              {#if d.overdue}<div class="nb-warn">เลยกำหนดแต่ยังอยู่ในสถานะใช้งาน — หยุดใช้หรือสอบเทียบทันที</div>{/if}
              <div class="nb-btns">
                {#if next.impact}<button class="btn-pri" on:click={() => startImpact(next.impact)}><Icon name="clipboard-check" size={15} /> ประเมินผลกระทบ</button>
                {:else if next.car}<button class="btn-pri" disabled={busy} on:click={() => raiseCar(next.car)}><Icon name="flag" size={15} /> เปิด CAR</button>
                {:else if next.cal}<button class={next.tone === 'act' ? 'btn-pri' : 'btn-sec'} on:click={startCal}><Icon name="gauge" size={15} /> บันทึกผลสอบเทียบ</button>{/if}
                {#if d.can?.resume}<button class="btn-sec" on:click={() => (acting = 'resume')}>กลับมาใช้งาน</button>{/if}
                {#if d.can?.reinstate}<button class="btn-sec" on:click={() => (acting = 'reinstate')}>นำกลับเข้าทะเบียน</button>{/if}
              </div>
            {/if}
          </div>

          <details class="dsec" open>
            <summary>ผลการสอบเทียบ ({d.calibrations.length})</summary>
            {#if d.calibrations.length}
              <ul class="kl">
                {#each d.calibrations as k (k.id)}
                  <li>
                    <div class="kl-h"><b>{k.calDate}</b><span class="rp r-{k.result}">{RESULT[k.result]}</span><span class="mutx">{METHOD[k.method] || k.method}</span>{#if k.nextDue}<span class="mutx kl-nd">ครบครั้งถัดไป {k.nextDue}</span>{/if}</div>
                    <div class="kl-c"><Icon name="file-text" size={14} /> {k.certRef || '—'}{k.provider ? ' · ' + k.provider : ''}</div>
                    {#if k.finding}<div class="kl-f">{k.finding}</div>{/if}
                    {#if k.result === 'fail'}
                      <div class="kl-imp">
                        {#if k.impactResult}
                          <span class="stp {k.impactResult === 'affected' ? 's-overdue' : 's-closed'}">{IMPACT[k.impactResult]}</span>
                          <div class="kl-f">{k.impact}</div>
                          {#if k.impactAction}<div class="kl-f">การดำเนินการ: {k.impactAction}</div>{/if}
                          <div class="mutx">ช่วง {k.affectedSince || 'เริ่มใช้งาน'} – {k.calDate} · ประเมินโดย {k.impactBy}</div>
                        {:else}<span class="stp s-overdue">ยังไม่ประเมินผลกระทบ</span>{/if}
                        <div class="kl-act">
                          {#if k.can?.impact && !(next.impact && next.impact.id === k.id)}<button class="lnk" on:click={() => startImpact(k)}>ประเมินผลกระทบ</button>{/if}
                          {#if k.carRef}<button class="lnk" on:click={() => gotoCar(k.carRef)}>{k.carRef} <Icon name="external-link" size={12} /></button>
                          {:else if k.can?.car && !(next.car && next.car.id === k.id)}<button class="lnk" disabled={busy} on:click={() => raiseCar(k)}>เปิด CAR</button>{/if}
                        </div>
                      </div>
                    {/if}
                    <div class="mutx">บันทึกโดย {k.recordedName} · {fmtWhen(k.recordedAt)}</div>
                  </li>
                {/each}
              </ul>
            {:else}<p class="dtext mutx">ยังไม่มีผลสอบเทียบ — ต้องสอบเทียบก่อนนำไปใช้งาน</p>{/if}
          </details>

          <details class="dsec" open={!!d.gaps?.length && editable}>
            <summary>ข้อมูลเครื่องมือ{#if d.gaps?.length && d.status !== 'retired'}<span class="gap-n">ขาด {d.gaps.length}</span>{/if}</summary>
            {#if d.gaps?.length && d.status !== 'retired'}<p class="dtext gaps">ยังไม่ครบ: {d.gaps.join(', ')}</p>{/if}
            <label class="fld"><span class="fl">ชื่อเครื่องมือ</span><input bind:value={e.name} disabled={!editable} /></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">ช่วงวัด</span><input bind:value={e.rangeText} disabled={!editable} /></label>
              <label class="fld"><span class="fl">ความแม่นยำ / ความละเอียด</span><input bind:value={e.accuracy} disabled={!editable} /></label>
              <label class="fld"><span class="fl">สถานที่ใช้งาน</span><input bind:value={e.location} disabled={!editable} /></label>
              <label class="fld"><span class="fl">แผนก</span><select bind:value={e.dept} disabled={!editable}><option value="">—</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
            </div>
            <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบ</span>
              <input bind:value={pq} on:input={findPeople} disabled={!editable} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
              {#if e.ownerCode}<span class="fh">{e.ownerName} ({e.ownerCode})</span>{/if}
              {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
            </div>
            <label class="fld"><span class="fl">เกณฑ์ยอมรับผลสอบเทียบ</span><input bind:value={e.acceptance} disabled={!editable} /></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">วิธีสอบเทียบ</span><select bind:value={e.calMethod} disabled={!editable}>{#each Object.entries(METHOD) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
              <label class="fld"><span class="fl">สอบเทียบทุก (เดือน)</span><input type="number" min="1" max="60" bind:value={e.intervalMonths} disabled={!editable} /></label>
              <label class="fld"><span class="fl">ครบกำหนดครั้งถัดไป</span><input type="date" bind:value={e.nextDue} disabled={!editable} /></label>
              <label class="fld"><span class="fl">เลขทะเบียนเดิม / ป้าย</span><input bind:value={e.assetNo} disabled={!editable} /></label>
              <label class="fld"><span class="fl">Serial No.</span><input bind:value={e.serialNo} disabled={!editable} /></label>
              <label class="fld"><span class="fl">ยี่ห้อ / รุ่น</span><input bind:value={e.maker} disabled={!editable} /></label>
            </div>
            <p class="dtext mutx !mt-2">ขึ้นทะเบียนโดย {d.createdName} · {fmtWhen(d.createdAt)}</p>
          </details>

          {#if d.history?.length}
            <details class="dsec">
              <summary>ประวัติ ({d.history.length})</summary>
              <ul class="hist">
                {#each [...d.history].reverse() as h}<li><span class="h-when">{fmtWhen(h.at)}</span><span><b>{h.actorName}</b> {EVENT[h.event] || h.event}{#if h.note} · {h.note}{/if}</span></li>{/each}
              </ul>
            </details>
          {/if}

          {#if d.can?.suspend || d.can?.retire}
            <div class="danger-row">
              {#if d.can?.suspend}<button class="link-danger" on:click={() => (acting = 'suspend')}>หยุดใช้งานเครื่องนี้</button>{/if}
              {#if d.can?.retire}<button class="link-danger" on:click={() => (acting = 'retire')}>ยกเลิกใช้งาน (จำหน่าย)</button>{/if}
            </div>
          {/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>

        {#if editable && dirty}
          <footer class="dp-f">
            <span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>
            <button class="btn-sec" disabled={saving} on:click={() => setDetail(d)}>ยกเลิกการแก้ไข</button>
            <button class="btn-pri" disabled={saving} on:click={saveDetail}>{saving ? 'กำลังบันทึก…' : 'บันทึก'}</button>
          </footer>
        {/if}
      </aside>
    {/if}
  </div>
</div>
{#if d || creating}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if ad}
  <DecisionDialog title={ad.title} message="{d.code} · {d.name}" {me} commentLabel={ad.comment} commentRequired withPin={false}
    confirmLabel={ad.label} danger={!!ad.danger} on:confirm={onAct} on:cancel={() => (acting = null)} />
{/if}

<style>
  @media (min-width: 1200px) { .split.cal-split.has-panel { grid-template-columns: minmax(0, 1fr) 500px; } }
  @media (max-width: 1199px) { .cal-split .dpanel { width: min(560px, 100%); } }
  .stp.s-retired { background: var(--canvas); color: var(--faint); text-decoration: line-through; }
  .rp { display: inline-block; padding: 1px 9px; border-radius: 999px; font-size: 12.5px; font-weight: 600; white-space: nowrap; }
  .rp.r-pass { background: #E5F5EC; color: var(--ok); }
  .rp.r-fail { background: #FDECEA; color: var(--danger); }
  .mutx { font-size: 12.5px; color: var(--faint); }
  .dtable .s2 { display: block; font-size: 12.5px; color: var(--mut); margin-top: 2px; }
  .dtable .c-last { white-space: nowrap; color: var(--mut); }
  .dtable .c-due .dd { display: block; color: var(--ink); }
  .dtable .c-due .due-pill { margin-top: 4px; }
  .dtable .c-st { white-space: nowrap; }
  .split.has-panel .dtable .c-last { display: none; }
  @media (max-width: 1199px) { .split.has-panel .dtable .c-last { display: table-cell; } }
  @media (max-width: 760px) {
    .dtable .c-last, .split.has-panel .dtable .c-last { display: block; grid-column: 1 / 3; font-size: 12.5px; }
    .dtable .c-due .dd { display: inline; margin-right: 6px; }
    .dtable .c-due .due-pill { margin-top: 0; }
    .kc-ic { display: none; }
  }

  .cal-form { display: flex; flex-direction: column; gap: 10px; width: 100%; }
  .nb-btns { display: flex; gap: 8px; flex-wrap: wrap; }
  .nd-auto { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; font-size: 14px; color: var(--ink); background: #fff; border: 1px solid var(--line); border-radius: 10px; padding: 8px 12px; }
  .seg.rs button.on.r-pass, .seg.is button.on.i-none { background: var(--ok); color: #fff; }
  .seg.rs button.on.r-fail, .seg.is button.on.i-affected { background: var(--danger); color: #fff; }
  .seg.w-full { background: #fff; border: 1px solid var(--line); }
  .chk { display: flex; align-items: center; gap: 8px; font-size: 13.5px; color: var(--ink); }

  .kl { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 12px; }
  .kl li { display: flex; flex-direction: column; gap: 4px; padding: 0 0 12px 12px; border-left: 2px solid var(--line); border-bottom: 1px solid var(--line); font-size: 13.5px; }
  .kl li:last-child { border-bottom: 0; padding-bottom: 0; }
  .kl-h { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .kl-nd { margin-left: auto; }
  .kl-c { display: flex; align-items: center; gap: 5px; color: var(--mut); overflow-wrap: anywhere; }
  .kl-f { white-space: pre-wrap; color: var(--ink); overflow-wrap: anywhere; }
  .kl-imp { display: flex; flex-direction: column; gap: 4px; align-items: flex-start; padding: 8px 10px; background: #FBFBFC; border-radius: 8px; }
  .kl-act { display: flex; gap: 12px; flex-wrap: wrap; }
  .lnk { display: inline-flex; align-items: center; gap: 4px; color: var(--brand); text-decoration: underline; background: none; border: 0; padding: 0; font: inherit; font-size: 13.5px; cursor: pointer; }
  .gaps { color: var(--warn); }
  .danger-row { display: flex; gap: 18px; flex-wrap: wrap; }
</style>
