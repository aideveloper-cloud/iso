<script>
  import { onMount } from 'svelte'
  import { api } from './lib/api.js'
  import Dashboard from './Dashboard.svelte'
  import DeptStatus from './DeptStatus.svelte'
  import LinksEdit from './LinksEdit.svelte'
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
  import { MODULE_FORMS } from './lib/const.js'

  const TABS = ['home', 'dash', 'stat', 'ov', 'proc', 'reg', 'dcr', 'rev', 'act', 'mr', 'audit', 'forms', 'store', 'users', 'trail', 'ia', 'ack', 'tm', 'kpi', 'risk', 'cal', 'sup', 'qc']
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
  let slim = false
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

  // เมนูจัดตามงานที่ทำบ่อย: งานประจำวันอยู่บนสุด · งานของผู้ควบคุมเอกสาร/ผู้ตรวจแสดงเฉพาะบทบาทที่ใช้
  const NAV = [
    { group: 'ภาพรวม', items: [['home', 'bell', 'งานของฉัน'], ['dash', 'dashboard', 'แดชบอร์ด'], ['stat', 'list-checks', 'สถานะเอกสารแต่ละแผนก']] },
    { group: 'งานประจำวัน', items: [
      ['qc', 'badge-check', 'QC ตรวจสอบคุณภาพ'],
      ['ack', 'circle-check', 'การรับทราบเอกสาร'],
      ['dcr', 'clipboard-check', 'คำขอเปลี่ยนแปลงเอกสาร'],
    ] },
    { group: 'คลังเอกสาร', items: [
      ['ov', 'folder', '1 · ภาพรวมองค์กร'],
      ['proc', 'clipboard-list', '2 · วิธีปฏิบัติงาน และเอกสารแนบ'],
      ['reg', 'library', 'ทะเบียนเอกสารทั้งหมด'],
      ['store', 'files', 'คลังเก็บเอกสาร'],
    ] },
    { group: 'ติดตามระบบคุณภาพ', items: [
      ['act', 'clipboard-check', 'CAR / DAR / PAR'],
      ['kpi', 'target', 'วัตถุประสงค์คุณภาพ (KPI)'],
      ['risk', 'shield-alert', 'ความเสี่ยงและโอกาส'],
      ['cal', 'gauge', 'เครื่องมือวัดและสอบเทียบ'],
      ['sup', 'truck', 'ผู้ขายและการประเมิน'],
      ['tm', 'user', 'Training matrix'],
      ['ia', 'list-checks', 'ตรวจติดตามภายใน'],
      ['mr', 'building', 'ทบทวนฝ่ายบริหาร'],
    ] },
  ]

  // เมนูผู้ควบคุมเอกสาร/ผู้ดูแล แสดงเฉพาะบทบาทที่ใช้ (server ตรวจสิทธิ์ซ้ำทุกคำขอ)
  $: adminItems = [
    ...(['approver', 'admin'].includes(me?.role) ? [['rev', 'shield-check', 'ควบคุมฉบับ / สำเนา'], ['audit', 'list-checks', 'เตรียม Audit'], ['trail', 'list-checks', 'บันทึกการใช้งาน']] : []),
    ...(me?.role === 'admin' ? [['users', 'user', 'ผู้ใช้และสิทธิ์']] : []),
  ]
  // เมนูที่พนักงานทั่วไปไม่ได้ใช้ — ซ่อนให้เหลือเฉพาะงานของตัวเอง (server ตรวจสิทธิ์ซ้ำทุกคำขอ)
  $: isApprover = ['approver', 'admin'].includes(me?.role)
  $: hidden = new Set([
    ...(isApprover ? [] : ['tm', 'dash']),
    ...(isApprover || me?.internalAuditor ? [] : ['ia']),
    ...(me?.role === 'viewer' ? ['mr'] : []),
  ])
  $: navBase = NAV.map((g) => ({ ...g, items: g.items.filter(([k]) => !hidden.has(k)) })).filter((g) => g.items.length)
  $: nav = adminItems.length ? [...navBase, { group: 'ผู้ควบคุมเอกสาร / ผู้ดูแล', items: adminItems }] : navBase
  // เมนูที่ซ่อนยังเปิดได้จากงานของฉัน/กระดิ่ง (เช่น งานอบรมของพนักงาน) — แค่ไม่เริ่มต้นที่หน้านั้นตอนเข้าระบบ
  let landed = false
  // หน้าเดิมที่ไม่อยู่ในเมนูของคนนี้ (เช่น ผู้ใช้และสิทธิ์ของ admin คนก่อน) → งานของฉัน
  $: if (me && loaded && !landed) { landed = true; if (tab !== 'forms' && !nav.some((g) => g.items.some(([k]) => k === tab))) goTab('home') }
  $: if (!me) landed = false
  let navOpen = false // เมนูบนมือถือ

  async function loadDocs() { docs = await api.docs() }
  async function loadAll() {
    loadErr = ''
    try {
      await Promise.all([loadDocs(), api.overview().then((o) => (overview = o))])
      api.aiStatus().then((a) => (aiEnabled = !!a?.enabled)).catch(() => {})
      api.links().then((l) => (links = l?.items || [])).catch(() => {})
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
    try { const t = localStorage.getItem('activeTab'); if (t && TABS.includes(t)) tab = t } catch (e) {}
    try { slim = localStorage.getItem('sidebarSlim') === '1' } catch (e) {}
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
  function goTab(k) {
    tab = k
    try { localStorage.setItem('activeTab', k) } catch (e) {}
  }
  function toggleSidebar() {
    slim = !slim
    try { localStorage.setItem('sidebarSlim', slim ? '1' : '0') } catch (e) {}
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
  async function onSaved() {
    await loadDocs()
    refreshPending()
    dcrRefresh += 1
    ovRefresh += 1
  }
</script>

{#if checkinToken}
  <Checkin token={checkinToken} />
{:else if verifyToken}
  <Verify token={verifyToken} />
{:else if !me}
  <Login onOk={loggedIn} />
{:else if me.mustChangePin}
  <ForcePin {me} onDone={() => { localStorage.removeItem('isoToken'); me = null }} onLogout={logout} />
{:else}
<div class="app">
  <button class="navtoggle" aria-label="เปิดเมนู" on:click={() => (navOpen = !navOpen)}><Icon name={navOpen ? 'x' : 'menu'} size={20} /> <span>เมนู</span></button>
  {#if navOpen}<div class="navshade" on:click={() => (navOpen = false)} aria-hidden="true"></div>{/if}
  <aside class="sidebar {slim ? 'slim' : ''} {navOpen ? 'navopen' : ''}">
    <div class="brand">
      <div class="logo">KG</div>
      <div class="tx"><b>ระบบควบคุมเอกสาร</b><small>ISO 9001:2015 · v2</small></div>
    </div>
    <nav>
      {#each nav as g}
        <div class="navgroup-label">{g.group}</div>
        {#each g.items as [k, ic, label]}
          <button class={tab === k ? 'active' : ''} title={label} on:click={() => { focus = { ...FOCUS0 }; formLaunch = null; navOpen = false; goTab(k) }}>
            <span class="ic"><Icon name={ic} size={18} /></span><span class="lb">{label}{#if k === 'forms' && pending} ({pending}){/if}{#if k === 'dcr' && pendingDocs} ({pendingDocs}){/if}{#if k === 'ack' && pendingAcks} ({pendingAcks}){/if}</span>
          </button>
        {/each}
      {/each}
      {#if links.length || me?.role === 'admin'}
        <div class="navgroup-label navlinks-label">ลิงก์ภายนอก{#if me?.role === 'admin'}<button class="navlinks-edit" title="ตั้งค่าลิงก์บนเมนู" on:click={() => { navOpen = false; linksEdit = true }}><Icon name="pencil" size={12} /></button>{/if}</div>
        {#each links as l}
          <a class="navlink" href={l.url} target="_blank" rel="noopener noreferrer" title="{l.title} (เปิดแท็บใหม่)"><span class="ic"><Icon name="file-spreadsheet" size={18} /></span><span class="lb">{l.title}</span></a>
        {:else}
          <button title="เพิ่มลิงก์" on:click={() => { navOpen = false; linksEdit = true }}><span class="ic"><Icon name="plus" size={18} /></span><span class="lb">เพิ่มลิงก์ Google Sheets</span></button>
        {/each}
      {/if}
    </nav>
    <div class="sidebar-foot"><button class="collapse-btn inline-flex items-center justify-center gap-1.5" on:click={toggleSidebar}>{#if slim}<Icon name="chevrons-right" size={16} />{:else}<Icon name="chevrons-left" size={16} /> ย่อเมนู{/if}</button></div>
  </aside>

  <div class="main">
    <header class="topbar">
      <div class="tb-row">
        <h1 class="tb-title" title="บริษัท เค การ์เด้น แอนด์ เฟนซ์ จำกัด">ระบบควบคุมเอกสาร ISO 9001</h1>
        {#if loaded}
          <div class="gsearch">
            <span class="gs-ic"><Icon name="search" size={16} /></span>
            <input
              placeholder="ค้นหาเอกสาร — รหัส หรือชื่อ"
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
                      <div
                        class="gs-item {gsFocus === i ? 'sel' : ''}"
                        role="button" tabindex="-1"
                        on:mousedown|preventDefault={() => gsOpenDoc(d.code)}
                      >
                        <span class="code">{d.code}</span>
                        <span class="nm">{d.name}</span>
                        <span class="dp">{d.deptName}</span>
                      </div>
                    {/each}
                  {/if}
                  {#if gsOv.length}
                    <div class="gs-sec">ภาพรวมองค์กร</div>
                    {#each gsOv as f, i}
                      <div
                        class="gs-item {gsFocus === gsDocs.length + i ? 'sel' : ''}"
                        role="button" tabindex="-1"
                        on:mousedown|preventDefault={() => gsOpenOv(f)}
                      >
                        <span class="ov-ic text-brand"><Icon name="folder" size={14} /></span>
                        <span class="nm">{f.name}</span>
                        <span class="dp">{f.section}</span>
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
        {#if me}
          <div class="tb-user">
            <Inbox refresh={inboxRefresh + bellRefresh} on:go={onInbox} />
            <div class="note m-0 whitespace-nowrap flex items-center gap-1">
              <button class="mbtn gh acct-btn" title="บัญชีของฉัน — ลายเซ็น / เปลี่ยน PIN" on:click={() => (showAccount = true)}><Icon name="pen-line" size={14} /> <span class="acct-name">{me.name}</span></button>
              <button class="mbtn gh" on:click={logout}>ออก</button>
            </div>
          </div>
        {/if}
      </div>
    </header>

    <div class="wrap">
      {#if loadErr}
        <div class="merr"><span>{loadErr}</span><button class="retry" on:click={loadAll}>ลองใหม่</button></div>
      {/if}
      {#if !loaded}
        <div class="loadwrap"><span class="spin"></span><p class="note m-0">กำลังโหลด…</p></div>
      {:else if tab === 'home'}
        <Home {me} {pendingAcks} refresh={inboxRefresh} on:goto={onInbox} on:seen={() => (bellRefresh += 1)} />
      {:else if tab === 'stat'}
        <DeptStatus {docs} on:open={open} />
      {:else if tab === 'dash'}
        <Dashboard {docs} {overview} on:open={open} on:goto={onGoto} />
      {:else if tab === 'ov'}
        <Overview {overview} {jump} {me} refresh={ovRefresh} on:preview={(e) => openOvFile(e.detail)} on:changed={() => api.overview().then((o) => (overview = o))} />
      {:else if tab === 'store'}
        <DocStore {me} />
      {:else if tab === 'proc'}
        <Procedures {docs} {jump} on:open={open} />
      {:else if tab === 'reg'}
        <Register {docs} {jump} {me} on:open={open} on:registered={async (e) => { await loadDocs(); openCode = e.detail.code; openChangeId = null; ovFile = null }} />
      {:else if tab === 'dcr'}
        {#key tabKey}<Changes {me} focus={focus.dcr} refresh={dcrRefresh} on:open={openChange} />{/key}
      {:else if tab === 'rev'}
        {#key tabKey}<RevControl {me} refresh={dcrRefresh} on:open={open} />{/key}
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
        {#key tabKey}<Actions {docs} {me} focus={focus.act} />{/key}
      {:else if tab === 'audit'}
        <AuditHub {docs} {me} on:open={open} on:goto={onGoto} />
      {:else if tab === 'forms'}
        {#key tabKey}<Forms launch={formLaunch} {me} focus={focus.forms} on:changed={refreshPending} on:goto={onGoto} />{/key}
      {/if}
    </div>

    <footer>บริษัท เค การ์เด้น แอนด์ เฟนซ์ จำกัด · ระบบควบคุมเอกสาร ISO 9001:2015</footer>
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
{#if showAccount}<MyAccount {me} on:close={() => (showAccount = false)} on:relogin={() => { localStorage.removeItem('isoToken'); location.reload() }} />{/if}
{/if}
