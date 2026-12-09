<script>
  import { createEventDispatcher, onMount, onDestroy } from 'svelte'
  import { srcLabel, fmtWhen, DCR_STATUS, packChangeNote } from './lib/changeNote.js'
  import { api, fileUrl, pdfUrl } from './lib/api.js'
  import { OFFICE_EXTS, MODULE_FORMS } from './lib/const.js'
  import DocBody from './DocBody.svelte'
  import SignDialog from './SignDialog.svelte'
  import ChangeHistory from './ChangeHistory.svelte'
  import ChangePanel from './ChangePanel.svelte'
  import OfficeEdit from './OfficeEdit.svelte'
  import DocAcks from './DocAcks.svelte'
  import DocCopies from './DocCopies.svelte'
  import IssueCopyDialog from './IssueCopyDialog.svelte'
  import AiPanel from './AiPanel.svelte'
  import FormRecords from './FormRecords.svelte'
  import DecisionDialog from './DecisionDialog.svelte'
  import Icon from './Icon.svelte'

  export let doc // { code, name, deptName, rev, file }
  export let me = null
  /** เปิดมาที่คำขอเปลี่ยนแปลง (DCR) ใบนี้ */
  export let initialChange = null
  const dispatch = createEventDispatcher()

  let changes = [] // DCR ของเอกสารนี้ (ใหม่ → เก่า)
  let selChange = null // id ของ DCR ที่เปิดดู
  let statusAct = null // 'obsolete' | 'reinstate' | 'unregister' | 'delete' | 'vdelete'
  let delVer = null // เวอร์ชันที่จะลบ/แก้ (ผู้ดูแลระบบ)
  let amRev = '', amEff = '', amFile = null, amFileErr = '' // แก้ไขเวอร์ชัน: เลข Rev. · วันที่บังคับใช้ · ไฟล์แทนที่ (ถ้ามี)
  function startAmend(v) { delVer = v; amRev = v.rev || ''; amEff = v.effectiveDate || v.effective_date || ''; amFile = null; amFileErr = ''; statusAct = 'vamend' }
  function pickAmendFile(e) {
    const f = e.target.files?.[0]; amFile = null; amFileErr = ''
    if (!f) return
    if (f.size > 50 * 1024 * 1024) { amFileErr = 'ไฟล์ใหญ่เกิน 50 MB'; return }
    const rd = new FileReader()
    rd.onload = () => { amFile = { name: f.name, ext: (f.name.split('.').pop() || '').toLowerCase(), b64: String(rd.result).split(',')[1] } }
    rd.readAsDataURL(f)
  }
  let ackData = null // การแจกจ่าย/รับทราบ (/api/docs/:code/acks)
  let acking = false
  async function loadAcks() { try { ackData = await api.docAcks(doc.code) } catch (e) { ackData = null } }
  $: myAck = ackData?.mine
  async function onAck(e) {
    const { comment, pin, fail } = e.detail
    const r = await api.ackSign(myAck.id, pin, comment)
    if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); return }
    acking = false
    savedMsg = `รับทราบ ${myAck.rev} แล้ว — บันทึกในประวัติการอบรมของคุณ`
    await loadAcks()
    dispatch('saved')
  }

  let meta = null, ver = null, content = null
  let tab = 'doc'
  let manage = false // false = โหมดอ่าน (ค่าเริ่มต้น) · true = แสดงเครื่องมือขอแก้ไข/แนบไฟล์/ยกเลิกใช้
  let signing = null // 'upload' | 'office' | null
  let gEdit = false // แสดงตัวแก้ไขเอกสารบนเว็บ (ONLYOFFICE) แทนตัวเอกสาร
  // จำนวนบันทึกที่กรอกแล้วของแบบฟอร์มนี้ (แท็บดูเอกสารทั้งหมด)
  let allCount = null
  if (doc.type === 'FM') api.formBrowse(doc.code).then((r) => { if (Array.isArray(r?.records)) allCount = r.records.length }).catch(() => {})
  let gEditId = null // รอบแก้ไขที่กำลังส่งขออนุมัติ
  let pendingUpload = null
  let err = '', loading = true
  let uploadInput
  let savedMsg = ''

  $: latestVer = meta?.versions[0]?.version
  $: isLatest = meta != null && ver === latestVer
  $: isSheetExt = meta?.ext === 'xls' || meta?.ext === 'xlsx'
  $: chronVersions = meta ? [...meta.versions].reverse() : []
  $: openChange = changes.find((c) => ['approve', 'returned'].includes(c.status)) || null
  $: obsolete = meta?.docStatus === 'obsolete'
  // แก้เอกสารควบคุมได้เฉพาะผ่าน DCR: ไม่มีคำขอค้าง, ไม่ถูกยกเลิกใช้, ไม่ใช่บัญชีอ่านอย่างเดียว
  $: canChange = !!meta && isLatest && !openChange && !obsolete && me?.role !== 'viewer'
  // ตัวแก้ไขบนเว็บ (ONLYOFFICE) แก้ได้เฉพาะ Word/Excel
  $: canWebOffice = canChange && OFFICE_EXTS.includes(meta?.ext)
  $: canObsolete = !obsolete && !openChange && (me?.role === 'approver' || me?.role === 'admin')
  $: canReinstate = obsolete && me?.role === 'admin'
  $: canManage = canChange || canObsolete
  // ควบคุมฉบับ (7.5.3.2): ดาวน์โหลดต้นฉบับได้เฉพาะฉบับปัจจุบันที่ยังใช้งาน — ผู้ควบคุมเอกสารดาวน์โหลดฉบับเก่าได้ (ฝั่ง API ตรวจซ้ำ)
  $: isDcc = ['approver', 'admin'].includes(me?.role)
  // ผู้มีสิทธิ์อนุมัติส่งแล้วมีผลทันที ไม่ต้องรอใคร
  $: instant = isDcc
  $: forApproval = instant ? '' : 'เพื่อขออนุมัติ'
  // เอกสารที่ขึ้นทะเบียนจากหน้าเว็บแล้วยังไม่เคยออกฉบับใหม่ ถอนออกได้ (กรณีขึ้นทะเบียนผิด)
  $: canUnregister = doc.added && isDcc && (meta?.versions?.length || 0) <= 1 && !openChange
  $: canDelete = me?.role === 'admin' && !openChange // ผู้ดูแลระบบลบเอกสารออกจากทะเบียนได้ทุกฉบับ (ไฟล์/ประวัติยังเก็บไว้)
  $: canDownload = (v) => isDcc || (v === latestVer && !obsolete)
  $: canIssueCopy = isDcc && isLatest && !obsolete && !!content
  const DL_TITLE = 'ไฟล์ที่ดาวน์โหลดถูกบันทึกเป็นสำเนาของคุณ — เมื่อออกฉบับใหม่ ระบบจะแจ้งให้ลบไฟล์เก่า'
  let issuing = false
  // ผู้ช่วย AI: แท็บแสดงเมื่อเซิร์ฟเวอร์ตั้ง OPENAI_API_KEY แล้ว · ข้อที่ทำตามสร้างเป็นฉบับร่างแล้วส่ง DCR ตามขั้นตอนปกติ
  let aiEnabled = false
  let aiDraft = null // { reason, note } เมื่อฉบับร่างมาจากข้อแนะนำ AI
  $: canAiApply = canChange && ['docx', 'xlsx'].includes(meta?.ext)
  $: aiBlocked = openChange ? `มีคำขอ ${openChange.refNo} ค้างอยู่ — ดำเนินการคำขอนั้นให้เสร็จก่อนจึงสร้างคำขอใหม่จากข้อแนะนำได้`
    : obsolete ? 'เอกสารนี้ยกเลิกใช้แล้ว'
    : me?.role === 'viewer' ? 'บัญชีอ่านอย่างเดียวแก้เอกสารไม่ได้'
    : !['docx', 'xlsx'].includes(meta?.ext) ? 'ไฟล์ชนิดนี้แก้อัตโนมัติไม่ได้ — แก้ตามข้อที่ทำตามผ่านปุ่ม “แก้ไขเอกสาร”' : ''
  function onAiApply(e) {
    const b = e.detail
    pendingUpload = { name: b.filename, ext: b.ext, b64: b.dataBase64, size: 0 }
    const left = (b.results || []).filter((r) => !r.count).map((r) => `• ${r.issue} — ${r.note}`)
    const detail = b.note + (left.length ? `\nยังต้องแก้เองในตัวแก้ไขเอกสาร:\n${left.join('\n')}` : '')
    aiDraft = { reason: b.reason, note: packChangeNote({ topic: 'แก้ตามข้อแนะนำผู้ช่วย AI', detail }) }
    signing = 'upload'
  }
  $: shownChange =changes.find((c) => c.id === selChange) || openChange || changes[0] || null

  function isLatestVer(v) {
    return v.version === latestVer
  }

  onMount(() => {
    load().then(loadAcks).then(resumeWebOffice)
    api.aiStatus().then((s) => (aiEnabled = !!s?.enabled)).catch(() => {})
    loadChanges().then(() => {
      if (initialChange && changes.some((c) => c.id === initialChange)) { selChange = initialChange; tab = 'dcr' }
    })
    window.addEventListener('keydown', onKey)
  })
  onDestroy(() => window.removeEventListener('keydown', onKey))

  function onKey(e) {
    if (e.key === 'Escape' && !signing && !statusAct && !gEdit && !issuing) close()
  }

  /** มีรอบแก้ไขค้างอยู่ (เช่น รีเฟรชหน้าระหว่างแก้) → เปิดตัวแก้ไขต่อให้เลย งานที่บันทึกไว้ไม่หาย */
  async function resumeWebOffice() {
    try {
      const s = await api.editMine(doc.code)
      if (s && !s.changeId) openWebOffice()
    } catch (e) { /* ไม่มีรอบค้าง */ }
  }

  function openWebOffice() {
    tab = 'doc'
    manage = true
    gEdit = true
  }

  async function loadChanges() {
    try { changes = await api.docChanges(doc.code) } catch (e) { changes = [] }
  }

  async function onChangeUpdated(e) {
    const c = e.detail.change
    await loadChanges()
    if (e.detail.effective) {
      savedMsg = `อนุมัติแล้ว — ${c.newRev} มีผลบังคับใช้เป็นเวอร์ชัน ${c.version}`
      await load(c.version)
    } else {
      await load(ver)
    }
    selChange = c.id
    tab = 'dcr'
    dispatch('saved')
  }

  async function onStatusAct(e) {
    const { comment, pin, fail } = e.detail
    if (statusAct === 'vamend') {
      if (!amRev.trim()) { fail('กรุณาระบุเลข Rev.'); return }
      const payload = { rev: amRev.trim(), eff: amEff.trim(), reason: comment, pin }
      if (amFile) Object.assign(payload, { dataBase64: amFile.b64, ext: amFile.ext, filename: amFile.name })
      const r = await api.docVersionAmend(doc.code, delVer.version, payload)
      if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); return }
      savedMsg = `แก้ไข Ver ${delVer.version} แล้ว — ${amRev.trim()}${amFile ? ' · แทนที่ไฟล์แล้ว' : ''}`
      const vv = delVer.version
      statusAct = null; delVer = null
      await load(vv)
      dispatch('saved')
      return
    }
    if (statusAct === 'vdelete') {
      const r = await api.docVersionDelete(doc.code, delVer.version, comment, pin)
      if (!r.ok) { fail(r.body.error || 'ลบเวอร์ชันไม่สำเร็จ'); return }
      savedMsg = `ลบ Ver ${delVer.version}${delVer.rev ? ` (${delVer.rev})` : ''} แล้ว — เวอร์ชันถัดไปเลื่อนเลขลงมาแทน`
      statusAct = null; delVer = null
      await load(undefined)
      dispatch('saved')
      return
    }
    if (statusAct === 'unregister' || statusAct === 'delete') {
      const r = statusAct === 'delete' ? await api.docDelete(doc.code, comment, pin) : await api.docUnregister(doc.code, comment, pin)
      if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); return }
      statusAct = null
      dispatch('saved')
      close()
      return
    }
    const r = statusAct === 'obsolete'
      ? await api.docObsolete(doc.code, comment, pin)
      : await api.docReinstate(doc.code, comment, pin)
    if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); return }
    savedMsg = statusAct === 'obsolete' ? 'ประกาศยกเลิกใช้เอกสารแล้ว' : 'นำเอกสารกลับมาใช้แล้ว'
    statusAct = null
    await load(ver)
    dispatch('saved')
  }

  async function load(v) {
    loading = true
    err = ''
    content = null
    try {
      meta = await api.versions(doc.code)
      ver = v || meta.versions[0]?.version
      try {
        content = await api.content(doc.code, ver)
        if (content?.error) throw new Error(content.error)
      } catch (e) {
        content = null
        err = (meta?.missing || doc.missing)
          ? 'ไฟล์ต้นฉบับหายจากดิสก์ — อัปโหลดเวอร์ชันใหม่เข้าสู่ระบบเพื่อใช้งานต่อ'
          : 'เปิดเอกสารไม่สำเร็จ: ' + e.message
      }
    } catch (e) {
      err = 'เปิดเอกสารไม่สำเร็จ: ' + e.message
    }
    loading = false
  }

  function onPickFile(e) {
    const f = e.target.files?.[0]
    e.target.value = ''
    if (!f) return
    if (f.size > 50 * 1024 * 1024) {
      err = 'ไฟล์ใหญ่เกิน 50 MB'
      return
    }
    const rd = new FileReader()
    rd.onload = () => {
      pendingUpload = {
        name: f.name,
        ext: (f.name.split('.').pop() || '').toLowerCase(),
        b64: String(rd.result).split(',')[1],
        size: f.size,
      }
      signing = 'upload'
    }
    rd.readAsDataURL(f)
  }

  async function doSave(e) {
    const { note, reason, newRev, pin, fail } = e.detail
    try {
      if (signing === 'office') {
        const { ok, body } = await api.changeCreate(doc.code, { editId: gEditId, note, reason, newRev, pin })
        if (!ok) { fail(body.error || 'ส่งคำขอไม่สำเร็จ'); return }
        signing = null
        gEdit = false
        gEditId = null
        await afterSubmit(body)
        return
      }
      const { name: filename, ext, b64: dataBase64 } = pendingUpload
      const { ok, body } = await api.changeCreate(doc.code, { dataBase64, ext, source: 'upload', filename, note, reason, newRev, pin })
      if (!ok) {
        fail(body.error || 'ส่งคำขอไม่สำเร็จ')
        return
      }
      signing = null
      pendingUpload = null
      aiDraft = null
      await afterSubmit(body)
    } catch (ex) {
      fail('ส่งคำขอไม่สำเร็จ: ' + ex.message)
    }
  }

  async function afterSubmit(body) {
    // ส่งคำขอแล้ว (ไม่ว่าจากอัปโหลดหรือแก้บนเว็บ) → ออกจากโหมดแก้ไข ไม่ให้ตัวแก้ไขเปิดซ้ำแล้วขึ้น "มีคำขอที่ยังไม่จบ"
    gEdit = false; gEditId = null; manage = false
    savedMsg = body.status === 'effective'
      ? `${body.newRev} มีผลบังคับใช้แล้ว (${body.refNo})`
      : `ส่งคำขอ ${body.refNo} แล้ว — ${body.newRev} จะมีผลบังคับใช้เมื่อผู้อนุมัติลงนาม`
    await load(body.status === 'effective' ? null : ver)
    await loadChanges()
    selChange = body.id
    tab = 'dcr'
    dispatch('saved')
    setTimeout(() => { if (savedMsg.includes(body.refNo)) savedMsg = '' }, 8000)
  }

  function close() { dispatch('close') }

  function cancelSign() {
    signing = null
    pendingUpload = null
    aiDraft = null
  }

  async function openAndEdit(v) {
    tab = 'doc'
    await load(v)
    if (canWebOffice) openWebOffice()
  }

  function openVersion(v) {
    tab = 'doc'
    load(v)
  }

</script>

<div class="mbg dv-bg" on:mousedown|self={close}>
  <div class="mbox wide dv" role="dialog" aria-label="{doc.code} {doc.name}">
    <header class="mhead dv-h">
      <div class="mt">
        <div class="dv-ref"><span class="dv-code">{doc.code}</span>
          {#if meta && obsolete}<span class="dv-st off">ยกเลิกใช้</span>{:else if meta && isLatest}<span class="dv-st ok">ใช้งาน</span>{/if}
          {#if meta}
            {#if isLatest}<span class="dv-ver">ฉบับล่าสุด #{ver}</span>
            {:else}<span class="dv-ver old"><Icon name="alert-triangle" size={12} /> ฉบับเก่า #{ver} · ล่าสุด #{latestVer}</span>{/if}
          {/if}
        </div>
        <h2 class="dv-title">{doc.name}</h2>
        <div class="msub">{doc.deptName} · {meta?.rev || doc.rev}{#if meta?.eff} · บังคับใช้ {meta.eff}{/if}</div>
      </div>
      {#if !loading && tab === 'doc' && meta}
        <div class="dv-act">
          {#if content && canDownload(ver)}<a class="mbtn gh inline-flex items-center gap-1.5" href={fileUrl(doc.code, ver, true)} download title={DL_TITLE}><Icon name="download" size={15} /> ดาวน์โหลด</a>{/if}
          {#if manage}
            <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => { manage = false; gEdit = false }}><Icon name="eye" size={15} /> กลับโหมดอ่าน</button>
          {:else if canManage}
            {#if canWebOffice}
              <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => (manage = true)}>ตัวเลือกอื่น</button>
              <button class="mbtn accent inline-flex items-center gap-1.5" on:click={openWebOffice}><Icon name="pencil" size={15} /> แก้ไขเอกสาร</button>
            {:else}
              <button class="mbtn accent inline-flex items-center gap-1.5" on:click={() => (manage = true)}><Icon name="pencil" size={15} /> ขอแก้ไขเอกสาร</button>
            {/if}
          {/if}
        </div>
      {/if}
      <button class="mx dv-x inline-flex items-center justify-center" aria-label="ปิด" title="ปิด" on:click={close}><Icon name="x" size={18} /></button>
    </header>

    <nav class="mtabs dv-tabs" aria-label="ส่วนของเอกสาร">
      <button class={tab === 'doc' ? 'active' : ''} on:click={() => (tab = 'doc')}>เอกสาร</button>
      <button class={tab === 'hist' ? 'active' : ''} on:click={() => (tab = 'hist')}>ประวัติเวอร์ชัน ({meta?.versions.length || 0})</button>
      <button class={tab === 'dcr' ? 'active' : ''} on:click={() => (tab = 'dcr')}>คำขอเปลี่ยนแปลง ({changes.length}){#if openChange} •{/if}</button>
      <button class={tab === 'ack' ? 'active' : ''} on:click={() => { tab = 'ack'; loadAcks() }}>การแจกจ่าย/รับทราบ{#if myAck} •{/if}</button>
      <button class={tab === 'copies' ? 'active' : ''} on:click={() => (tab = 'copies')}>สำเนา</button>
      {#if aiEnabled}<button class={tab === 'ai' ? 'active' : ''} on:click={() => (tab = 'ai')}>ผู้ช่วย AI</button>{/if}
      {#if doc.type === 'FM'}<button class={tab === 'all' ? 'active' : ''} on:click={() => (tab = 'all')}>ดูเอกสารทั้งหมด{allCount !== null ? ` (${allCount})` : ''}</button>{/if}
    </nav>
    <input bind:this={uploadInput} type="file" class="hidden" on:change={onPickFile} />

    <div class="mbody">
      {#if savedMsg}<div class="save-ok inline-flex items-center gap-1.5"><Icon name="circle-check" size={16} /> {savedMsg}</div>{/if}
      {#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={() => load(ver)}>ลองใหม่</button></div>{/if}
      {#if myAck && !obsolete}
        <div class="ack-banner">
          <Icon name="clipboard-check" size={16} />
          <span>คุณต้อง<b>รับทราบเอกสารนี้ {myAck.rev}</b>{#if myAck.dueDate} ภายใน {myAck.dueDate}{/if} — อ่านเนื้อหาด้านล่างให้ครบแล้วกด “อ่านและเข้าใจแล้ว”{#if myAck.overdue} <b class="text-danger">(เลยกำหนด)</b>{/if}</span>
          <button class="vw-btn" disabled={myAck.version !== ver} title={myAck.version !== ver ? 'เปิดฉบับที่ต้องรับทราบก่อน' : ''} on:click={() => (acking = true)}>อ่านและเข้าใจแล้ว</button>
        </div>
      {/if}
      {#if meta && obsolete}
        <div class="obs-warn">
          <Icon name="alert-triangle" size={16} />
          <span><b>เอกสารนี้ยกเลิกใช้แล้ว</b> — ห้ามนำไปใช้งาน เก็บไว้เพื่ออ้างอิงเท่านั้น
            {#if meta.obsolete}<br /><span class="mut">โดย {meta.obsolete.by} · {fmtWhen(meta.obsolete.at)} · เหตุผล: {meta.obsolete.reason}</span>{/if}</span>
          {#if canReinstate}<button class="vw-btn" on:click={() => (statusAct = 'reinstate')}>นำกลับมาใช้</button>{/if}
        </div>
      {/if}
      {#if openChange && tab !== 'dcr'}
        <div class="ver-warn">
          <Icon name="clock" size={16} />
          <span>มีคำขอ <b>{openChange.refNo}</b> ({openChange.fromRev || '—'} → {openChange.newRev}) สถานะ <b>{DCR_STATUS[openChange.status]}</b> โดย {openChange.preparedName} — ฉบับที่แสดงอยู่นี้ยังเป็นฉบับใช้งานปัจจุบัน</span>
          <button class="vw-btn" on:click={() => { selChange = openChange.id; tab = 'dcr' }}>เปิดคำขอ</button>
        </div>
      {/if}
      {#if loading}
        <div class="loadwrap"><span class="spin"></span><p class="mnote">กำลังเปิดเอกสาร…</p></div>
      {:else if tab === 'doc' && meta}
        {#if !manage}
          <div class="read-bar">
            <span class="read-mode inline-flex items-center gap-1.5"><Icon name="eye" size={14} /> โหมดอ่าน</span>
            <span class="mut">{canManage ? (instant ? 'แก้ไขแล้วมีผลทันที (คุณมีสิทธิ์อนุมัติ)' : 'แก้ไขผ่านคำขอ DCR และการอนุมัติ') : 'อ่านอย่างเดียว'}</span>
            <span class="grow"></span>
            {#if canIssueCopy}
              <button class="mbtn gh inline-flex items-center gap-1.5" title="พิมพ์ไปใช้หน้างาน — ประทับเลขสำเนา + QR และติดตามเรียกคืนเมื่อออกฉบับใหม่" on:click={() => (issuing = true)}><Icon name="printer" size={14} /> พิมพ์สำเนาควบคุม</button>
            {/if}
            {#if doc.type === 'FM'}
              <button class="mbtn accent inline-flex items-center gap-1.5" on:click={() => dispatch('eform', { code: doc.code, mode: 'new' })}><Icon name="plus" size={14} /> {MODULE_FORMS[doc.code] ? `บันทึกในเมนู ${MODULE_FORMS[doc.code][1]}` : 'กรอกแบบฟอร์มใหม่'}</button>
            {/if}
          </div>
        {:else if !gEdit}
        <div class="file-tools">
          <div class="ft-head">
            <b>การแก้ไขเอกสาร</b>
            <span class="mut">{canWebOffice ? 'แก้ไขเอกสาร' : 'แนบไฟล์'} → {instant ? 'ลงนาม PIN → มีผลบังคับใช้เป็นฉบับใหม่ทันที' : 'ส่งคำขอ (DCR) → อนุมัติ → มีผลบังคับใช้เป็น ฉบับใหม่'}</span>
          </div>
          <div class="ft-actions">
            {#if canWebOffice && !gEdit}
              <button class="mbtn accent inline-flex items-center gap-1.5" on:click={openWebOffice}><Icon name="pencil" size={14} /> แก้ไขเอกสาร</button>
            {/if}
            {#if gEdit}
              <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => (gEdit = false)}><Icon name="eye" size={14} /> ดูฉบับใช้งานปัจจุบัน / ตัวเลือกอื่น</button>
            {:else if canChange}
              <span class="ft-hint">ไฟล์ชนิดนี้แก้บนเว็บไม่ได้ — ใช้แนบไฟล์ใหม่แทน</span>
            {:else if openChange}
              <span class="ft-hint">มีคำขอ {openChange.refNo} ค้างอยู่ — แก้ไขต่อได้ในแท็บ “คำขอเปลี่ยนแปลง”</span>
            {:else if obsolete}
              <span class="ft-hint">เอกสารยกเลิกใช้ — แก้ไขไม่ได้</span>
            {/if}
            {#if !gEdit}
            {#if canChange}
              <button class="mbtn inline-flex items-center gap-1.5" on:click={() => uploadInput.click()}><Icon name="cloud-upload" size={14} /> {instant ? 'อัปโหลดฉบับใหม่' : 'แนบไฟล์ขอแก้ไข'}</button>
            {/if}
            {#if canUnregister}
              <button class="mbtn gh inline-flex items-center gap-1.5" title="ขึ้นทะเบียนผิด (รหัส/ไฟล์ผิด) — ถอนออกแล้วขึ้นทะเบียนใหม่ได้" on:click={() => (statusAct = 'unregister')}><Icon name="x" size={14} /> ถอนจากทะเบียน</button>
            {:else if canObsolete}
              <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => (statusAct = 'obsolete')}><Icon name="x" size={14} /> ยกเลิกใช้เอกสาร</button>
            {/if}
            {#if canDelete}
              <button class="mbtn gh inline-flex items-center gap-1.5" style="color:#B42318" title="ผู้ดูแลระบบ: ลบเอกสารออกจากทะเบียน (ไฟล์และประวัติยังเก็บไว้ กู้คืนได้)" on:click={() => (statusAct = 'delete')}><Icon name="trash-2" size={14} /> ลบเอกสาร</button>
            {/if}
            {#if content && canDownload(ver)}<a class="mbtn gh inline-flex items-center gap-1.5" href={fileUrl(doc.code, ver, true)} download title={DL_TITLE}><Icon name="download" size={14} /> ดาวน์โหลดเอกสาร</a>{/if}
            {#if doc.type === 'FM'}
              <button class="mbtn accent inline-flex items-center gap-1.5" on:click={() => dispatch('eform', { code: doc.code, mode: 'new' })}><Icon name="plus" size={14} /> {MODULE_FORMS[doc.code] ? `บันทึกในเมนู ${MODULE_FORMS[doc.code][1]}` : 'กรอกแบบฟอร์มใหม่'}</button>
              <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => (tab = 'all')}>ดูเอกสารทั้งหมด{allCount !== null ? ` (${allCount})` : ''}</button>
            {/if}
            <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => (tab = 'hist')}><Icon name="clock" size={14} /> ประวัติการแก้ไข ({meta.versions.length})</button>
            {/if}
          </div>
        </div>
        {#if !gEdit}<ChangeHistory versions={meta.versions || []} currentVer={ver} controlled onDoc />{/if}
        {/if}

        {#if gEdit && canWebOffice}
          <OfficeEdit code={doc.code}
            on:submit={(e) => { gEditId = e.detail.editId; signing = 'office' }}
            on:closed={() => (gEdit = false)} />
        {:else if !content}
          <div class="nopreview">
            <div class="big text-faint flex justify-center"><Icon name="alert-triangle" size={44} stroke={1.5} /></div>
            <p>{err || 'ไม่พบไฟล์ในระบบ'}</p>
            {#if canChange}
              <button class="mbtn inline-flex items-center gap-1.5" on:click={() => uploadInput.click()}><Icon name="upload" size={14} /> {instant ? 'อัปโหลดฉบับใหม่' : 'แนบไฟล์ใหม่เพื่อขออนุมัติ'}</button>
            {/if}
          </div>
        {:else}
          {#if !isLatest}
            <div class="ver-warn">
              <Icon name="alert-triangle" size={16} />
              <span>กำลังดูเวอร์ชันเก่า (#{ver}) ซึ่งไม่ควรนำไปใช้งานจริง — เวอร์ชันล่าสุดคือ <b>#{latestVer}</b> · หน้าเอกสารประทับ SUPERSEDED{#if !isDcc} และดาวน์โหลดไฟล์ต้นฉบับไม่ได้{/if}</span>
              <button class="vw-btn" on:click={() => load(latestVer)}>ไปเวอร์ชันล่าสุด</button>
            </div>
          {/if}
          <DocBody
            {content}
            name={doc.name}
            embedUrl={fileUrl(doc.code, ver)}
            downloadUrl={fileUrl(doc.code, ver, true)}
            pdfUrl={pdfUrl(doc.code, ver)}
          />
        {/if}
      {:else if tab === 'hist' && meta}
        <div class="ver-fan">
          <div class="vf-root">
            <span class="vf-code">{doc.code}</span>
            <span class="vf-name">{doc.name}</span>
          </div>
          <div class="vf-trunk" aria-hidden="true"></div>
          <div class="vf-branches">
            {#each chronVersions as v}
              <button
                type="button"
                class="vf-leaf {v.version === ver ? 'cur' : ''} {isLatestVer(v) ? 'latest' : ''}"
                on:click={() => openVersion(v.version)}
              >
                <span class="vf-ver">Ver {v.version}</span>
                {#if isLatestVer(v)}<span class="vf-tag">แก้ล่าสุด</span>{:else}<span class="vf-tag muted">ข้อมูลเก่า</span>{/if}
              </button>
            {/each}
          </div>
        </div>

        <ChangeHistory versions={meta.versions} currentVer={ver} controlled showSigner>
          <svelte:fragment slot="actions" let:v>
            {#if v.version !== ver}
              <button class="mbtn gh" on:click={() => openVersion(v.version)}>เปิดดู</button>
            {/if}
            {#if isLatestVer(v) && canChange}
              {#if canWebOffice}
                <button class="mbtn accent" on:click={() => openAndEdit(v.version)}>แก้ไข{forApproval}</button>
              {/if}
              <button class="mbtn" on:click={() => uploadInput.click()}>แนบไฟล์ขอแก้ไข</button>
            {/if}
            {#if canDownload(v.version)}<a class="mbtn gh" href={fileUrl(doc.code, v.version, true)} download>ดาวน์โหลด</a>{/if}
            {#if me?.role === 'admin'}
              <button class="mbtn gh" title="ผู้ดูแลระบบ: แก้เลข Rev. / วันที่บังคับใช้ หรือแทนที่ไฟล์ของเวอร์ชันนี้" on:click={() => startAmend(v)}>แก้ไขเวอร์ชัน</button>
            {/if}
            {#if me?.role === 'admin' && meta.versions.length > 1}
              <button class="mbtn gh" style="color:#B42318" title="ผู้ดูแลระบบ: ลบเวอร์ชันนี้ — เวอร์ชันถัดไปเลื่อนเลขลงมาแทน (ไฟล์ยังเก็บไว้)" on:click={() => { delVer = v; statusAct = 'vdelete' }}>ลบเวอร์ชัน</button>
            {/if}
          </svelte:fragment>
        </ChangeHistory>

        <div class="vtree">
          {#each meta.versions as v}
            <div class="vrow {v.version === ver ? 'cur' : ''}">
              <div class="vcard">
                <div class="vtop">
                  <span class="vn">Ver {v.version}{#if v.rev} · {v.rev}{/if}</span>
                  <span class="vsrc {v.source}">{srcLabel(v.source)}</span>
                  {#if isLatestVer(v)}<span class="ver-badge latest inline-flex items-center gap-1"><Icon name="circle-check" size={12} /> แก้ล่าสุด</span>{/if}
                  {#if v.version === ver}<span class="mnote">· กำลังดู</span>{/if}
                </div>
                <div class="vwho inline-flex items-center gap-1.5"><Icon name="pen-line" size={14} /> <b>{v.signerName}</b>{#if v.signerRole} · {v.signerRole}{/if}
                  {#if v.approvedBy}<span class="mut">· อนุมัติโดย {v.approvedBy}</span>{/if}</div>
                <div class="vmeta inline-flex items-center gap-1.5"><Icon name="clock" size={12} /> {fmtWhen(v.signedAt)} · {v.filename}</div>
                {#if v.note}<div class="vnote inline-flex items-center gap-1.5"><Icon name="note" size={13} /> {v.note}</div>{/if}
                <div class="vbtns">
                  {#if v.version !== ver}
                    <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => openVersion(v.version)}><Icon name="eye" size={14} /> เปิดดู</button>
                  {/if}
                  {#if isLatestVer(v)}
                    {#if canChange}
                      {#if canWebOffice}
                        <button class="mbtn accent inline-flex items-center gap-1.5" on:click={() => openAndEdit(v.version)}>
                          <Icon name="pencil" size={14} /> {isSheetExt ? 'แก้ตาราง' : 'แก้ไข'}{forApproval}
                        </button>
                      {/if}
                      <button class="mbtn inline-flex items-center gap-1.5" on:click={() => uploadInput.click()}><Icon name="cloud-upload" size={14} /> {instant ? 'อัปโหลดฉบับใหม่' : 'แนบไฟล์ขอแก้ไข'}</button>
                    {/if}
                  {:else}
                    <span class="mnote">ข้อมูลเก่า — ใช้เพื่ออ้างอิงเท่านั้น</span>
                  {/if}
                  {#if canDownload(v.version)}<a class="mbtn gh inline-flex items-center gap-1.5" href={fileUrl(doc.code, v.version, true)} download><Icon name="download" size={14} /> ดาวน์โหลด</a>{/if}
                </div>
              </div>
            </div>
          {/each}
        </div>
      {:else if tab === 'all'}
        <FormRecords formCode={doc.code} {me} canNew={me && me.role !== 'viewer'}
          on:count={(e) => { if (e.detail !== null) allCount = e.detail }}
          on:new={() => dispatch('eform', { code: doc.code, mode: 'new' })}
          on:full={(e) => dispatch('goto', { tab: 'forms', ref: e.detail })} />
      {:else if tab === 'ai' && meta}
        <AiPanel kind="doc" subject={doc.code} {me} canApply={canAiApply} blockedReason={aiBlocked} on:apply={onAiApply} />
      {:else if tab === 'copies' && meta}
        {#key issuing}<DocCopies {doc} {me} rev={meta.rev || doc.rev} canIssue={canIssueCopy} />{/key}
      {:else if tab === 'ack' && meta}
        {#if ackData}<DocAcks data={ackData} code={doc.code} on:changed={(e) => (ackData = e.detail)} />{:else}<div class="loadwrap"><span class="spin"></span></div>{/if}
      {:else if tab === 'dcr' && meta}
        {#if !changes.length}
          <div class="empty-state"><Icon name="clipboard-list" size={34} stroke={1.5} /><p>ยังไม่มีคำขอเปลี่ยนแปลงเอกสารนี้</p></div>
        {:else}
          {#if changes.length > 1}
            <div class="dcr-pick">
              {#each changes as c (c.id)}
                <button class="st-btn {shownChange?.id === c.id ? 'active' : ''}" on:click={() => (selChange = c.id)}>
                  {c.refNo} <span class="st-n">{DCR_STATUS[c.status]}</span>
                </button>
              {/each}
            </div>
          {/if}
          {#if shownChange}
            {#key shownChange.id}
              <ChangePanel change={shownChange} {doc} {me} on:changed={onChangeUpdated} />
            {/key}
          {/if}
        {/if}
      {/if}
    </div>

    {#if signing}
      <SignDialog
        title="{doc.code} · {doc.name}"
        summary={(signing === 'office'
          ? 'ฉบับที่แก้ในตัวแก้ไขเอกสาร'
          : aiDraft
          ? 'ฉบับร่างที่ระบบแก้ตามข้อแนะนำ AI ที่คุณเลือกทำตาม'
          : `แนบไฟล์ “${pendingUpload?.name}”`) + (instant
          ? ' → มีผลบังคับใช้ทันทีเมื่อกดบันทึก (คุณมีสิทธิ์อนุมัติ)'
          : ' → ส่งเป็นฉบับร่างให้ผู้อนุมัติ (ฉบับปัจจุบันยังใช้งานจนกว่าจะอนุมัติ)')}
        initialReason={aiDraft?.reason || ''}
        initialNote={aiDraft?.note || ''}
        confirmLabel={instant ? 'บันทึกและมีผลทันที' : 'ส่งขออนุมัติ'}
        {instant}
        {me}
        withPin
        change={{ fromRev: meta?.rev || doc.rev, newRev: meta?.nextRev || '' }}
        on:confirm={doSave}
        on:cancel={cancelSign}
      />
    {/if}

    {#if issuing}
      <IssueCopyDialog {doc} rev={meta?.rev || doc.rev} on:close={() => (issuing = false)} />
    {/if}

    {#if acking && myAck}
      <DecisionDialog
        title="รับทราบเอกสาร — อ่านและเข้าใจแล้ว"
        message="{doc.code} · {doc.name} · {myAck.rev}"
        {me}
        commentLabel="ความเห็น/ข้อสงสัย (ถ้ามี)"
        confirmLabel="ยืนยันรับทราบ"
        on:confirm={onAck}
        on:cancel={() => (acking = false)}
      />
    {/if}

    {#if statusAct}
      <DecisionDialog
        title={statusAct === 'vamend' ? `แก้ไขเวอร์ชัน Ver ${delVer?.version}` : statusAct === 'vdelete' ? `ลบเวอร์ชัน Ver ${delVer?.version}${delVer?.rev ? ` · ${delVer.rev}` : ''}` : statusAct === 'delete' ? 'ลบเอกสารออกจากทะเบียน' : statusAct === 'unregister' ? 'ถอนเอกสารจากทะเบียน (ขึ้นทะเบียนผิด)' : statusAct === 'obsolete' ? 'ประกาศยกเลิกใช้เอกสาร' : 'นำเอกสารกลับมาใช้'}
        message="{doc.code} · {doc.name} · {meta?.rev || doc.rev}"
        {me}
        commentLabel={statusAct === 'vamend' ? 'เหตุผลที่แก้' : statusAct === 'vdelete' ? 'เหตุผลที่ลบ (เวอร์ชันถัดไปจะเลื่อนเลขลงมาแทน — ไฟล์ยังเก็บไว้ กู้คืนได้)' : statusAct === 'delete' ? 'เหตุผลที่ลบ (เอกสารจะหายจากทะเบียนและทุกหน้า — ไฟล์และประวัติยังเก็บไว้)' : statusAct === 'unregister' ? 'เหตุผล เช่น ใส่รหัสผิด / แนบไฟล์ผิด' : statusAct === 'obsolete' ? 'เหตุผลการยกเลิกใช้' : 'เหตุผลการนำกลับมาใช้'}
        commentRequired
        confirmLabel={statusAct === 'vamend' ? 'บันทึก' : statusAct === 'vdelete' ? 'ลบเวอร์ชัน' : statusAct === 'delete' ? 'ลบเอกสาร' : statusAct === 'unregister' ? 'ถอนจากทะเบียน' : statusAct === 'obsolete' ? 'ยกเลิกใช้' : 'นำกลับมาใช้'}
        danger={statusAct !== 'reinstate' && statusAct !== 'vamend'}
        on:confirm={onStatusAct}
        on:cancel={() => { statusAct = null; delVer = null }}
      >
        {#if statusAct === 'vamend'}
          <div class="sgf"><label for="am-rev">เลข Rev. <em>*</em></label><input id="am-rev" bind:value={amRev} placeholder="เช่น Rev.0" /></div>
          <div class="sgf"><label for="am-eff">วันที่บังคับใช้ (วว/ดด/ปปปป พ.ศ.)</label><input id="am-eff" bind:value={amEff} placeholder="เช่น 20/05/2565" /></div>
          <div class="sgf"><label for="am-file">แทนที่ไฟล์ (ไม่บังคับ — PDF/Word/Excel)</label><input id="am-file" type="file" accept=".pdf,.doc,.docx,.xls,.xlsx,.ppt,.pptx" on:change={pickAmendFile} />
            {#if amFileErr}<div class="merr">{amFileErr}</div>{:else if amFile}<div class="sgs">จะแทนที่ด้วย {amFile.name} (ไฟล์เดิมยังเก็บไว้)</div>{/if}</div>
        {/if}
      </DecisionDialog>
    {/if}

  </div>
</div>
