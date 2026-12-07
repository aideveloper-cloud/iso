<script>
  // ผู้ใช้และสิทธิ์ (ผู้ดูแลระบบ): ตารางพนักงาน + แท็บตามบทบาท + แผงขวา (ข้อมูล/บทบาท · ผู้ตรวจภายใน · PIN · ลายเซ็น · สิทธิ์เห็นเอกสาร)
  //   ทุกการแก้ในแผงขวาบันทึกด้วยปุ่มเดียวด้านล่าง (ขึ้นเมื่อมีการแก้ไข) · ตั้ง PIN ใหม่ต้องยืนยันอีกครั้ง
  import { onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { ROLES, PERMISSIONS } from './lib/mreview.js'
  import { DEPTNAME, setDepts } from './lib/const.js'
  import EmpSignature from './EmpSignature.svelte'
  import DecisionDialog from './DecisionDialog.svelte'
  import Icon from './Icon.svelte'

  export let me = null

  const ROLE_KEYS = Object.keys(ROLES)
  const ROLE_SHORT = { admin: 'ผู้ดูแล', approver: 'ผู้อนุมัติ', preparer: 'ผู้จัดทำ', viewer: 'ผู้ดู' }
  let DEPTS = Object.keys(DEPTNAME)

  // ---- แผนก: เพิ่มใหม่ / เปลี่ยนชื่อ (รหัสเปลี่ยนไม่ได้ — ผู้ใช้/เอกสารอ้างรหัส) ----
  let deptOpen = false, deptRows = [], newCode = '', newName = '', deptErr = '', deptMsg = '', deptBusy = false
  async function openDepts() {
    deptErr = ''; deptMsg = ''; newCode = ''; newName = ''
    const r = await api.departments().catch(() => null)
    deptRows = (r?.items || DEPTS.map((code) => ({ code, name: DEPTNAME[code] }))).map((x) => ({ ...x, orig: x.name }))
    deptOpen = true
  }
  async function saveDept(code, name) {
    deptErr = ''; deptMsg = ''; deptBusy = true
    const { ok, body } = await api.departmentSave(code, name)
    deptBusy = false
    if (!ok) { deptErr = body.error || 'บันทึกไม่สำเร็จ'; return false }
    setDepts(body.items); DEPTS = Object.keys(DEPTNAME)
    deptRows = body.items.map((x) => ({ ...x, orig: x.name }))
    deptMsg = `บันทึกแผนก ${code.toUpperCase()} แล้ว`
    return true
  }
  async function addDept() {
    if (!newCode.trim() || !newName.trim()) { deptErr = 'กรอกรหัสและชื่อแผนก'; return }
    if (DEPTS.includes(newCode.trim().toUpperCase())) { deptErr = 'มีรหัสแผนกนี้แล้ว — แก้ชื่อในรายการด้านบน'; return }
    if (await saveDept(newCode.trim(), newName.trim())) { newCode = ''; newName = '' }
  }
  const deptName = (dp) => DEPTNAME[dp] || dp || '—'

  let list = [], loading = true, err = ''
  let tabF = 'all', deptF = '', q = ''
  let d = null, e = null, creating = false
  let saving = false, formErr = '', msg = ''
  let sigFor = null

  async function load() {
    loading = true; err = ''
    try { list = await api.employees('', '', true) } catch (x) { err = 'โหลดรายชื่อไม่สำเร็จ: ' + x.message }
    loading = false
  }
  onMount(load)

  // ---- รายการ ----
  const TABS = [
    ['all', 'ทั้งหมด', (u) => u.status === 'active'],
    ['admin', ROLE_SHORT.admin, (u) => u.status === 'active' && u.role === 'admin'],
    ['approver', ROLE_SHORT.approver, (u) => u.status === 'active' && u.role === 'approver'],
    ['preparer', ROLE_SHORT.preparer, (u) => u.status === 'active' && u.role === 'preparer'],
    ['viewer', ROLE_SHORT.viewer, (u) => u.status === 'active' && u.role === 'viewer'],
    ['inactive', 'ปิดใช้งาน', (u) => u.status !== 'active'],
  ]
  $: needle = q.trim().toLowerCase()
  $: base = list.filter((u) => (!deptF || u.dept === deptF) && (!needle || `${u.empCode} ${u.nameTh} ${u.nameEn} ${u.position} ${u.dept} ${deptName(u.dept)}`.toLowerCase().includes(needle)))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = base.filter(TABS.find(([k]) => k === tabF)[2]).slice().sort((a, b) => a.empCode.localeCompare(b.empCode))
  const nScope = (u) => Object.keys(u.docScope || {}).length

  // ---- สิทธิ์เห็นเอกสาร: ตาราง แผนก × ประเภท · เก็บเฉพาะช่องที่ต่างจากค่าเริ่มต้น (server ตรวจทุกคำขอ) ----
  const SCOPE_TYPES = ['QM', 'QP', 'WI', 'FM']
  let docCount = {}, scopeShow = {}, scopeTouched = false
  // ค่าเริ่มต้น: DCC เห็นทุกหมวด · คนอื่นเห็นเอกสารแผนกตนเอง + คู่มือคุณภาพ (QM) — ไม่นับฉบับที่แชร์ผ่านรายชื่อแจกจ่าย
  const defSees = (dept, dp, t) => dept === 'DCC' || dp === dept || t === 'QM'
  const buildScope = (u, dept) => {
    const sc = u.docScope || {}
    return Object.fromEntries(DEPTS.flatMap((dp) => SCOPE_TYPES.map((t) => { const k = `${dp}:${t}`; return [k, k in sc ? sc[k] : defSees(dept, dp, t)] })))
  }
  let scopeBase = {}
  // เปลี่ยนแผนกแต่ยังไม่แตะตาราง → แสดงค่าที่จะมีผลจริงตามแผนกใหม่
  function onDept() { if (!scopeTouched) scopeShow = buildScope(d, e.dept) }
  $: scopeDirty = !!d && e?.role !== 'admin' && d.role !== 'admin' && scopeTouched && Object.keys(scopeShow).some((k) => scopeShow[k] !== scopeBase[k])
  $: nOverride = e ? Object.entries(scopeShow).filter(([k, on]) => { const [dp, t] = k.split(':'); return on !== defSees(e.dept, dp, t) }).length : 0
  function touch() { scopeTouched = true; scopeShow = scopeShow }
  function setRow(dp, on) { for (const t of SCOPE_TYPES) scopeShow[`${dp}:${t}`] = on; touch() }
  function setCol(t, on) { for (const dp of DEPTS) scopeShow[`${dp}:${t}`] = on; touch() }
  function resetScope() { for (const dp of DEPTS) for (const t of SCOPE_TYPES) scopeShow[`${dp}:${t}`] = defSees(e.dept, dp, t); touch() }
  async function loadDocCount() {
    if (Object.keys(docCount).length) return
    try { const docs = await api.docs(); const c = {}; for (const x of docs) { const k = `${x.dept}:${x.type}`; c[k] = (c[k] || 0) + 1 } docCount = c } catch (x) {}
  }

  // ---- รายละเอียด ----
  const EDIT_KEYS = ['nameTh', 'position', 'dept', 'role', 'status']
  function openDetail(u, keepMsg = false) {
    creating = false; formErr = ''; if (!keepMsg) msg = ''
    d = u; e = { ...u, internalAuditor: !!u.internalAuditor }
    scopeTouched = false; scopeShow = buildScope(u, u.dept); scopeBase = { ...scopeShow }; pinOpen = false; newPin = ''; pinErr = ''
    loadDocCount()
  }
  function closePanel() { d = null; e = null; creating = false }
  function discard() { openDetail(d) }
  $: profileDirty = !!d && !!e && EDIT_KEYS.some((k) => String(e[k] ?? '') !== String(d[k] ?? ''))
  $: audDirty = !!d && !!e && e.internalAuditor !== !!d.internalAuditor
  $: dirty = profileDirty || audDirty || scopeDirty
  const isSelf = (u) => u?.empCode === me?.empCode

  async function saveDetail() {
    if (!e.nameTh.trim()) { formErr = 'กรอกชื่อ-สกุล'; return }
    saving = true; formErr = ''
    const done = []
    if (profileDirty) {
      const r = await api.employeeSave({ create: false, empCode: d.empCode, nameTh: e.nameTh.trim(), nameEn: d.nameEn || '', position: e.position, dept: e.dept, role: e.role, status: e.status, managerCode: d.managerCode || '' })
      if (!r.ok) { saving = false; formErr = r.body.error || 'บันทึกข้อมูลผู้ใช้ไม่สำเร็จ'; return }
      done.push('ข้อมูลและบทบาท')
    }
    if (audDirty) {
      const r = await api.iaSetAuditor(d.empCode, e.internalAuditor)
      if (!r.ok) { saving = false; formErr = r.body.error || 'บันทึกผู้ตรวจติดตามภายในไม่สำเร็จ'; return }
      done.push(e.internalAuditor ? 'ขึ้นทะเบียนผู้ตรวจภายใน' : 'ถอนจากทะเบียนผู้ตรวจภายใน')
    }
    if (scopeDirty) {
      const scope = Object.fromEntries(Object.entries(scopeShow).filter(([k, on]) => { const [dp, t] = k.split(':'); return on !== defSees(e.dept, dp, t) }))
      const r = await api.employeeDocScope(d.empCode, scope)
      if (!r.ok) { saving = false; formErr = r.body.error || 'บันทึกสิทธิ์เห็นเอกสารไม่สำเร็จ'; return }
      done.push('สิทธิ์เห็นเอกสาร')
    }
    saving = false
    await reselect(d.empCode, `บันทึก${done.join(' · ')}แล้ว — มีผลทันทีในคำขอถัดไป`)
  }
  async function reselect(code, m) {
    await load()
    const u = list.find((x) => x.empCode === code)
    if (u) openDetail(u, true)
    msg = m
  }

  // ---- ตั้ง PIN ใหม่ (ยืนยันอีกครั้งก่อนบันทึก) ----
  let pinOpen = false, newPin = '', pinErr = '', pinEl, pinConfirm = false
  function askPin() {
    if (!/^\d{6}$/.test(newPin)) { pinErr = 'PIN ใหม่ต้องเป็นตัวเลข 6 หลัก'; pinEl?.focus(); return }
    pinErr = ''; pinConfirm = true
  }
  async function onPinConfirm(ev) {
    const { fail } = ev.detail
    const r = await api.employeeSave({ create: false, empCode: d.empCode, nameTh: d.nameTh, nameEn: d.nameEn || '', position: d.position, dept: d.dept, role: d.role, status: d.status, managerCode: d.managerCode || '', pin: newPin })
    if (!r.ok) { fail(r.body.error || 'ตั้ง PIN ใหม่ไม่สำเร็จ'); return }
    pinConfirm = false
    await reselect(d.empCode, `ตั้ง PIN ใหม่ให้ ${d.empCode} ${d.nameTh} แล้ว — ผู้ใช้ต้องเปลี่ยน PIN เองเมื่อเข้าสู่ระบบครั้งถัดไป`)
  }

  // ---- เพิ่มผู้ใช้ ----
  const blank = () => ({ empCode: '', nameTh: '', pin: '', role: 'preparer', dept: '', position: '' })
  let f = blank(), more = false, fe = {}, codeEl, nameEl, newPinEl
  function openCreate() { d = null; e = null; f = blank(); fe = {}; more = false; formErr = ''; msg = ''; creating = true }
  async function submitCreate() {
    f.empCode = f.empCode.trim()
    fe = {}
    if (!f.empCode) fe.code = 'กรอกรหัสพนักงาน'
    else if (list.some((u) => u.empCode === f.empCode)) fe.code = `รหัส ${f.empCode} มีอยู่แล้ว — เลือกคนนั้นจากตารางเพื่อแก้ไข`
    if (!f.nameTh.trim()) fe.name = 'กรอกชื่อ-สกุล'
    if (!/^\d{6}$/.test(f.pin)) fe.pin = 'ตั้ง PIN เริ่มต้นเป็นตัวเลข 6 หลัก'
    if (fe.code) { codeEl?.focus(); return }
    if (fe.name) { nameEl?.focus(); return }
    if (fe.pin) { newPinEl?.focus(); return }
    saving = true; formErr = ''
    const r = await api.employeeSave({ create: true, empCode: f.empCode, nameTh: f.nameTh.trim(), nameEn: '', position: f.position, dept: f.dept, role: f.role, status: 'active', managerCode: '', pin: f.pin })
    saving = false
    if (!r.ok) { formErr = r.body.error || 'เพิ่มผู้ใช้ไม่สำเร็จ'; return }
    creating = false
    tabF = 'all'
    await reselect(f.empCode, `เพิ่มผู้ใช้ ${f.empCode} ${f.nameTh} แล้ว — เข้าสู่ระบบด้วย PIN เริ่มต้น และต้องตั้ง PIN ใหม่ครั้งแรก`)
  }

  function onKey(k) { if (k.key === 'Escape' && !sigFor && !pinConfirm && (d || creating)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ผู้ใช้และสิทธิ์</h1>
      <p class="pg-sub pg-flow">เลือกพนักงานเพื่อกำหนดบทบาท แผนก PIN ลายเซ็น และเอกสารที่เห็นได้</p>
    </div>
    {#if me?.role === 'admin'}<div class="pg-act"><button class="btn-sec" on:click={openDepts}><Icon name="building" size={16} /> แผนก</button><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> เพิ่มผู้ใช้</button></div>{/if}
  </div>

  {#if me?.role !== 'admin'}
    <div class="merr">หน้านี้สำหรับผู้ดูแลระบบเท่านั้น</div>
  {:else}
    <div class="split {d || creating ? 'has-panel' : ''}">
      <section class="bx list-bx">
        <div class="ltabs" role="tablist">
          {#each TABS as [k, label]}
            <button role="tab" aria-selected={tabF === k} class:on={tabF === k} on:click={() => (tabF = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
          {/each}
        </div>
        <div class="ltools">
          <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัส ชื่อ ตำแหน่ง" aria-label="ค้นหาผู้ใช้" /></label>
          <select class="lsel" bind:value={deptF} aria-label="แผนก">
            <option value="">ทุกแผนก</option>
            {#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}
          </select>
        </div>

        {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
        {#if loading && !list.length}
          <div class="loadwrap !py-10"><span class="spin"></span></div>
        {:else if !rows.length}
          <div class="empty-state !py-12"><Icon name="user" size={38} stroke={1.5} /><p>{needle || deptF ? 'ไม่พบผู้ใช้ที่ตรงกับคำค้น' : 'ไม่มีผู้ใช้ในแท็บนี้'}</p></div>
        {:else}
          <table class="dtable">
            <thead><tr><th>รหัส</th><th>ชื่อ</th><th class="c-who">แผนก</th><th class="c-due">ข้อมูลเพิ่มเติม</th><th>บทบาท</th></tr></thead>
            <tbody>
              {#each rows as u (u.empCode)}
                <tr class:sel={d?.empCode === u.empCode} class:off={u.status !== 'active'} tabindex="0" on:click={() => openDetail(u)} on:keydown={(k) => k.key === 'Enter' && openDetail(u)}>
                  <td class="c-ref"><span class="ref">{u.empCode}</span></td>
                  <td class="c-title"><span class="t">{u.nameTh}</span>{#if u.position}<span class="s">{u.position}</span>{/if}</td>
                  <td class="c-who">{deptName(u.dept)}</td>
                  <td class="c-due"><span class="flags">
                    {#if u.internalAuditor}<span class="flag f-aud" title="ผู้ตรวจติดตามภายใน">ผู้ตรวจ</span>{/if}
                    {#if u.hasSignature}<span class="flag f-ok" title="มีลายเซ็นแล้ว">ลายเซ็น</span>{/if}
                    {#if u.role !== 'admin' && nScope(u)}<span class="flag f-scope" title="กำหนดสิทธิ์เห็นเอกสารเอง">เอกสาร {nScope(u)}</span>{/if}
                    {#if u.mustChangePin}<span class="flag f-pin">รอตั้ง PIN</span>{/if}
                  </span></td>
                  <td class="c-st"><span class="stp r-{u.status === 'active' ? u.role : 'off'}">{u.status === 'active' ? ROLE_SHORT[u.role] || u.role : 'ปิดใช้งาน'}</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}

        <details class="dsec perm-sec">
          <summary>บทบาทแต่ละแบบทำอะไรได้บ้าง</summary>
          <div class="perm-wrap">
            <table class="perm">
              <thead><tr><th>สิทธิ์</th>{#each ROLE_KEYS as r}<th>{ROLE_SHORT[r]}</th>{/each}</tr></thead>
              <tbody>
                {#each PERMISSIONS as [label, roles]}
                  <tr><td>{label}</td>{#each ROLE_KEYS as r}<td class="pc">{#if roles.includes(r)}<span class="yes"><Icon name="circle-check" size={15} /></span>{:else}<span class="no">—</span>{/if}</td>{/each}</tr>
                {/each}
              </tbody>
            </table>
          </div>
          <p class="fh">ทุกการลงนามต้องกรอก PIN ซ้ำ · ผู้ที่จัดทำรายการอนุมัติรายการนั้นเองไม่ได้ · ผู้ดูแลระบบได้รับยกเว้นกฎแยกหน้าที่ (ใช้เมื่อจำเป็นเท่านั้น และถูกบันทึกในบันทึกการใช้งาน) · ปิดบัญชีแล้วเซสชันใช้ไม่ได้ทันที</p>
        </details>
      </section>

      {#if creating}
        <aside class="dpanel" aria-label="เพิ่มผู้ใช้ใหม่">
          <header class="dp-h">
            <div class="min-w-0 flex-1"><h2>เพิ่มผู้ใช้ใหม่</h2><p>ผู้ใช้ต้องเปลี่ยน PIN เองเมื่อเข้าสู่ระบบครั้งแรก</p></div>
            <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
          </header>
          <div class="dp-body">
            <label class="fld"><span class="fl">รหัสพนักงาน <em>*</em></span><input bind:this={codeEl} bind:value={f.empCode} on:input={() => (fe.code = '')} aria-invalid={!!fe.code} autocomplete="off" placeholder="เช่น 100120" />{#if fe.code}<span class="ferr">{fe.code}</span>{/if}</label>
            <label class="fld"><span class="fl">ชื่อ-สกุล <em>*</em></span><input bind:this={nameEl} bind:value={f.nameTh} on:input={() => (fe.name = '')} aria-invalid={!!fe.name} />{#if fe.name}<span class="ferr">{fe.name}</span>{/if}</label>
            <label class="fld"><span class="fl">PIN เริ่มต้น 6 หลัก <em>*</em></span><input bind:this={newPinEl} bind:value={f.pin} on:input={() => (fe.pin = '')} aria-invalid={!!fe.pin} type="password" maxlength="6" inputmode="numeric" autocomplete="new-password" />{#if fe.pin}<span class="ferr">{fe.pin}</span>{:else}<span class="fh">แจ้ง PIN นี้ให้พนักงาน ระบบจะบังคับให้ตั้งใหม่ครั้งแรก</span>{/if}</label>
            <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : `บทบาท (${ROLE_SHORT[f.role]}) แผนก ตำแหน่ง`}</button>
            {#if more}
              <div class="fgrid">
                <label class="fld"><span class="fl">บทบาท</span><select bind:value={f.role}>{#each ROLE_KEYS as r}<option value={r}>{ROLES[r]}</option>{/each}</select></label>
                <label class="fld"><span class="fl">แผนก</span><select bind:value={f.dept}><option value="">— ไม่ระบุ —</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
              </div>
              <label class="fld"><span class="fl">ตำแหน่ง</span><input bind:value={f.position} /></label>
            {/if}
            {#if formErr}<div class="merr">{formErr}</div>{/if}
          </div>
          <footer class="dp-f">
            <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
            <button class="btn-pri" disabled={saving} on:click={submitCreate}>{saving ? 'กำลังบันทึก…' : 'เพิ่มผู้ใช้'}</button>
          </footer>
        </aside>
      {:else if d && e}
        <aside class="dpanel" aria-label="ผู้ใช้ {d.empCode}">
          <header class="dp-h">
            <div class="min-w-0 flex-1">
              <div class="dp-ref">{d.empCode} <span class="stp r-{d.status === 'active' ? d.role : 'off'}">{d.status === 'active' ? ROLE_SHORT[d.role] || d.role : 'ปิดใช้งาน'}</span></div>
              <h2>{d.nameTh}</h2>
              <p>{d.position || '—'} · {deptName(d.dept)}{#if isSelf(d)} · (บัญชีของคุณ){/if}</p>
            </div>
            <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
          </header>

          <div class="dp-body">
            {#if msg}<div class="save-ok">{msg}</div>{/if}
            {#if d.mustChangePin}<div class="nextbox"><div class="nb-l">สถานะ</div><div class="nb-t">รอผู้ใช้ตั้ง PIN ใหม่เมื่อเข้าสู่ระบบครั้งถัดไป</div></div>{/if}

            <details class="dsec" open>
              <summary>ข้อมูลและบทบาท</summary>
              <label class="fld"><span class="fl">ชื่อ-สกุล</span><input bind:value={e.nameTh} /></label>
              <div class="fgrid">
                <label class="fld"><span class="fl">ตำแหน่ง</span><input bind:value={e.position} /></label>
                <label class="fld"><span class="fl">แผนก</span><select bind:value={e.dept} on:change={onDept}><option value="">—</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
                <label class="fld"><span class="fl">บทบาท</span><select bind:value={e.role}>{#each ROLE_KEYS as r}<option value={r}>{ROLES[r]}</option>{/each}</select></label>
                <label class="fld"><span class="fl">สถานะบัญชี</span><select bind:value={e.status}><option value="active">ใช้งาน</option><option value="inactive">ปิดใช้งาน</option></select></label>
              </div>
              {#if e.status === 'inactive' && d.status === 'active'}<p class="fh warn">ปิดบัญชีแล้ว ผู้ใช้นี้จะเข้าระบบไม่ได้ทันที</p>{/if}
              <label class="chk"><input type="checkbox" bind:checked={e.internalAuditor} /> <span><b>ผู้ตรวจติดตามคุณภาพภายใน</b><br /><span class="fh">ขึ้นทะเบียนใน FM-MR-011 · เลือกเข้าทีมตรวจติดตามภายในได้</span></span></label>
            </details>

            <details class="dsec" open={d.role !== 'admin' && nScope(d) > 0}>
              <summary>เห็นเอกสาร{#if e.role === 'admin'}<span class="gap-n g-mut">ทั้งหมด</span>{:else if nOverride}<span class="gap-n">กำหนดเอง {nOverride}</span>{:else}<span class="gap-n g-mut">ตามแผนก</span>{/if}</summary>
              {#if e.role === 'admin'}
                <p class="dtext">ผู้ดูแลระบบเห็นเอกสารทุกฉบับเสมอ — กำหนดรายคนไม่ได้</p>
              {:else}
                <p class="fh">ติ๊ก = เห็นเอกสารของแผนกและประเภทนั้น (คลังเอกสาร ค้นหา ผู้ช่วย AI และบันทึกแบบฟอร์ม FM) · ค่าเริ่มต้น: แผนกตนเอง <b>{deptName(e.dept)}</b> + คู่มือคุณภาพ{#if e.dept === 'DCC'} (DCC เห็นทุกหมวด){/if} · ช่อง<span class="ov-key">สีเหลือง</span> = ต่างจากค่าเริ่มต้น</p>
                <div class="ds-wrap">
                  <table class="ds">
                    <thead><tr><th>แผนก</th>{#each SCOPE_TYPES as t}<th><button class="ds-hdr" title="สลับทั้งคอลัมน์" on:click={() => setCol(t, !DEPTS.every((dp) => scopeShow[`${dp}:${t}`]))}>{t}</button></th>{/each}</tr></thead>
                    <tbody>
                      {#each DEPTS as dp}
                        <tr>
                          <td><button class="ds-hdr ds-row" title="สลับทั้งแถว" on:click={() => setRow(dp, !SCOPE_TYPES.every((t) => scopeShow[`${dp}:${t}`]))}>{DEPTNAME[dp]}</button></td>
                          {#each SCOPE_TYPES as t}
                            {@const k = `${dp}:${t}`}
                            <td class="pc" class:ov={scopeShow[k] !== defSees(e.dept, dp, t)}>
                              <label class="ds-cell"><input type="checkbox" bind:checked={scopeShow[k]} on:change={touch} aria-label="{DEPTNAME[dp]} {t}" /><span class="ds-n">{docCount[k] || '–'}</span></label>
                            </td>
                          {/each}
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
                <p class="fh">ตัวเลข = จำนวนเอกสารในหมวดนั้น · ฉบับที่ต้องรับทราบ คำขอที่ค้าง และใบที่ตนจัดทำ/ลงนาม ยังเห็นเสมอ · เอกสารที่แชร์ผ่านรายชื่อแจกจ่ายยังเห็นตามเดิม เว้นแต่ปิดหมวดนั้นที่นี่</p>
                {#if nOverride}<button class="more-tg" on:click={resetScope}><Icon name="rotate-ccw" size={14} /> คืนค่าเริ่มต้นตามแผนก</button>{/if}
              {/if}
            </details>

            <details class="dsec">
              <summary>PIN และลายเซ็น{#if !d.hasSignature}<span class="gap-n">ยังไม่มีลายเซ็น</span>{/if}</summary>
              <div class="row-act">
                <div class="min-w-0"><b>ลายเซ็น</b><br /><span class="fh">{d.hasSignature ? 'มีลายเซ็นแล้ว ใช้วางบนแบบฟอร์มที่ลงนาม' : 'ยังไม่มีลายเซ็น'}</span></div>
                <button class="btn-sec" on:click={() => (sigFor = d)}><Icon name="pen-line" size={15} /> {d.hasSignature ? 'ดู/เปลี่ยน' : 'ตั้งลายเซ็น'}</button>
              </div>
              <div class="row-act">
                <div class="min-w-0"><b>PIN</b><br /><span class="fh">{d.mustChangePin ? 'รอผู้ใช้ตั้ง PIN ใหม่' : 'ผู้ใช้ลืม PIN? ตั้ง PIN ชั่วคราวให้ แล้วผู้ใช้ต้องเปลี่ยนเอง'}</span></div>
                {#if !pinOpen}<button class="btn-sec" on:click={() => { pinOpen = true; newPin = ''; pinErr = '' }}><Icon name="refresh-cw" size={15} /> ตั้ง PIN ใหม่</button>{/if}
              </div>
              {#if pinOpen}
                <div class="pin-box">
                  <label class="fld"><span class="fl">PIN ใหม่ 6 หลัก</span><input bind:this={pinEl} bind:value={newPin} on:input={() => (pinErr = '')} aria-invalid={!!pinErr} type="password" maxlength="6" inputmode="numeric" autocomplete="new-password" />{#if pinErr}<span class="ferr">{pinErr}</span>{/if}</label>
                  <div class="flex gap-2 flex-wrap">
                    <button class="btn-pri" on:click={askPin}>ตั้ง PIN ใหม่</button>
                    <button class="btn-sec" on:click={() => { pinOpen = false; newPin = ''; pinErr = '' }}>ยกเลิก</button>
                  </div>
                </div>
              {/if}
            </details>

            {#if formErr}<div class="merr">{formErr}</div>{/if}
          </div>

          {#if dirty}
            <footer class="dp-f">
              <span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>
              <button class="btn-sec" disabled={saving} on:click={discard}>ยกเลิกการแก้ไข</button>
              <button class="btn-pri" disabled={saving} on:click={saveDetail}>{saving ? 'กำลังบันทึก…' : 'บันทึก'}</button>
            </footer>
          {/if}
        </aside>
      {/if}
    </div>
  {/if}
</div>
{#if d || creating}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if pinConfirm && d}
  <DecisionDialog title="ตั้ง PIN ใหม่ให้ผู้ใช้" message="{d.empCode} · {d.nameTh} — PIN เดิมใช้ไม่ได้ทันที และผู้ใช้ต้องเปลี่ยน PIN เองเมื่อเข้าสู่ระบบครั้งถัดไป" {me}
    commentLabel="หมายเหตุ (ถ้ามี)" withPin={false} confirmLabel="ยืนยันตั้ง PIN ใหม่" danger on:confirm={onPinConfirm} on:cancel={() => (pinConfirm = false)} />
{/if}
{#if sigFor}<EmpSignature emp={sigFor} on:close={() => (sigFor = null)} on:saved={() => { const c = sigFor.empCode; sigFor = null; reselect(c, 'บันทึกลายเซ็นแล้ว') }} />{/if}

{#if deptOpen}
  <div class="sgbg" role="presentation" on:mousedown|self={() => (deptOpen = false)}>
    <div class="sgbox wide" role="dialog" aria-label="แผนก">
      <h3>แผนก</h3>
      <div class="sgs">เพิ่มแผนกใหม่ หรือแก้ชื่อแผนก — รหัสแผนกเปลี่ยนไม่ได้ เพราะผู้ใช้และเอกสารอ้างอิงรหัส</div>
      <div class="dp-list">
        {#each deptRows as r (r.code)}
          <div class="dp-row">
            <span class="dp-code">{r.code}</span>
            <input bind:value={r.name} aria-label="ชื่อแผนก {r.code}" maxlength="80" />
            <button class="mbtn gh" disabled={deptBusy || !r.name.trim() || r.name.trim() === r.orig} on:click={() => saveDept(r.code, r.name)}>บันทึก</button>
          </div>
        {/each}
      </div>
      <div class="sg-sec mt-4">เพิ่มแผนกใหม่</div>
      <div class="dp-row">
        <input class="dp-new-code" bind:value={newCode} placeholder="รหัส เช่น IT" maxlength="10" aria-label="รหัสแผนกใหม่" />
        <input bind:value={newName} placeholder="ชื่อแผนก เช่น IT เทคโนโลยีสารสนเทศ" maxlength="80" aria-label="ชื่อแผนกใหม่" on:keydown={(k) => k.key === 'Enter' && addDept()} />
        <button class="mbtn accent" disabled={deptBusy} on:click={addDept}>เพิ่มแผนก</button>
      </div>
      {#if deptErr}<div class="merr mt-2">{deptErr}</div>{/if}
      {#if deptMsg}<div class="dp-ok mt-2">{deptMsg}</div>{/if}
      <div class="sgact"><button class="mbtn gh" on:click={() => (deptOpen = false)}>ปิด</button></div>
    </div>
  </div>
{/if}

<style>
  .dp-list { display: flex; flex-direction: column; gap: 6px; max-height: 340px; overflow: auto; margin-top: 10px; }
  .dp-row { display: flex; gap: 8px; align-items: center; }
  .dp-row input { flex: 1; min-width: 0; border: 1px solid var(--line); border-radius: 8px; padding: 7px 10px; font: inherit; font-size: 14px; }
  .dp-row .dp-new-code { flex: 0 0 120px; text-transform: uppercase; }
  .dp-code { flex: 0 0 60px; font-weight: 600; font-size: 13px; color: var(--side-bg, #0A2454); }
  .dp-ok { color: #1f7a3d; background: #e8f6ec; border: 1px solid #bfe3c9; border-radius: 8px; padding: 8px 12px; font-size: 13px; }
  .stp.r-admin { background: #FDECEA; color: var(--danger); }
  .stp.r-approver { background: #EEE9FB; color: #5B3FB0; }
  .stp.r-preparer { background: #E8EEF8; color: var(--brand); }
  .stp.r-viewer, .stp.r-off { background: var(--canvas); color: var(--mut); }
  tr.off .t, tr.off .ref { color: var(--faint); }
  .flags { display: inline-flex; flex-wrap: wrap; gap: 4px; }
  .flag { font-size: 11.5px; padding: 1px 7px; border-radius: 999px; background: var(--canvas); color: var(--mut); white-space: nowrap; }
  .f-aud { background: #EEE9FB; color: #5B3FB0; }
  .f-ok { background: #E5F5EC; color: var(--ok); }
  .f-scope { background: #FEF3C7; color: #92400E; }
  .f-pin { background: #FDF3E1; color: var(--warn); }
  .perm-sec { margin: 12px; }
  .perm-wrap, .ds-wrap { overflow-x: auto; margin-bottom: 8px; }
  .perm { width: 100%; border-collapse: collapse; font-size: 13px; }
  .perm th, .perm td { padding: 7px 8px; border-bottom: 1px solid var(--line); text-align: left; vertical-align: top; }
  .perm th { font-size: 12.5px; color: var(--mut); font-weight: 600; white-space: nowrap; }
  .pc { text-align: center !important; }
  .yes { color: var(--ok); display: inline-flex; }
  .no { color: var(--faint); }
  .g-mut { background: var(--canvas); color: var(--mut); }
  .warn { color: var(--warn); }
  .chk { display: flex; gap: 10px; align-items: flex-start; margin-top: 12px; font-size: 14px; cursor: pointer; }
  .chk input { width: 18px; height: 18px; margin-top: 2px; flex: none; }
  .ds { width: 100%; border-collapse: collapse; font-size: 13px; margin-top: 8px; }
  .ds th, .ds td { border-bottom: 1px solid var(--line); padding: 4px 6px; }
  .ds td:first-child { text-align: left; }
  .ds-hdr { font: inherit; font-weight: 600; background: none; border: 0; cursor: pointer; padding: 3px 4px; border-radius: 6px; color: var(--ink); }
  .ds-hdr:hover { background: var(--canvas); }
  .ds-row { font-weight: 500; text-align: left; }
  .ds-cell { display: inline-flex; align-items: center; gap: 5px; cursor: pointer; }
  .ds-n { font-size: 11px; color: var(--faint); min-width: 14px; text-align: left; }
  .ov, .ov-key { background: #FEF3C7; }
  .ov-key { padding: 0 4px; margin: 0 2px; border-radius: 4px; }
  .row-act { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 14px; padding: 8px 0; flex-wrap: wrap; }
  .row-act + .row-act { border-top: 1px solid var(--line); }
  .pin-box { display: flex; flex-direction: column; gap: 10px; padding: 12px; border-radius: 10px; background: var(--canvas); }
</style>
