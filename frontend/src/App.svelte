<script>
  import { onMount, tick } from 'svelte'
  import { api } from './lib/api.js'
  import Dashboard from './Dashboard.svelte'
  import LinksEdit from './LinksEdit.svelte'
  import DeptStatus from './DeptStatus.svelte'
  import Records from './Records.svelte'
  import Home from './Home.svelte'
  import Overview from './Overview.svelte'
  import DocStore from './DocStore.svelte'
  import Procedures from './Procedures.svelte'
  import Register from './Register.svelte'
  import Actions from './Actions.svelte'
  import AuditHub from './AuditHub.svelte'
  import Changes from './Changes.svelte'
  import RevControl from './RevControl.svelte'
  import Verify from './Verify.svelte'
  import ManagementReview from './ManagementReview.svelte'
  import InternalAudit from './InternalAudit.svelte'
  import Acks from './Acks.svelte'
  import TrainingMatrix from './TrainingMatrix.svelte'
  import Production from './Production.svelte'
  import AiChat from './AiChat.svelte'
  import Users from './Users.svelte'
  import Kpi from './Kpi.svelte'
  import Risks from './Risks.svelte'
  import Calibration from './Calibration.svelte'
  import Suppliers from './Suppliers.svelte'
  import Qc from './Qc.svelte'
  import Inbox from './Inbox.svelte'
  import AiActionCard from './AiActionCard.svelte'
  import AuditTrail from './AuditTrail.svelte'
  import Forms from './Forms.svelte'
  import Login from './Login.svelte'
  import ForcePin from './ForcePin.svelte'
  import MyAccount from './MyAccount.svelte'
  let showAccount = false
  import Checkin from './Checkin.svelte'
  import DocViewer from './DocViewer.svelte'
  import FilePreview from './FilePreview.svelte'
  import Icon from './Icon.svelte'
  import { MODULE_FORMS, deptsOf, deptLabel, DEPTS, DEPTNAME, setDepts } from './lib/const.js'
  import { visibleDepts } from './lib/deptFiles.js'

  const TABS = ['home', 'dash', 'stat', 'recs', 'ov', 'proc', 'reg', 'dcr', 'rev', 'act', 'mr', 'audit', 'forms', 'store', 'users', 'trail', 'ia', 'ack', 'tm', 'kpi', 'risk', 'cal', 'sup', 'qc']
  let tab = 'home'
  let docs = [], overview = []
  let links = [] // ลิงก์ภายนอกบนเมนู (ผู้ดูแลตั้งค่า)
  let linksEdit = false
  let openCode = null
  let openChangeId = null // เปิด DocViewer ที่คำขอเปลี่ยนแปลงใบนี้
  let pendingDocs = 0
  let pendingAcks = 0
  let dcrRefresh = 0
  let ovRefresh = 0
  let ovFile = null
  let loaded = false
  let loadErr = ''
  const JUMP_BASE = { type: '', dept: '', unreg: false, section: '', q: '' }
  let jump = { n: 0, ...JUMP_BASE }
  let me = null
  let aiEnabled = false // แชทผู้ช่วย ISO แสดงเมื่อเซิร์ฟเวอร์ตั้ง OPENAI_API_KEY แล้ว
  let pending = 0
  let checkinToken = ''
  let verifyToken = '' // #v=<token> จาก QR บนกระดาษ — หน้าตรวจสถานะเอกสาร ไม่ต้อง login
  let formLaunch = null
  const FOCUS0 = { kpi: '', risk: '', cal: '', sup: '', qc: '', act: '', forms: '', dcr: '', mr: '', ia: '' }
  let focus = { ...FOCUS0 } // เปิดรายการเฉพาะเมื่อมาจากงานของฉัน/เตรียม Audit
  let inboxRefresh = 0
  let bellRefresh = 0 // หน้างานของฉันเปิดดูแล้ว → อัปเดตเฉพาะกระดิ่ง (ไม่โหลดหน้างานของฉันซ้ำ ป้าย "ใหม่" ยังอยู่)

  // ---- โครงเมนูใหม่: เมนูหลักไม่เกิน 5 หมวด แต่ละหมวดมีแท็บย่อยด้านบนหน้า ----
  // พนักงานทั่วไปเห็น 3 หมวด (งานของฉัน · เอกสาร · งานคุณภาพ) ผู้อนุมัติ/ผู้ดูแลเห็นเพิ่ม ภาพรวม · ตั้งค่า
  const SECTIONS = [
    { key: 'me', icon: 'home', label: 'หน้าหลัก', pages: [['home', 'งานของฉัน']] },
    { key: 'form', icon: 'clipboard-list', label: 'แบบฟอร์มและบันทึก', pages: [['forms', 'กรอกแบบฟอร์ม'], ['recs', 'บันทึกที่กรอกแล้ว']] },
    { key: 'docs', icon: 'book-open', label: 'เอกสาร', pages: [
      ['reg', 'ทะเบียนเอกสาร'], ['stat', 'สถานะแต่ละแผนก'], ['proc', 'ตามกระบวนการ'], ['ov', 'ข้อมูลองค์กร'], ['store', 'ไฟล์ของแผนก'],
      ['ack', 'รับทราบ'], ['dcr', 'คำขอแก้ไข'], ['rev', 'ควบคุมฉบับ/สำเนา'],
    ] },
    { key: 'car', icon: 'flag', label: 'CAR / PAR', pages: [['act', 'CAR / PAR']] },
    { key: 'insp', icon: 'badge-check', label: 'การตรวจและประเมิน', pages: [['qc', 'ตรวจ QC'], ['ia', 'ตรวจติดตามภายใน'], ['cal', 'สอบเทียบเครื่องมือ'], ['sup', 'ประเมินผู้ขาย']] },
    { key: 'plan', icon: 'target', label: 'เป้าหมายและความเสี่ยง', pages: [['kpi', 'KPI'], ['risk', 'ความเสี่ยงและโอกาส'], ['mr', 'ทบทวนฝ่ายบริหาร']] },
    { key: 'prod', icon: 'package', label: 'สต็อก/สั่งผลิต', pages: [['prodsheet', 'สต็อกและสั่งผลิต']] },
    { key: 'train', icon: 'graduation-cap', label: 'การอบรม', pages: [['tm', 'Training matrix']] },
    { key: 'report', icon: 'trending-up', label: 'รายงาน', pages: [['dash', 'แดชบอร์ด'], ['audit', 'เตรียม Audit']] },
    { key: 'admin', icon: 'settings', label: 'ตั้งค่า', bottom: true, pages: [['users', 'ผู้ใช้และสิทธิ์'], ['trail', 'บันทึกการใช้งาน'], ['links', 'ลิงก์ภายนอก']] },
  ]
  // สิทธิ์เห็นหน้า (server ตรวจสิทธิ์ซ้ำทุกคำขอ) — หน้าที่ซ่อนยังเปิดได้จากงานของฉัน/กระดิ่ง
  $: isApprover = ['approver', 'admin'].includes(me?.role)
  $: hidden = new Set([
    ...(isApprover ? [] : ['tm', 'dash', 'audit', 'rev', 'trail']),
    ...(isApprover || me?.internalAuditor ? [] : ['ia']),
    ...(me?.role === 'viewer' ? ['mr', 'forms'] : []),
    ...(me?.role === 'admin' ? [] : ['users', 'links']),
    ...(me?.prodSheet ? [] : ['prodsheet']),
  ])
  $: sections = SECTIONS.map((s) => ({ ...s, pages: s.pages.filter(([k]) => !hidden.has(k)) })).filter((s) => s.pages.length)
  const sectionOf = (k) => SECTIONS.find((s) => s.pages.some(([p]) => p === k)) || SECTIONS[0]
  $: curSec = sectionOf(tab)
  $: curPages = (sections.find((s) => s.key === curSec.key) || curSec).pages
  // หน้าที่ซ่อนแต่เปิดมาจากงาน (เช่น อบรม) — แสดงแท็บนั้นชั่วคราวให้รู้ว่าอยู่ตรงไหน
  $: subTabs = curPages.some(([k]) => k === tab) ? curPages : [...curPages, curSec.pages.find(([k]) => k === tab)].filter(Boolean)
  $: badgeOf = { ack: pendingAcks, dcr: pendingDocs, forms: pending }
  $: secBadge = { me: 0, form: pending || 0, docs: (pendingAcks || 0) + (pendingDocs || 0) }
  $: curTitle = (subTabs.find(([k]) => k === tab) || [, curSec.label])[1]
  // ปุ่มย้อนกลับในระบบ: จำหน้าที่ผ่านมา (ตรงกับประวัติเบราว์เซอร์) แล้วกดกลับได้โดยไม่ต้องใช้ปุ่มของเบราว์เซอร์
  let backStack = []
  const pageTitle = (k) => { const s = sectionOf(k); return (s.pages.find(([p]) => p === k) || [, s.label])[1] }
  $: backTo = backStack.length ? pageTitle(backStack[backStack.length - 1]) : ''
  function goBack() {
    if (backStack.length) history.back()
  }
  let slim = false
  // เมนูซ้ายแบบกางลง: หมวดที่เปิดอยู่ (เปิดได้ทีละหมวด — หมวดของหน้าปัจจุบันกางเองอัตโนมัติ)
  let openSec = ''
  let procOpen = false // "ตามกระบวนการ" กางรายชื่อแผนก
  let flySec = '' // โหมดย่อเมนู: เมนูลอยของหมวดที่ชี้/แตะ
  let vw = 1440
  $: sl = slim && vw > 860 // มือถือใช้เมนูเต็มเสมอ
  $: openSec = curSec.key
  $: if (tab !== 'proc') procOpen = false
  // "ไฟล์ของแผนก" กางรายชื่อแผนกที่เห็นได้ (ส่วนกลาง + แผนกตนเอง · DCC/ผู้ดูแลเห็นทุกแผนก)
  let storeOpen = false, storeDept = null, storeInfo = { items: [], all: false }
  $: if (tab !== 'store') storeOpen = false
  $: storeDepts = [
    ...(storeInfo.all ? [['*', 'ทุกแผนก', storeInfo.items.length]] : []),
    ...visibleDepts(me, storeInfo.all, [...DEPTS, ...new Set(storeInfo.items.map((f) => f.dept).filter((d) => d && !DEPTS.includes(d)))])
      .map((d) => [d, d ? DEPTNAME[d] || d : 'ส่วนกลาง', storeInfo.items.filter((f) => (f.dept || '') === d).length]),
  ]
  $: storeCur = storeDept ?? (me?.dept && storeDepts.some(([d]) => d === me.dept) ? me.dept : '')
  function pickStoreDept(d) { flySec = ''; storeDept = d; pickPage('store'); drawer = false }
  const loadStore = () => api.store().then((r) => (storeInfo = { items: r.items || [], all: !!r.all })).catch(() => {})
  $: procDepts = deptsOf(docs || []).filter((dp) => (docs || []).some((d) => d.dept === dp)).map((dp) => [dp, deptLabel(dp, docs), docs.filter((d) => d.dept === dp).length])
  $: navPages = (s) => (s.key === curSec.key ? subTabs : s.pages)
  function toggleSec(s) {
    if (sl) { flySec = flySec === s.key ? '' : s.key; return }
    if (s.pages.length === 1) { flySec = ''; pickPage(s.pages[0][0]); return }
    openSec = openSec === s.key ? '' : s.key
  }
  function pickSub(k) {
    flySec = ''
    if (k === 'proc') {
      procOpen = tab === 'proc' ? !procOpen : true
      if (tab !== 'proc') { setJump({}); pickPage('proc'); if (vw <= 860) drawer = true } // มือถือ: ค้างเมนูไว้ให้เลือกแผนกต่อ
      return
    }
    if (k === 'store') {
      storeOpen = tab === 'store' ? !storeOpen : true
      if (tab !== 'store') { storeDept = null; pickPage('store'); if (vw <= 860) drawer = true }
      return
    }
    pickPage(k)
  }
  function pickDept(dp) { flySec = ''; setJump({ dept: dp }); pickPage('proc'); drawer = false }
  let drawer = false // เมนูข้างบนมือถือ
  let landed = false
  // หน้าเดิมที่ไม่มีสิทธิ์เห็น (เช่น ผู้ใช้และสิทธิ์ของ admin คนก่อน) → งานของฉัน
  $: if (me && loaded && !landed) { landed = true; if (hidden.has(tab)) goTab('home', true) }
  $: if (!me) landed = false
  let userMenu = false
  let newMenu = false
  // ปุ่ม "สร้างใหม่" ปุ่มเดียว แทนปุ่มสร้างที่กระจายอยู่ทุกหน้า
  const NEW_ITEMS = [
    { tab: 'act', icon: 'flag', label: 'แจ้งปัญหา (CAR / PAR)', sub: 'ของเสีย เครื่องเสีย ข้อร้องเรียน', act: 'new' },
    { tab: 'forms', icon: 'clipboard-list', label: 'กรอกแบบฟอร์ม', sub: 'ใบขอซื้อ ใบแจ้งซ่อม ฯลฯ' },
    { tab: 'qc', icon: 'badge-check', label: 'ตรวจ QC', sub: 'บันทึกผลตรวจของ Lot' },
    { tab: 'reg', icon: 'file-text', label: 'ขอแก้ไขเอกสาร', sub: 'เปิดเอกสาร แล้วกด "ขอแก้ไข"' },
  ]
  let newAct = 0 // สัญญาณให้หน้าเปิดฟอร์มสร้างใหม่ทันที
  function startNew(n) { focus = { ...FOCUS0 }; formLaunch = null; if (n.act) newAct = Date.now(); goTab(n.tab); tabKey += 1 }
  let searchOpen = false // ช่องค้นหาบนมือถือ
  function pickSection(s) {
    focus = { ...FOCUS0 }; formLaunch = null
    // กลับไปหน้าล่าสุดของหมวดนั้น
    let last = null
    try { last = localStorage.getItem('lastPage:' + s.key) } catch (e) {}
    goTab(s.pages.some(([k]) => k === last) ? last : s.pages[0][0])
  }
  function pickPage(k) { focus = { ...FOCUS0 }; formLaunch = null; if (k === 'links') { linksEdit = true; return } goTab(k) }

  async function loadDocs() { docs = await api.docs() }
  async function loadAll() {
    loadErr = ''
    try {
      await Promise.all([loadDocs(), api.overview().then((o) => (overview = o)), api.departments().then((r) => setDepts(r.items)).catch(() => {})])
      api.aiStatus().then((a) => (aiEnabled = !!a?.enabled)).catch(() => {})
      api.links().then((l) => (links = l?.items || [])).catch(() => {})
      loadStore()
      loaded = true
    } catch (e) { loadErr = 'โหลดข้อมูลไม่สำเร็จ: ' + e.message }
  }
  function loggedIn(user) {
    me = user
    if (user?.mustChangePin) return
    loadAll()
    refreshPending()
  }
  function refreshPending() {
    inboxRefresh += 1
    api.me().then((m) => { if (me && m.user) me = { ...me, internalAuditor: !!m.user.internalAuditor }; pending = m.pending || 0; pendingDocs = m.pendingDocs || 0; pendingAcks = m.pendingAcks || 0 }).catch(() => {})
  }
  async function logout() {
    try { await api.logout() } catch (e) {}
    localStorage.removeItem('isoToken')
    me = null
  }
  function onEform(e) {
    // แบบฟอร์มที่มีเมนูของระบบแทนแล้ว → ไปเมนูนั้น ไม่เปิดกรอกซ้ำ
    const mod = MODULE_FORMS[e.detail.code]
    if (mod) { openCode = null; goTab(mod[0]); return }
    formLaunch = { code: e.detail.code, mode: e.detail.mode, n: Date.now() }
    openCode = null
    goTab('forms')
  }
  onMount(async () => {
    const hash = location.hash || ''
    if (hash.startsWith('#checkin=')) checkinToken = decodeURIComponent(hash.slice('#checkin='.length))
    if (hash.startsWith('#v=')) verifyToken = decodeURIComponent(hash.slice('#v='.length))
    const onUnauth = () => { me = null }
    window.addEventListener('iso-unauth', onUnauth)
    window.addEventListener('hashchange', openFromHash)
    window.addEventListener('popstate', onPop)
    try { slim = localStorage.getItem('sideSlim') === '1' } catch (e) {}
    const qp = new URLSearchParams(location.search).get('p')
    try { const t = qp || localStorage.getItem('activeTab'); if (t && TABS.includes(t)) tab = t } catch (e) {}
    try { history.replaceState({ p: tab }, '', location.pathname + '?p=' + tab + location.hash) } catch (e) {}
    if (!checkinToken && !verifyToken && localStorage.getItem('isoToken')) {
      try {
        const m = await api.me()
        me = m.user
        pending = m.pending || 0
        pendingDocs = m.pendingDocs || 0
        pendingAcks = m.pendingAcks || 0
        if (!me?.mustChangePin) await loadAll()
      } catch (e) { me = null }
    }
  })
  /** เปลี่ยนหน้า + บันทึกในประวัติเบราว์เซอร์ ให้ปุ่มย้อนกลับของเบราว์เซอร์/มือถือกลับหน้าก่อนได้ */
  function goTab(k, replace = false) {
    if (k === 'links') { linksEdit = true; return }
    const changed = tab !== k
    if (changed && !replace) backStack = [...backStack, tab].slice(-30)
    tab = k
    try { localStorage.setItem('activeTab', k); localStorage.setItem('lastPage:' + sectionOf(k).key, k) } catch (e) {}
    const url = location.pathname + '?p=' + k + location.hash
    // ไปหน้าอื่นจากหน้าต่างเอกสาร: แทนที่รายการ "เปิดเอกสาร" ในประวัติ (ย้อนกลับแล้วไม่ค้างที่เอกสารที่ปิดไปแล้ว)
    const fromDoc = !!history.state?.doc
    try { if (replace || !changed || fromDoc) history.replaceState({ p: k }, '', url); else history.pushState({ p: k }, '', url) } catch (e) {}
    userMenu = false; searchOpen = false; drawer = false
    if (changed && typeof window !== 'undefined') window.scrollTo(0, 0)
  }
  // แท็บย่อยที่เลือกเลื่อนมาให้เห็นเสมอ (มือถือแท็บเลื่อนซ้ายขวาได้)
  $: if (tab) tick().then(() => document.querySelector('.side-nav .ss.cur')?.scrollIntoView({ block: 'nearest' }))
  function onPop(e) {
    const k = e.state?.p || new URLSearchParams(location.search).get('p')
    // ย้อนกลับขณะเปิดเอกสาร (ปุ่มเบราว์เซอร์/ปัดกลับบนมือถือ) = ปิดหน้าต่างเอกสาร
    if (!e.state?.doc && (openCode || ovFile)) { openCode = null; openChangeId = null; ovFile = null }
    if (!k || !TABS.includes(k) || k === tab) return
    // ย้อนกลับ = หน้าล่าสุดในรายการ · ไปข้างหน้า (ปุ่ม forward) = เพิ่มหน้าปัจจุบันเข้ารายการ
    if (backStack[backStack.length - 1] === k) backStack = backStack.slice(0, -1)
    else backStack = [...backStack, tab].slice(-30)
    tab = k; focus = { ...FOCUS0 }; formLaunch = null
  }
  function setJump(patch) {
    jump = { n: jump.n + 1, ...JUMP_BASE, ...patch }
  }
  function onGoto(e) {
    const d = e.detail || {}
    setJump({ type: d.type || '', dept: d.dept || '', unreg: !!d.unreg, section: d.section || '' })
    formLaunch = null
    focus = d.ref && d.tab in FOCUS0 ? { ...FOCUS0, [d.tab]: d.ref } : { ...FOCUS0 }
    // งานรับทราบเอกสาร: เปิดเอกสารนั้นให้อ่านและลงนามได้เลย
    if (d.kind === 'ack' && d.ref && docs.some((x) => x.code === d.ref)) { openCode = d.ref; openChangeId = null; ovFile = null }
    goTab(d.tab)
  }
  /** คลิกงานในกระดิ่ง: ไปหน้าที่เกี่ยวข้อง (KPI/ความเสี่ยงเปิดรายการนั้นทันที) — เปลี่ยน key เพื่อโหลดหน้าใหม่แม้อยู่หน้าเดิม */
  let tabKey = 0
  function onInbox(e) {
    if (e.detail?.kind === 'ai') { aiactId = +e.detail.ref; bellRefresh += 1; return }
    onGoto(e)
    tabKey += 1
  }

  // ---- ค้นหาส่วนกลาง (ทะเบียน + ภาพรวมองค์กร) ----
  let gq = ''
  let gsFocus = -1
  $: ovFlat = (overview || []).flatMap((s) =>
    (s.groups || []).flatMap((g) =>
      (g.items || []).map((f) => ({ ...f, section: s.name, sectionKey: s.key }))))
  $: gsNeedle = gq.toLowerCase()
  $: gsDocs = gq.trim().length < 1 ? [] : docs
    .filter((d) => d.code.toLowerCase().includes(gsNeedle) || d.name.toLowerCase().includes(gsNeedle))
    .slice(0, 8)
  $: gsOv = gq.trim().length < 1 ? [] : ovFlat
    .filter((f) => f.name.toLowerCase().includes(gsNeedle))
    .slice(0, 8)
  $: gsAll = [...gsDocs.map((d) => ({ k: 'doc', d })), ...gsOv.map((f) => ({ k: 'ov', f }))]
  function clearSearch() { gq = ''; gsFocus = -1 }
  function gsOpenDoc(code) {
    openCode = code; ovFile = null; clearSearch()
  }
  /** เปิดไฟล์ภาพรวม — ถ้าอยู่ในทะเบียนให้ใช้ DocViewer (แก้แล้วอัปเดทเป็นเวอร์ชันใหม่) */
  function openOvFile(f) {
    const norm = (p) => (p || '').replace(/\\/g, '/')
    const registered = docs.find((d) => norm(d.path) === norm(f.path))
    openCode = registered?.code ?? null
    openChangeId = null
    ovFile = registered ? null : f
  }
  function gsOpenOv(f) {
    setJump({ section: f.sectionKey })
    goTab('ov')
    openOvFile(f)
    clearSearch()
  }
  function openOvPath(path) {
    const f = ovFlat.find((x) => x.path === path)
    if (f) gsOpenOv(f)
  }
  /** ลิงก์ส่งต่อ #doc=<รหัส> / #ov=<พาธ> (จากแชทผู้ช่วย) — เปิดเอกสาร/ไฟล์นั้นเมื่อโหลดข้อมูลแล้ว */
  let aiactId = null // การ์ดยืนยันคำสั่งแก้ไขจากผู้ช่วย (ลิงก์ #aiact=<id> จาก ChatGPT/Dots หรือกระดิ่ง)
  function openFromHash() {
    const h = location.hash || ''
    if (loaded && h.startsWith('#aiact=')) { aiactId = +h.slice(7) || null; history.replaceState(null, '', location.pathname + location.search); return }
    if (!loaded || !(h.startsWith('#doc=') || h.startsWith('#ov='))) return
    const v = decodeURIComponent(h.slice(h.indexOf('=') + 1))
    history.replaceState(null, '', location.pathname + location.search)
    if (h.startsWith('#doc=')) { if (docs.some((d) => d.code === v)) gsOpenDoc(v) } else openOvPath(v)
  }
  $: if (loaded) openFromHash()
  function gsPick(it) {
    if (it.k === 'doc') gsOpenDoc(it.d.code)
    else gsOpenOv(it.f)
  }
  function gsKey(e) {
    if (!gsAll.length) return
    if (e.key === 'ArrowDown') { e.preventDefault(); gsFocus = Math.min(gsFocus + 1, gsAll.length - 1) }
    else if (e.key === 'ArrowUp') { e.preventDefault(); gsFocus = Math.max(gsFocus - 1, 0) }
    else if (e.key === 'Enter' && gsFocus >= 0) gsPick(gsAll[gsFocus])
    else if (e.key === 'Escape') clearSearch()
  }
  function gsBlur() {
    setTimeout(() => { gq = '' }, 150)
  }

  $: openDoc = openCode ? docs.find((d) => d.code === openCode) : null
  function open(e) { openCode = e.detail; openChangeId = null; ovFile = null }
  function openChange(e) { openCode = e.detail.code; openChangeId = e.detail.change; ovFile = null }
  function closeDoc() { openCode = null; openChangeId = null }
  // หน้าต่างเอกสาร/ไฟล์ = หนึ่งรายการในประวัติเบราว์เซอร์: เปิด → เพิ่มรายการ · ปิดด้วยปุ่ม X → ถอยรายการนั้นออก
  $: docOpen = !!(openDoc || ovFile)
  let docWas = false
  $: if (docOpen !== docWas) {
    docWas = docOpen
    try {
      if (docOpen && !history.state?.doc) history.pushState({ p: tab, doc: 1 }, '', location.pathname + '?p=' + tab)
      else if (!docOpen && history.state?.doc) history.back()
    } catch (e) {}
  }
  async function onSaved() {
    await loadDocs()
    refreshPending()
    dcrRefresh += 1
    ovRefresh += 1
  }
</script>

<svelte:window bind:innerWidth={vw} />

{#if checkinToken}
  <Checkin token={checkinToken} />
{:else if verifyToken}
  <Verify token={verifyToken} />
{:else if !me}
  <Login onOk={loggedIn} />
{:else if me.mustChangePin}
  <ForcePin {me} onDone={() => { localStorage.removeItem('isoToken'); me = null }} onLogout={logout} />
{:else}
<div class="shell2 {slim ? 'slim' : ''}">
  <aside class="side {drawer ? 'is-open' : ''}" aria-label="เมนูหลัก">
    <button class="side-brand" on:click={() => goTab('home')} title="หน้าหลัก">
      <span class="logo">KG</span><span class="sb-tx">ISO 9001<small>ระบบควบคุมเอกสาร</small></span>
    </button>
    {#if me.role !== 'viewer'}
      <div class="side-new">
        <button class="newbtn" on:click={() => (newMenu = !newMenu)} aria-haspopup="menu" aria-expanded={newMenu} title="สร้างใหม่"><Icon name="plus" size={18} /><span class="sb-tx">สร้างใหม่</span></button>
        {#if newMenu}
          <div class="um-bg" on:click={() => (newMenu = false)} aria-hidden="true"></div>
          <div class="new-panel" role="menu">
            {#each NEW_ITEMS.filter((n) => !hidden.has(n.tab)) as n}
              <button role="menuitem" on:click={() => { newMenu = false; startNew(n) }}><Icon name={n.icon} size={18} /><span><b>{n.label}</b><small>{n.sub}</small></span></button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
    <nav class="side-nav">
      {#each sections.filter((x) => !x.bottom) as s (s.key)}
        {@const multi = s.pages.length > 1}
        {@const isOpen = multi && !sl && openSec === s.key}
        <div role="group" class="sg {isOpen ? 'is-exp' : ''} {flySec === s.key ? 'fly' : ''}" on:mouseenter={() => { if (sl) flySec = s.key }} on:mouseleave={() => { if (flySec === s.key) flySec = '' }}>
          <button class="sn {curSec.key === s.key ? 'on' : ''}" aria-current={!multi && curSec.key === s.key ? 'page' : undefined} aria-expanded={multi ? isOpen : undefined} title={s.label} on:click={() => toggleSec(s)}>
            <Icon name={s.icon} size={19} /><span class="sb-tx">{s.label}</span>{#if secBadge[s.key] && !isOpen}<i class="sn-n">{secBadge[s.key]}</i>{/if}
            {#if multi}<span class="sg-chev"><Icon name="chevron-down" size={15} /></span>{/if}
          </button>
          {#if isOpen || (sl && flySec === s.key)}
            <ul class="sg-sub" aria-label={s.label}>
              {#if sl}<li class="sg-fh">{s.label}</li>{/if}
              {#each navPages(s) as [k, label]}
                <li>
                  <button class="ss {tab === k && !(k === 'proc' && procOpen) && !(k === 'store' && storeOpen) ? 'on' : ''} {tab === k ? 'cur' : ''}" aria-current={tab === k ? 'page' : undefined} aria-expanded={k === 'proc' && !sl ? procOpen : k === 'store' && !sl ? storeOpen : undefined} on:click={() => pickSub(k)}>
                    <span class="ss-tx">{label}</span>{#if badgeOf[k]}<i class="sn-n">{badgeOf[k]}</i>{/if}
                    {#if k === 'proc' && !sl && procDepts.length}<span class="sg-chev {procOpen ? 'up' : ''}"><Icon name="chevron-down" size={14} /></span>{/if}
                    {#if k === 'store' && !sl && storeDepts.length > 1}<span class="sg-chev {storeOpen ? 'up' : ''}"><Icon name="chevron-down" size={14} /></span>{/if}
                  </button>
                  {#if k === 'proc' && procOpen && !sl}
                    <ul class="sg-sub3" aria-label="แผนก">
                      <li><button class="s3 {tab === 'proc' && !jump.dept ? 'on' : ''}" on:click={() => pickDept('')}><span class="ss-tx">ทุกแผนก</span><small>{(docs || []).length}</small></button></li>
                      {#each procDepts as [dp, name, n]}
                        <li><button class="s3 {tab === 'proc' && jump.dept === dp ? 'on' : ''}" on:click={() => pickDept(dp)}><span class="ss-tx">{name}</span><small>{n}</small></button></li>
                      {/each}
                    </ul>
                  {/if}
                  {#if k === 'store' && storeOpen && !sl && storeDepts.length > 1}
                    <ul class="sg-sub3" aria-label="แผนก">
                      {#each storeDepts as [dp, name, n]}
                        <li><button class="s3 {tab === 'store' && storeCur === dp ? 'on' : ''}" on:click={() => pickStoreDept(dp)}><span class="ss-tx">{name}</span><small>{n}</small></button></li>
                      {/each}
                    </ul>
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/each}
      {#if links.length || me.role === 'admin'}
        <div class="sl-h"><span class="sb-tx">ลิงก์ภายนอก</span>{#if me.role === 'admin'}<button class="sl-edit" title="แก้ไขลิงก์ภายนอก" aria-label="แก้ไขลิงก์ภายนอก" on:click={() => { drawer = false; linksEdit = true }}><Icon name="pen-line" size={13} /></button>{/if}</div>
        {#each links as l}
          <a class="sn sn-link" href={l.url} target="_blank" rel="noopener noreferrer" title="{l.title} (เปิดแท็บใหม่)" on:click={() => (drawer = false)}><Icon name="file-spreadsheet" size={19} /><span class="sb-tx">{l.title}</span><span class="sl-ext"><Icon name="external-link" size={13} /></span></a>
        {:else}
          <button class="sn sn-link" title="เพิ่มลิงก์ Google Sheets" on:click={() => { drawer = false; linksEdit = true }}><Icon name="plus" size={19} /><span class="sb-tx">เพิ่มลิงก์ Google Sheets</span></button>
        {/each}
      {/if}
    </nav>
    <div class="side-foot">
      {#each sections.filter((x) => x.bottom) as s (s.key)}
        {@const isOpen = !sl && openSec === s.key}
        <div role="group" class="sg {isOpen ? 'is-exp' : ''} {flySec === s.key ? 'fly up' : ''}" on:mouseenter={() => { if (sl) flySec = s.key }} on:mouseleave={() => { if (flySec === s.key) flySec = '' }}>
          <button class="sn {curSec.key === s.key ? 'on' : ''}" aria-expanded={isOpen} title={s.label} on:click={() => toggleSec(s)}><Icon name={s.icon} size={19} /><span class="sb-tx">{s.label}</span><span class="sg-chev"><Icon name="chevron-down" size={15} /></span></button>
          {#if isOpen || (sl && flySec === s.key)}
            <ul class="sg-sub">
              {#if sl}<li class="sg-fh">{s.label}</li>{/if}
              {#each navPages(s) as [k, label]}
                <li><button class="ss {tab === k ? 'on cur' : ''}" aria-current={tab === k ? 'page' : undefined} on:click={() => pickSub(k)}><span class="ss-tx">{label}</span></button></li>
              {/each}
            </ul>
          {/if}
        </div>
      {/each}
      <button class="sn slim-btn" title={slim ? 'ขยายเมนู' : 'ย่อเมนู'} on:click={() => { slim = !sl; try { localStorage.setItem('sideSlim', slim ? '1' : '0') } catch (e) {} }}><Icon name={slim ? 'chevrons-right' : 'chevrons-left'} size={19} /><span class="sb-tx">ย่อเมนู</span></button>
    </div>
  </aside>
  {#if drawer}<div class="side-shade" on:click={() => (drawer = false)} aria-hidden="true"></div>{/if}

  <div class="body">
  <header class="hdr2">
    <button class="ibtn m-only" aria-label="เปิดเมนู" on:click={() => (drawer = true)}><Icon name="menu" size={22} /></button>
    {#if backTo}<button class="hback" title="ย้อนกลับไป {backTo}" aria-label="ย้อนกลับไป {backTo}" on:click={goBack}><Icon name="arrow-left" size={17} /><span class="hb-tx">{backTo}</span></button>{/if}
    <div class="crumb"><span class="cr-sec">{curSec.label}</span>{#if curSec.pages.length > 1}<Icon name="chevron-right" size={14} /><b>{curTitle}</b>{/if}</div>
      {#if loaded}
        <div class="gsearch {searchOpen ? 'is-open' : ''}">
          <span class="gs-ic"><Icon name="search" size={16} /></span>
          <input
            placeholder="ค้นหาเอกสาร — รหัส หรือชื่อ"
            aria-label="ค้นหาเอกสาร"
            bind:value={gq}
            on:keydown={gsKey}
            on:blur={gsBlur}
          />
          {#if gq.trim()}
            <div class="gs-results">
              {#if gsAll.length}
                {#if gsDocs.length}
                  <div class="gs-sec">ทะเบียนเอกสาร</div>
                  {#each gsDocs as d, i}
                    <div class="gs-item {gsFocus === i ? 'sel' : ''}" role="button" tabindex="-1" on:mousedown|preventDefault={() => gsOpenDoc(d.code)}>
                      <span class="code">{d.code}</span><span class="nm">{d.name}</span><span class="dp">{d.deptName}</span>
                    </div>
                  {/each}
                {/if}
                {#if gsOv.length}
                  <div class="gs-sec">ข้อมูลองค์กร</div>
                  {#each gsOv as f, i}
                    <div class="gs-item {gsFocus === gsDocs.length + i ? 'sel' : ''}" role="button" tabindex="-1" on:mousedown|preventDefault={() => gsOpenOv(f)}>
                      <span class="ov-ic text-brand"><Icon name="folder" size={14} /></span><span class="nm">{f.name}</span><span class="dp">{f.section}</span>
                    </div>
                  {/each}
                {/if}
              {:else}
                <div class="gs-empty">ไม่พบเอกสารที่ตรงกับ “{gq}”</div>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
      <div class="hdr-tools">
        {#if loaded}<button class="ibtn m-only" aria-label="ค้นหาเอกสาร" on:click={() => (searchOpen = !searchOpen)}><Icon name={searchOpen ? 'x' : 'search'} size={20} /></button>{/if}
        <Inbox refresh={inboxRefresh + bellRefresh} on:go={onInbox} />
        <div class="umenu">
          <button class="avatar" aria-haspopup="menu" aria-expanded={userMenu} title={me.name} on:click={() => (userMenu = !userMenu)}>{(me.name || '?').trim().slice(0, 1)}</button>
          {#if userMenu}
            <div class="um-bg" on:click={() => (userMenu = false)} aria-hidden="true"></div>
            <div class="um-panel" role="menu">
              <div class="um-who"><b>{me.name}</b><small>{me.empCode || me.code || ''} · {({ admin: 'ผู้ดูแลระบบ', approver: 'ผู้อนุมัติ', preparer: 'ผู้จัดทำ', viewer: 'ดูอย่างเดียว' })[me.role] || me.role}</small></div>
              <button role="menuitem" on:click={() => { userMenu = false; showAccount = true }}><Icon name="pen-line" size={16} /> ชื่อ / ลายเซ็น / เปลี่ยน PIN</button>
              <button role="menuitem" class="danger" on:click={() => { userMenu = false; logout() }}><Icon name="log-out" size={16} /> ออกจากระบบ</button>
            </div>
          {/if}
        </div>
      </div>
  </header>

  <main class="wrap">
    {#if loadErr}
      <div class="merr"><span>{loadErr}</span><button class="retry" on:click={loadAll}>ลองใหม่</button></div>
    {/if}
    {#if !loaded}
      <div class="loadwrap"><span class="spin"></span><p class="note m-0">กำลังโหลด…</p></div>
    {:else if tab === 'home'}
      <Home {me} {pendingAcks} {links} refresh={inboxRefresh} on:goto={onInbox} on:seen={() => (bellRefresh += 1)} />
    {:else if tab === 'stat'}
      <DeptStatus {docs} {me} on:open={open} />
    {:else if tab === 'recs'}
      <Records {me} on:eform={onEform} on:goto={onInbox} />
    {:else if tab === 'dash'}
      <Dashboard {docs} {overview} {me} on:open={open} on:goto={onGoto} />
    {:else if tab === 'ov'}
      <Overview {overview} {jump} {me} refresh={ovRefresh} on:preview={(e) => openOvFile(e.detail)} on:changed={() => api.overview().then((o) => (overview = o))} />
    {:else if tab === 'store'}
      <DocStore {me} dept={storeCur} on:dept={(e) => (storeDept = e.detail)} on:loaded={(e) => (storeInfo = e.detail)} on:open={open} on:registered={() => loadDocs()} />
    {:else if tab === 'proc'}
      <Procedures {docs} {jump} on:open={open} />
    {:else if tab === 'reg'}
      <Register {docs} {jump} {me} on:open={open} on:registered={async (e) => { await loadDocs(); openCode = e.detail.code; openChangeId = null; ovFile = null }} />
    {:else if tab === 'dcr'}
      {#key tabKey}<Changes {me} focus={focus.dcr} refresh={dcrRefresh} on:open={openChange} />{/key}
    {:else if tab === 'rev'}
      {#key tabKey}<RevControl {me} refresh={dcrRefresh} on:open={open} />{/key}
    {:else if tab === 'prodsheet'}
      <Production {me} />
    {:else if tab === 'tm'}
      <TrainingMatrix {me} {docs} on:open={open} />
    {:else if tab === 'ack'}
      <Acks {me} {docs} refresh={dcrRefresh} on:open={open} />
    {:else if tab === 'ia'}
      {#key tabKey}<InternalAudit {me} {docs} focus={focus.ia} />{/key}
    {:else if tab === 'mr'}
      {#key tabKey}<ManagementReview {me} focus={focus.mr} on:doc={(e) => { openCode = docs.some((d) => d.code === e.detail) ? e.detail : openCode }} />{/key}
    {:else if tab === 'trail'}
      <AuditTrail {me} />
    {:else if tab === 'users'}
      <Users {me} />
    {:else if tab === 'kpi'}
      {#key tabKey}<Kpi {me} focus={focus.kpi} on:goto={onGoto} />{/key}
    {:else if tab === 'risk'}
      {#key tabKey}<Risks {me} focus={focus.risk} on:goto={onGoto} />{/key}
    {:else if tab === 'cal'}
      {#key tabKey}<Calibration {me} focus={focus.cal} on:goto={onGoto} />{/key}
    {:else if tab === 'sup'}
      {#key tabKey}<Suppliers {me} focus={focus.sup} on:goto={onGoto} />{/key}
    {:else if tab === 'qc'}
      {#key tabKey}<Qc {me} focus={focus.qc} on:goto={onGoto} />{/key}
    {:else if tab === 'act'}
      {#key tabKey}<Actions {docs} {me} focus={focus.act} {newAct} />{/key}
    {:else if tab === 'audit'}
      <AuditHub {docs} {me} on:open={open} on:goto={onGoto} />
    {:else if tab === 'forms'}
      {#key tabKey}<Forms launch={formLaunch} {me} focus={focus.forms} on:changed={refreshPending} on:goto={onGoto} />{/key}
    {/if}
  </main>

  <footer class="foot2">
    <span>© 2569 บริษัท เค การ์เด้น แอนด์ เฟนซ์ จำกัด</span>
    <span>ระบบควบคุมเอกสาร ISO 9001:2015</span>
    {#if links.length}<span class="foot-links">{#each links as l}<a href={l.url} target="_blank" rel="noopener noreferrer">{l.title}</a>{/each}</span>{/if}
  </footer>
  </div>
</div>

{#if aiactId}
  <div class="sgbg" role="presentation" on:click|self={() => { aiactId = null; bellRefresh += 1 }}>
    <div class="sgbox wide" role="dialog" aria-label="ยืนยันคำสั่งแก้ไข">
      <h3>ยืนยันคำสั่งแก้ไขข้อมูล</h3>
      <p class="sgs">ผู้ช่วย AI เสนอการแก้ไขตามที่คุณสั่ง ตรวจค่าเดิม → ค่าใหม่ แล้วกดยืนยันเพื่อบันทึก</p>
      <AiActionCard id={aiactId} />
      <div class="flex justify-end mt-3"><button class="mbtn gh" on:click={() => { aiactId = null; bellRefresh += 1; inboxRefresh += 1 }}>ปิด</button></div>
    </div>
  </div>
{/if}
{#if me?.role === 'admin' && linksEdit}<LinksEdit {links} on:close={() => (linksEdit = false)} on:saved={(e) => { links = e.detail; linksEdit = false }} />{/if}
{#if me && aiEnabled}<AiChat {docs} on:open={open} on:openov={(e) => openOvPath(e.detail)} />{/if}
{#if openDoc}
  {#key openDoc.code}
    <DocViewer doc={openDoc} {me} initialChange={openChangeId} on:close={closeDoc} on:saved={onSaved} on:eform={onEform} on:goto={(e) => { closeDoc(); onInbox(e) }} />
  {/key}
{/if}
{#if ovFile}
  {#key ovFile.path}
    <FilePreview file={ovFile} {me} on:close={() => (ovFile = null)} on:saved={onSaved} />
  {/key}
{/if}
{#if showAccount}<MyAccount {me} on:renamed={(e) => (me = { ...me, name: e.detail.name })} on:close={() => (showAccount = false)} on:relogin={() => { localStorage.removeItem('isoToken'); location.reload() }} />{/if}
{/if}
