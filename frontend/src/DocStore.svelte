<script>
  import { toViewable } from './lib/heic.js'
  // ไฟล์ของแผนก (เดิม "คลังไฟล์") — แต่ละแผนกเก็บไฟล์ของตัวเอง อัปโหลดแล้วเก็บทันที
  //   ส่วนกลาง = ทุกคนเห็น · ไฟล์ของแผนกเห็นเฉพาะคนในแผนก + DCC + ผู้ดูแล · อัปได้เฉพาะแผนกตนเอง (DCC/ผู้ดูแลอัปให้ทุกแผนกได้)
  //   2 แบบ: ไฟล์ทั่วไป (ไม่ควบคุมฉบับ) · เอกสารควบคุมที่เสนอขึ้นทะเบียน → "รอขึ้นทะเบียน" จนผู้อนุมัติของแผนก/DCC กดขึ้นทะเบียน (PIN) หรือตีกลับ
  //   รายการเดียว + แท็บตามสถานะ + แผงขวา (ดูตัวอย่าง · ขึ้นทะเบียน · เปลี่ยนชื่อ · นำออก) — แผนกเลือกจากเมนูซ้ายหรือช่องเลือกแผนกในหน้า
  import { createEventDispatcher, onMount } from 'svelte'
  import { api, storeFileUrl, storePdfUrl } from './lib/api.js'
  import { deptFiles, visibleDepts } from './lib/deptFiles.js'
  import { fmtKB, fileKind, DEPTS, DEPTNAME } from './lib/const.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DocBody from './DocBody.svelte'
  import Icon from './Icon.svelte'

  export let me = null
  export let dept = null // '*' = ทุกแผนก (DCC/ผู้ดูแล) · '' = ส่วนกลาง · 'HR' … · null = แผนกของฉัน
  const dispatch = createEventDispatcher()

  const MAX = 40 * 1024 * 1024
  let items = [], loading = true, err = '', all = false
  let tab = 'all', q = '', sortBy = 'name'
  let selId = null, adding = false

  $: canAdd = !!me && me.role !== 'viewer'
  $: isMgr = ['approver', 'admin'].includes(me?.role)
  $: depts = visibleDepts(me, all, [...DEPTS, ...new Set(items.map((f) => f.dept).filter((d) => d && !DEPTS.includes(d)))])
  $: cur = dept === null || dept === undefined ? (me?.dept && depts.includes(me.dept) ? me.dept : '') : dept
  const dname = (d) => (d === '*' ? 'ทุกแผนก' : d ? DEPTNAME[d] || d : 'ส่วนกลาง (ทุกคนเห็น)')
  $: canUploadTo = (d) => canAdd && (all || d === '' || d === me?.dept)
  $: uploadDepts = depts.filter(canUploadTo)
  $: canEdit = (f) => canAdd && (f.addedCode === me?.empCode || (isMgr && (all || !f.dept || f.dept === me?.dept)))
  $: canReg = (f) => isMgr && f.kind === 'controlled' && (all || f.dept === me?.dept)

  onMount(load)
  async function load() {
    loading = true; err = ''
    try {
      const r = await api.store()
      items = r.items || []; all = !!r.all
      dispatch('loaded', { items, all })
    } catch (x) { err = 'โหลดรายการไม่สำเร็จ: ' + x.message }
    loading = false
  }
  function pickDept(d) { dispatch('dept', d); tab = 'all'; closePanel() }

  // ---- แท็บตามสถานะ ----
  const ST = { file: ['ไฟล์ทั่วไป', ''], pending: ['รอขึ้นทะเบียน', 's-in_progress'], returned: ['ตีกลับ', 's-overdue'], registered: ['ขึ้นทะเบียนแล้ว', 's-closed'] }
  const groupOf = (f) => {
    const e = (f.ext || '').toLowerCase()
    if (e === 'pdf') return 'pdf'
    if (['doc', 'docx'].includes(e)) return 'word'
    if (['xls', 'xlsx'].includes(e)) return 'excel'
    if (['ppt', 'pptx'].includes(e)) return 'ppt'
    if (['jpg', 'jpeg', 'png'].includes(e)) return 'img'
    return 'other'
  }
  $: needle = q.trim().toLowerCase()
  $: inDept = items.filter((f) => cur === '*' || (f.dept || '') === cur)
  $: base = inDept.filter((f) => !needle || `${f.name} ${f.filename} ${f.addedBy} ${f.propCode}`.toLowerCase().includes(needle))
  $: TABS = [
    ['all', 'ทั้งหมด', () => true],
    ['file', 'ไฟล์ทั่วไป', (f) => f.kind !== 'controlled'],
    ...(cur !== '' ? [
      ['pending', 'รอขึ้นทะเบียน', (f) => f.status === 'pending' || f.status === 'returned'],
      ['registered', 'ขึ้นทะเบียนแล้ว', (f) => f.status === 'registered'],
    ] : []),
    ...(canAdd ? [['mine', 'ที่ฉันเพิ่ม', (f) => f.addedCode === me?.empCode]] : []),
  ]
  $: tabFn = (TABS.find(([k]) => k === tab) || TABS[0])[2]
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = sortBy === 'new' ? base.filter(tabFn).slice().sort((a, b) => (b.addedAt || '').localeCompare(a.addedAt || '')) : base.filter(tabFn)
  $: waiting = inDept.filter((f) => f.status === 'pending' && canReg(f)).length

  // ---- แผงรายละเอียด ----
  $: sel = selId != null ? items.find((f) => f.id === selId) || null : null
  let newName = '', newCode = '', nameErr = '', saving = false, msg = '', pErr = '', confirmDel = false
  let rCode = '', rName = '', rRev = '', rEff = '', rPin = '', rChk = false, backNote = '', backOpen = false, fe = {}
  const now = new Date()
  const today = `${String(now.getDate()).padStart(2, '0')}/${String(now.getMonth() + 1).padStart(2, '0')}/${now.getFullYear() + 543}`
  function openRow(f) {
    adding = false; selId = f.id; newName = f.name; newCode = f.propCode || ''; nameErr = ''; msg = ''; pErr = ''; confirmDel = false
    rCode = f.propCode || ''; rName = f.name; rRev = ''; rEff = today; rPin = ''; rChk = false; backNote = ''; backOpen = false; fe = {}
  }
  function closePanel() { selId = null; adding = false }
  const content = (f) => (f.view === 'download'
    ? { kind: 'download', ext: f.ext, reason: 'ไฟล์ชนิดนี้เปิดดูบนหน้าเว็บไม่ได้ — กดดาวน์โหลดเพื่อเปิดด้วยโปรแกรมในเครื่อง' }
    : { kind: f.view, ext: f.ext })
  const revHint = (code) => ((code || '').toUpperCase().startsWith('FM-') ? 'Rev.00' : 'v1.0')

  let nameEl
  $: editable = sel && sel.kind === 'controlled' && sel.status !== 'registered'
  async function rename() {
    const name = newName.trim()
    if (!name) { nameErr = 'กรุณาใส่ชื่อ'; nameEl?.focus(); return }
    saving = true; pErr = ''; msg = ''
    const { ok, body } = await deptFiles.update(sel.id, name, editable ? newCode.trim() : undefined)
    saving = false
    if (!ok) { pErr = body.error || 'บันทึกไม่สำเร็จ'; return }
    msg = 'บันทึกแล้ว'
    await load(); openRow(sel); msg = 'บันทึกแล้ว'
  }
  async function remove() {
    saving = true; pErr = ''
    const f = sel
    const { ok, body } = await api.storeRemove(f.id)
    saving = false
    if (!ok) { pErr = body.error || 'นำออกไม่สำเร็จ'; confirmDel = false; return }
    selId = null
    note = `นำ “${f.name}” ออกแล้ว`
    load()
  }
  async function register() {
    fe = {}
    if (!/^[A-Za-z]+(-[A-Za-z0-9]+){2,}$/.test(rCode.trim())) fe.code = 'รหัสเอกสารไม่ถูกต้อง เช่น SD-HR-002'
    if (!rName.trim()) fe.name = 'กรุณาระบุชื่อเอกสาร'
    if (!/^\d{6}$/.test(rPin.trim())) fe.pin = 'กรุณากรอก PIN 6 หลัก'
    if (!rChk) fe.chk = 'กรุณายืนยันว่าตรวจเอกสารแล้ว'
    if (Object.keys(fe).length) return
    saving = true; pErr = ''; msg = ''
    const { ok, body } = await deptFiles.register(sel.id, { code: rCode.trim().toUpperCase(), name: rName.trim(), rev: rRev.trim(), eff: rEff.trim(), pin: rPin.trim() })
    saving = false; rPin = ''
    if (!ok) { pErr = body.error || 'ขึ้นทะเบียนไม่สำเร็จ'; return }
    await load()
    msg = `ขึ้นทะเบียน ${body.code} แล้ว — มีผลบังคับใช้ทันที`
    dispatch('registered', body.code)
  }
  async function sendBack() {
    if (!backNote.trim()) { fe = { back: 'กรุณาระบุเหตุผล' }; return }
    saving = true; pErr = ''
    const { ok, body } = await deptFiles.sendBack(sel.id, backNote.trim())
    saving = false
    if (!ok) { pErr = body.error || 'ตีกลับไม่สำเร็จ'; return }
    await load(); openRow(sel); msg = 'ตีกลับให้ผู้เสนอแก้ไขแล้ว'
  }
  async function resubmit() {
    saving = true; pErr = ''
    if (newCode.trim() !== sel.propCode || newName.trim() !== sel.name) {
      const r = await deptFiles.update(sel.id, newName.trim(), newCode.trim())
      if (!r.ok) { saving = false; pErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    }
    const { ok, body } = await deptFiles.resubmit(sel.id)
    saving = false
    if (!ok) { pErr = body.error || 'ส่งใหม่ไม่สำเร็จ'; return }
    await load(); openRow(sel); msg = 'ส่งรอขึ้นทะเบียนอีกครั้งแล้ว'
  }
  let note = ''

  // ---- เพิ่มไฟล์ ----
  let picker, drag = false, queue = [], uploading = false
  let addKind = 'file', addDept = '', cCode = '', cName = '', cFile = null, cErr = {}, cBusy = false, cPicker
  function openAdd() {
    selId = null; adding = true; note = ''
    if (!uploading) queue = []
    addDept = canUploadTo(cur) && cur !== '*' ? cur : uploadDepts.find((d) => d) || ''
    addKind = 'file'; cFile = null; cErr = {}; cName = ''; cCode = addDept ? `SD-${addDept}-` : ''
  }
  $: if (addKind === 'controlled' && !addDept) addDept = uploadDepts.find((d) => d) || ''
  function setAddDept(d) { const pre = addDept ? `SD-${addDept}-` : ''; addDept = d; if (!cCode || cCode === pre) cCode = d ? `SD-${d}-` : '' }
  function readB64(f) {
    return new Promise((ok, no) => { const rd = new FileReader(); rd.onload = () => ok(String(rd.result).split(',')[1]); rd.onerror = () => no(rd.error); rd.readAsDataURL(f) })
  }
  async function upload(files) {
    files = [...(files || [])]
    if (!files.length || !canAdd) return
    if (addKind === 'controlled' && adding) { cFile = files[0]; if (!cName) cName = cFile.name.replace(/\.[^.]+$/, ''); cErr = { ...cErr, file: '' }; return }
    if (!adding) openAdd()
    const target = addDept
    const start = queue.length
    queue = [...queue, ...files.map((f) => ({ name: f.name, size: f.size, st: 'wait', text: 'รอคิว' }))]
    if (uploading) { pending.push(...files.map((f, i) => [start + i, f, target])); return }
    uploading = true
    pending = files.map((f, i) => [start + i, f, target])
    while (pending.length) {
      let [i, f, d] = pending.shift()
      f = await toViewable(f)
      const set = (st, text, id) => { queue[i] = { ...queue[i], st, text, id }; queue = queue }
      if (f.size > MAX) { set('fail', 'ใหญ่เกิน 40 MB'); continue }
      set('busy', 'กำลังเก็บ…')
      try {
        const { ok, body } = await api.storeAdd({ filename: f.name, dataBase64: await readB64(f), dept: d })
        if (!ok) set('fail', body.error || 'ไม่สำเร็จ')
        else if (body.duplicate) set('dup', `มีอยู่แล้วชื่อ “${body.item?.name}” — ไม่เก็บซ้ำ`, body.item?.id)
        else set('ok', 'เก็บแล้ว', body.item?.id)
      } catch (x) { set('fail', x.message) }
    }
    uploading = false
    if (target !== cur) pickDept(target), (adding = true)
    load()
  }
  async function propose() {
    cErr = {}
    const code = cCode.trim().toUpperCase()
    if (!cFile) cErr.file = 'กรุณาเลือกไฟล์เอกสาร'
    else if (cFile.size > MAX) cErr.file = 'ไฟล์ใหญ่เกิน 40 MB'
    if (!/^[A-Z]+(-[A-Z0-9]+){2,}$/.test(code)) cErr.code = `รหัสไม่ถูกต้อง เช่น SD-${addDept || 'HR'}-001`
    else if (code.split('-')[1] !== addDept) cErr.code = `ส่วนที่ 2 ของรหัสต้องเป็นแผนก ${addDept}`
    if (!cName.trim()) cErr.name = 'กรุณาระบุชื่อเอกสาร'
    if (Object.values(cErr).some(Boolean)) return
    cBusy = true
    try {
      const { ok, body } = await api.storeAdd({ filename: cFile.name, dataBase64: await readB64(cFile), dept: addDept, kind: 'controlled', code, name: cName.trim() })
      cBusy = false
      if (!ok) { cErr = { form: body.error || 'ส่งไม่สำเร็จ' }; return }
      if (body.duplicate) { cErr = { form: `ไฟล์นี้มีอยู่แล้วในแผนกชื่อ “${body.item?.name}”` }; return }
      if (addDept !== cur) dispatch('dept', addDept)
      await load()
      tab = 'pending'
      openRow(items.find((f) => f.id === body.item?.id) || body.item)
      msg = 'ส่งรอขึ้นทะเบียนแล้ว — ผู้อนุมัติของแผนก/DCC จะตรวจและขึ้นทะเบียน'
    } catch (x) { cBusy = false; cErr = { form: x.message } }
  }
  let pending = []
  function onPick(e) { const fs = e.target.files; upload(fs); e.target.value = '' }
  function onDrop(e) { drag = false; upload(e.dataTransfer?.files) }
  function dragOver(e) { if (canAdd && canUploadTo(cur === '*' ? me?.dept || '' : cur) && [...(e.dataTransfer?.types || [])].includes('Files')) { e.preventDefault(); drag = true } }
  $: done = queue.filter((x) => x.st === 'ok').length
  $: QST = { wait: '', busy: 's-in_progress', ok: 's-closed', dup: 's-open', fail: 's-overdue' }

  function onKey(k) { if (k.key === 'Escape' && (sel || adding)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />
<input type="file" multiple class="hidden" bind:this={picker} on:change={onPick} />
<input type="file" class="hidden" bind:this={cPicker} on:change={(e) => { upload(e.target.files); e.target.value = '' }} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ไฟล์ของแผนก · {dname(cur)}</h1>
      <p class="pg-sub">{cur === '' ? 'ไฟล์ที่ทุกแผนกใช้ร่วมกัน' : cur === '*' ? 'ไฟล์ของทุกแผนก (DCC/ผู้ดูแลเห็นทั้งหมด)' : 'เห็นเฉพาะคนในแผนก + DCC'} — อัปโหลดแล้วเก็บทันที · เอกสารควบคุมรอผู้อนุมัติขึ้นทะเบียน</p>
    </div>
    {#if canAdd && uploadDepts.length}<div class="pg-act"><button class="btn-pri" on:click={openAdd}><Icon name="upload" size={16} /> เพิ่มไฟล์</button></div>{/if}
  </div>

  {#if waiting}
    <button class="nextbox t-act df-wait" on:click={() => (tab = 'pending')}>
      <div class="nb-l">รอคุณขึ้นทะเบียน</div>
      <div class="nb-t">เอกสารควบคุม {waiting} ฉบับรอผู้อนุมัติตรวจและขึ้นทะเบียน — กดเพื่อดู</div>
    </button>
  {/if}

  <div class="split {sel || adding ? 'has-panel' : ''}">
    <section class="bx list-bx ds-list" class:ds-drag={drag} on:dragover={dragOver} on:dragleave|self={() => (drag = false)} on:drop|preventDefault={onDrop} aria-label="รายการไฟล์">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k] ?? 0}</span></button>
        {/each}
      </div>
      <div class="ltools">
        {#if depts.length > 1}
          <select class="lsel" value={cur} on:change={(e) => pickDept(e.target.value)} aria-label="เลือกแผนก">
            {#if all}<option value="*">ทุกแผนก</option>{/if}
            {#each depts as d}<option value={d}>{dname(d)}</option>{/each}
          </select>
        {/if}
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาชื่อไฟล์ รหัส หรือผู้เพิ่ม" aria-label="ค้นหาไฟล์ของแผนก" /></label>
        <select class="lsel" bind:value={sortBy} aria-label="เรียงลำดับ">
          <option value="name">เรียงตามชื่อ</option>
          <option value="new">เพิ่มล่าสุดก่อน</option>
        </select>
      </div>
      {#if note}<div class="save-ok ds-note">{note}</div>{/if}

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !inDept.length}
        <div class="empty-state !py-12"><Icon name="files" size={38} stroke={1.5} />
          <p>ยังไม่มีไฟล์ของ{dname(cur)}{#if canUploadTo(cur)} — กด “เพิ่มไฟล์” หรือลากไฟล์มาวางที่นี่{/if}</p>
        </div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="search" size={38} stroke={1.5} /><p>{needle ? `ไม่พบไฟล์ที่ตรงกับ “${q.trim()}”` : 'ไม่มีไฟล์ในแท็บนี้'}</p>
          {#if needle || tab !== 'all'}<button class="btn-sec" on:click={() => { q = ''; tab = 'all' }}>ล้างตัวกรอง</button>{/if}
        </div>
      {:else}
        <table class="dtable">
          <thead><tr><th>ชนิด</th><th>ชื่อไฟล์</th><th class="c-st">สถานะ</th><th class="c-who">เพิ่มโดย</th><th class="c-due">ขนาด</th></tr></thead>
          <tbody>
            {#each rows as f (f.id)}
              {@const k = fileKind(f.ext)}
              <tr class:sel={selId === f.id} tabindex="0" aria-label={f.name} on:click={() => openRow(f)} on:keydown={(e) => e.key === 'Enter' && openRow(f)}>
                <td class="c-ref"><span class="ds-kind g-{groupOf(f)}"><Icon name={k.icon} size={15} /> {k.t}</span></td>
                <td class="c-title"><span class="t">{#if f.propCode}<b class="df-code">{f.regCode || f.propCode}</b> {/if}{f.name}</span><span class="s">{#if cur === '*'}{f.dept || 'ส่วนกลาง'} · {/if}{f.filename}</span></td>
                <td class="c-st"><span class="stp {ST[f.status]?.[1] || ''}">{ST[f.status]?.[0] || ''}</span></td>
                <td class="c-who">{f.addedBy || 'ระบบ'}<span class="ds-when">{fmtWhen(f.addedAt)}</span></td>
                <td class="c-due">{fmtKB(f.size)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if inDept.length}<div class="ds-foot">แสดง {rows.length} จาก {inDept.length} ไฟล์{#if canUploadTo(cur)} · ลากไฟล์มาวางในรายการนี้เพื่อเพิ่มเป็นไฟล์ทั่วไปได้{/if}</div>{/if}
      {#if drag}<div class="ds-dropmask"><Icon name="cloud-upload" size={40} stroke={1.5} /><span>ปล่อยเพื่อเก็บไฟล์เข้า{dname(cur)}</span></div>{/if}
    </section>

    {#if adding}
      <aside class="dpanel" aria-label="เพิ่มไฟล์">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>เพิ่มไฟล์ของแผนก</h2><p>ไม่เกิน 40 MB ต่อไฟล์ · เก็บทันที</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="fld"><span class="fl">ชนิดไฟล์</span>
            <div class="seg w-full df-seg">
              <button class:on={addKind === 'file'} on:click={() => (addKind = 'file')}>ไฟล์ทั่วไป</button>
              <button class:on={addKind === 'controlled'} disabled={!uploadDepts.some((d) => d)} on:click={() => (addKind = 'controlled')}>เอกสารควบคุม (ขึ้นทะเบียน)</button>
            </div>
            <span class="fh">{addKind === 'file' ? 'ไฟล์อ้างอิง รายงาน รูปภาพ ฯลฯ ไม่ควบคุมฉบับ — เลือกได้หลายไฟล์ ชื่อไฟล์ใช้เป็นชื่อที่แสดง' : 'QP/WI/FM/SD ฉบับใหม่ — เก็บไว้ “รอขึ้นทะเบียน” จนผู้อนุมัติของแผนกหรือ DCC ตรวจและขึ้นทะเบียน'}</span>
          </div>
          {#if uploadDepts.length > 1}
            <label class="fld"><span class="fl">เก็บในแผนก</span>
              <select value={addDept} on:change={(e) => setAddDept(e.target.value)}>
                {#each uploadDepts.filter((d) => addKind === 'file' || d) as d}<option value={d}>{dname(d)}</option>{/each}
              </select>
            </label>
          {:else}
            <div class="fld"><span class="fl">เก็บในแผนก</span><span class="ds-v">{dname(addDept)}</span></div>
          {/if}

          {#if addKind === 'file'}
            <button class="ds-drop" class:on={drag} on:click={() => picker.click()}
              on:dragover={dragOver} on:dragleave={() => (drag = false)} on:drop|preventDefault|stopPropagation={onDrop}>
              <Icon name="cloud-upload" size={34} stroke={1.5} />
              <b>ลากไฟล์มาวางที่นี่</b>
              <span>หรือคลิกเพื่อเลือกไฟล์จากเครื่อง</span>
            </button>
            {#if queue.length}
              <div class="nextbox {uploading ? 't-act' : 't-ok'}">
                <div class="nb-l">{uploading ? 'กำลังเก็บไฟล์' : 'เสร็จแล้ว'}</div>
                <div class="nb-t">เก็บเพิ่ม {done} จาก {queue.length} ไฟล์{#if queue.some((x) => x.st === 'dup')} · ไฟล์ที่มีอยู่แล้วระบบไม่เก็บซ้ำ{/if}</div>
              </div>
              <ul class="ds-q">
                {#each queue as x}
                  <li>
                    <div class="min-w-0 flex-1"><div class="ds-qn">{x.name}</div><div class="ds-qt">{fmtKB(x.size)}{#if x.text} · {x.text}{/if}</div></div>
                    {#if x.id && x.st !== 'fail'}<button class="btn-sec ds-sm" on:click={() => openRow({ ...(items.find((f) => f.id === x.id) || { id: x.id, name: '' }) })}>ดู</button>{/if}
                    <span class="stp {QST[x.st]}">{({ wait: 'รอ', busy: 'กำลังเก็บ', ok: 'เก็บแล้ว', dup: 'มีแล้ว', fail: 'ไม่สำเร็จ' })[x.st]}</span>
                  </li>
                {/each}
              </ul>
            {/if}
          {:else}
            <div class="fld"><span class="fl">ไฟล์เอกสาร <em>*</em></span>
              <button class="ds-drop df-one" class:on={drag} on:click={() => cPicker.click()}
                on:dragover={dragOver} on:dragleave={() => (drag = false)} on:drop|preventDefault|stopPropagation={onDrop}>
                {#if cFile}<Icon name="file-text" size={26} stroke={1.5} /><b>{cFile.name}</b><span>{fmtKB(cFile.size)} · คลิกเพื่อเปลี่ยนไฟล์</span>
                {:else}<Icon name="cloud-upload" size={30} stroke={1.5} /><b>เลือกไฟล์ 1 ไฟล์</b><span>หรือลากไฟล์มาวางที่นี่</span>{/if}
              </button>
              {#if cErr.file}<span class="ferr">{cErr.file}</span>{/if}
            </div>
            <label class="fld"><span class="fl">รหัสเอกสารที่เสนอ <em>*</em></span>
              <input bind:value={cCode} on:input={() => (cErr = { ...cErr, code: '' })} aria-invalid={!!cErr.code} placeholder="เช่น SD-{addDept || 'HR'}-001" />
              {#if cErr.code}<span class="ferr">{cErr.code}</span>{:else}<span class="fh">ประเภท-แผนก-เลขที่ เช่น QP-{addDept}-001 · WI-{addDept}-001 · FM-{addDept}-001 · SD-{addDept}-001</span>{/if}
            </label>
            <label class="fld"><span class="fl">ชื่อเอกสาร <em>*</em></span>
              <input bind:value={cName} on:input={() => (cErr = { ...cErr, name: '' })} aria-invalid={!!cErr.name} placeholder="เช่น ขั้นตอนการสรรหาพนักงาน" />
              {#if cErr.name}<span class="ferr">{cErr.name}</span>{/if}
            </label>
            {#if cErr.form}<div class="merr">{cErr.form}</div>{/if}
          {/if}
        </div>
        <footer class="dp-f">
          {#if addKind === 'file'}
            <button class="btn-sec" on:click={closePanel}>{uploading ? 'ซ่อน (เก็บต่อเบื้องหลัง)' : 'ปิด'}</button>
            <button class="btn-pri" disabled={uploading} on:click={() => picker.click()}><Icon name="upload" size={16} /> เลือกไฟล์</button>
          {:else}
            <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
            <button class="btn-pri" disabled={cBusy} on:click={propose}><Icon name="send" size={16} /> {cBusy ? 'กำลังส่ง…' : 'ส่งรอขึ้นทะเบียน'}</button>
          {/if}
        </footer>
      </aside>
    {:else if sel}
      {@const k = fileKind(sel.ext)}
      <aside class="dpanel" aria-label="ไฟล์ {sel.name}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref"><span class="ds-kind g-{groupOf(sel)}"><Icon name={k.icon} size={15} /> {k.t}</span> {fmtKB(sel.size)} <span class="stp {ST[sel.status]?.[1] || ''}">{ST[sel.status]?.[0]}</span></div>
            <h2>{#if sel.propCode}{sel.regCode || sel.propCode} {/if}{sel.name}</h2>
            <p>{dname(sel.dept || '')} · เก็บโดย {sel.addedBy || 'ระบบ'} · {fmtWhen(sel.addedAt)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          {#if msg}<div class="save-ok">{msg}</div>{/if}
          {#if sel.status === 'registered'}
            <div class="nextbox t-ok">
              <div class="nb-l">ขึ้นทะเบียนแล้ว</div>
              <div class="nb-t">เป็นเอกสาร {sel.regCode} โดย {sel.regBy} · {fmtWhen(sel.regAt)}</div>
              <button class="btn-sec ds-sm df-mt" on:click={() => dispatch('open', sel.regCode)}>เปิดในทะเบียนเอกสาร</button>
            </div>
          {:else if sel.status === 'returned'}
            <div class="nextbox t-warn">
              <div class="nb-l">ถูกตีกลับโดย {sel.returnBy}</div>
              <div class="nb-t">{sel.returnNote}</div>
              {#if canEdit(sel)}<button class="btn-pri ds-sm" disabled={saving} on:click={resubmit}><Icon name="send" size={15} /> แก้แล้ว ส่งรอขึ้นทะเบียนอีกครั้ง</button><span class="fh">แก้รหัส/ชื่อได้ในหัวข้อ “แก้รหัส/ชื่อ” ด้านล่าง · แก้ไฟล์ให้นำออกแล้วส่งไฟล์ใหม่</span>{/if}
            </div>
          {:else if sel.status === 'pending' && !canReg(sel)}
            <div class="nextbox t-act"><div class="nb-l">รอขึ้นทะเบียน</div><div class="nb-t">รอผู้อนุมัติของแผนกหรือ DCC ตรวจและขึ้นทะเบียน</div></div>
          {/if}

          {#if sel.status === 'pending' && canReg(sel)}
            <section class="df-reg">
              <h3>ตรวจแล้วขึ้นทะเบียน</h3>
              <div class="fgrid">
                <label class="fld"><span class="fl">รหัสเอกสาร <em>*</em></span><input bind:value={rCode} aria-invalid={!!fe.code} />{#if fe.code}<span class="ferr">{fe.code}</span>{/if}</label>
                <label class="fld"><span class="fl">ฉบับ</span><input bind:value={rRev} placeholder={revHint(rCode)} /></label>
              </div>
              <label class="fld"><span class="fl">ชื่อเอกสาร <em>*</em></span><input bind:value={rName} aria-invalid={!!fe.name} />{#if fe.name}<span class="ferr">{fe.name}</span>{/if}</label>
              <label class="fld"><span class="fl">วันที่บังคับใช้ (วว/ดด/พ.ศ.)</span><input bind:value={rEff} placeholder={today} /></label>
              <label class="fld"><span class="fl">PIN ยืนยันการลงนาม <em>*</em></span>
                <input bind:value={rPin} aria-invalid={!!fe.pin} type="password" maxlength="6" inputmode="numeric" autocomplete="current-password" placeholder="PIN 6 หลัก" />
                {#if fe.pin}<span class="ferr">{fe.pin}</span>{/if}
              </label>
              <label class="rn-chk df-chk"><input type="checkbox" bind:checked={rChk} /><span>ข้าพเจ้าตรวจและอนุมัติเอกสารนี้แล้ว ให้ขึ้นทะเบียนและมีผลบังคับใช้ทันที</span></label>
              {#if fe.chk}<span class="ferr">{fe.chk}</span>{/if}
              <div class="df-acts">
                <button class="btn-pri" disabled={saving} on:click={register}><Icon name="badge-check" size={16} /> ขึ้นทะเบียน</button>
                <button class="btn-sec" disabled={saving} on:click={() => (backOpen = !backOpen)}>ตีกลับ</button>
              </div>
              {#if backOpen}
                <label class="fld"><span class="fl">เหตุผลที่ตีกลับ <em>*</em></span>
                  <textarea rows="2" bind:value={backNote} aria-invalid={!!fe.back} placeholder="เช่น ใช้แบบฟอร์มฉบับเก่า กรุณาแก้หัวกระดาษ"></textarea>
                  {#if fe.back}<span class="ferr">{fe.back}</span>{/if}
                </label>
                <button class="btn-sec danger" disabled={saving} on:click={sendBack}>ยืนยันตีกลับ</button>
              {/if}
            </section>
          {/if}

          <div class="ds-prev">
            {#key sel.id}
              <DocBody content={content(sel)} name={sel.filename} embedUrl={storeFileUrl(sel.id)} downloadUrl={storeFileUrl(sel.id, 1)} pdfUrl={sel.view === 'pdf' ? storePdfUrl(sel.id) : ''} />
            {/key}
          </div>

          <details class="dsec">
            <summary>ข้อมูลไฟล์</summary>
            <div class="fgrid">
              <div class="fld"><span class="fl">ชื่อไฟล์ต้นฉบับ</span><span class="ds-v">{sel.filename}</span></div>
              <div class="fld"><span class="fl">ชนิด / ขนาด</span><span class="ds-v">{k.label} · {fmtKB(sel.size)}</span></div>
              <div class="fld"><span class="fl">แผนก</span><span class="ds-v">{dname(sel.dept || '')}</span></div>
              <div class="fld"><span class="fl">เพิ่มโดย</span><span class="ds-v">{sel.addedBy || 'ระบบ'}{sel.addedCode ? ` (${sel.addedCode})` : ''} · {fmtWhen(sel.addedAt)}</span></div>
            </div>
          </details>

          {#if canEdit(sel)}
            <details class="dsec">
              <summary>{editable ? 'แก้รหัส/ชื่อ / นำออก' : 'เปลี่ยนชื่อ / นำออก'}</summary>
              {#if editable}
                <label class="fld"><span class="fl">รหัสเอกสารที่เสนอ</span><input bind:value={newCode} /></label>
              {/if}
              <div class="fld"><span class="fl">ชื่อที่แสดง</span>
                <div class="ds-row">
                  <input bind:this={nameEl} bind:value={newName} on:input={() => (nameErr = '')} on:keydown={(e) => e.key === 'Enter' && rename()} aria-invalid={!!nameErr} aria-label="ชื่อที่แสดง" />
                  <button class="btn-sec" disabled={saving || (newName.trim() === sel.name && newCode.trim() === (sel.propCode || ''))} on:click={rename}>บันทึก</button>
                </div>
                {#if nameErr}<span class="ferr">{nameErr}</span>{/if}
              </div>
              {#if sel.status !== 'registered'}
                <div class="ds-del">
                  {#if !confirmDel}
                    <button class="link-danger" on:click={() => (confirmDel = true)}>นำไฟล์นี้ออก</button>
                  {:else}
                    <span class="fh">นำ “{sel.name}” ออก? ผู้อื่นจะไม่เห็นไฟล์นี้อีก</span>
                    <div class="flex gap-2"><button class="btn-sec" on:click={() => (confirmDel = false)}>ไม่ใช่</button><button class="btn-sec danger" disabled={saving} on:click={remove}>ยืนยันนำออก</button></div>
                  {/if}
                </div>
              {/if}
            </details>
          {/if}
          {#if pErr}<div class="merr">{pErr}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ปิด</button>
          <a class="btn-pri" href={storeFileUrl(sel.id, 1)} download={sel.filename}><Icon name="download" size={16} /> ดาวน์โหลด</a>
        </footer>
      </aside>
    {/if}
  </div>
</div>
{#if sel || adding}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  .ds-list { position: relative; }
  .ds-list.ds-drag { outline: 2px dashed var(--brand-600); outline-offset: -2px; }
  .ds-dropmask { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; background: rgba(238, 244, 253, .92); color: var(--brand); font-weight: 600; border-radius: inherit; pointer-events: none; z-index: 2; }
  .ds-kind { display: inline-flex; align-items: center; gap: 5px; padding: 2px 8px; border-radius: 6px; font-size: 12px; font-weight: 600; background: #EEF0F3; color: #475569; white-space: nowrap; }
  .ds-kind.g-pdf { background: #FDECEA; color: #B42318; }
  .ds-kind.g-word { background: #E8EEF8; color: #1552A8; }
  .ds-kind.g-excel { background: #E5F5EC; color: #0F7A3D; }
  .ds-kind.g-ppt { background: #FDF3E1; color: #B45309; }
  .ds-kind.g-img { background: #EEE9FB; color: #5B3FB0; }
  .ds-when { display: block; font-size: 12px; color: var(--faint); }
  .ds-foot { padding: 10px 14px; font-size: 12.5px; color: var(--faint); border-top: 1px solid var(--line); }
  .ds-note { margin: 12px 12px 0; }
  .ds-drop { display: flex; flex-direction: column; align-items: center; gap: 6px; width: 100%; padding: 28px 16px; border: 2px dashed var(--line); border-radius: 12px; background: var(--canvas); color: var(--mut); font: inherit; font-size: 14px; cursor: pointer; text-align: center; }
  .ds-drop b { color: var(--ink); font-size: 15px; }
  .ds-drop:hover, .ds-drop.on { border-color: var(--brand-600); background: #EEF4FD; color: var(--brand); }
  .ds-q { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 12px; }
  .ds-q li { display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-bottom: 1px solid var(--line); }
  .ds-q li:last-child { border-bottom: 0; }
  .ds-qn { font-size: 14px; color: var(--ink); overflow-wrap: anywhere; }
  .ds-qt { font-size: 12.5px; color: var(--mut); overflow-wrap: anywhere; }
  .ds-sm { height: 30px; padding: 0 10px; font-size: 13px; }
  .ds-v { font-size: 14px; color: var(--ink); overflow-wrap: anywhere; }
  .ds-row { display: flex; gap: 8px; }
  .ds-row input { flex: 1; min-width: 0; }
  .ds-del { margin-top: 14px; display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .ds-prev :global(.pdfframe) { height: 58vh; width: 100%; }
  .ds-prev :global(.docimg) { display: block; max-height: 58vh; margin: 0 auto; object-fit: contain; }
  .ds-prev :global(.nopreview) { padding: 24px 12px; }
  .dp-f a.btn-pri { text-decoration: none; }
  .df-code { font-weight: 600; color: var(--brand); margin-right: 2px; }
  .df-wait { display: block; width: 100%; text-align: left; margin-bottom: 12px; font: inherit; cursor: pointer; }
  .df-seg button { flex: 1; }
  .df-seg button:disabled { opacity: .5; cursor: not-allowed; }
  .df-one { padding: 18px 12px; }
  .df-reg { display: flex; flex-direction: column; gap: 10px; padding: 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--canvas); }
  .df-reg h3 { margin: 0; font-size: 15px; font-weight: 700; color: var(--ink); }
  .df-chk { display: flex; gap: 8px; align-items: flex-start; font-size: 13.5px; }
  .df-acts { display: flex; gap: 8px; }
  .df-mt { margin-top: 8px; }
  .nextbox.t-warn { background: #FDF3E1; border-color: #F3DDB3; }
  .nextbox.t-warn .nb-l { color: var(--warn); }
  @media (max-width: 760px) {
    .ds-when { display: inline; margin-left: 6px; }
    .ds-prev :global(.pdfframe) { height: 50vh; }
  }
</style>
