<script>
  // ขึ้นทะเบียนเอกสารใหม่เข้า Master List — เฉพาะผู้มีสิทธิ์อนุมัติ มีผลทันที
  //   แสดงในแผงขวาของหน้าทะเบียน (ไม่ใช่หน้าต่างลอย): ไฟล์ + รหัส + ชื่อ ก่อน ส่วนเสริมพับไว้ แล้วลงนามด้วย PIN
  import { createEventDispatcher, onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { typeLabel, DEPTNAME } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let docs = []
  export let me = null
  const dispatch = createEventDispatcher()

  const now = new Date()
  const today = `${String(now.getDate()).padStart(2, '0')}/${String(now.getMonth() + 1).padStart(2, '0')}/${now.getFullYear() + 543}`
  let code = '', name = '', deptName = '', rev = '', eff = today, note = '', pin = ''
  let file = null, fileInput, chk = false, err = '', busy = false, more = false
  let fe = {} // ข้อความผิดพลาดใต้ช่อง
  let el = {} // อ้างอิงช่องเพื่อ focus

  $: c = code.trim().toUpperCase()
  $: parts = c.split('-')
  $: codeOk = /^[A-Z]+(-[A-Z0-9]+)+$/.test(c)
  $: type = codeOk ? parts[0] : ''
  $: dept = codeOk ? parts[1] : ''
  $: knownDept = dept ? docs.find((d) => d.dept === dept)?.deptName || DEPTNAME[dept] || '' : '' // ผู้ใช้บางคนเห็นเฉพาะเอกสารแผนกตัวเอง → ใช้ชื่อฝ่ายมาตรฐานด้วย
  $: exists = codeOk && docs.some((d) => d.code === c)
  $: isForm = type === 'FM'
  $: revHint = isForm ? 'Rev.00' : 'v1.0'

  onMount(() => el.file?.focus())

  // เลือกไฟล์แล้วเติมชื่อเอกสาร/รหัสจากชื่อไฟล์ให้ (ถ้ายังว่าง) เช่น "SD-HR-002 องค์ความรู้ขององค์กร.doc"
  function onPick(e) {
    const f = e.target.files?.[0]
    e.target.value = ''
    if (!f) return
    file = f
    fe = { ...fe, file: '' }
    const stem = f.name.replace(/\.[^.]+$/, '')
    const m = stem.match(/^([A-Za-z]+(?:-[A-Za-z0-9]+)+)\s*(.*)$/)
    if (m) {
      if (!code.trim()) code = m[1].toUpperCase()
      if (!name.trim() && m[2].trim()) name = m[2].trim()
    } else if (!name.trim()) name = stem
  }

  function readB64(f) {
    return new Promise((ok, bad) => {
      const rd = new FileReader()
      rd.onload = () => ok(String(rd.result).split(',')[1])
      rd.onerror = () => bad(rd.error)
      rd.readAsDataURL(f)
    })
  }

  function fail(k, msg) { fe = { [k]: msg }; err = ''; el[k]?.focus(); return false }
  function validate() {
    if (!file) return fail('file', 'กรุณาเลือกไฟล์เอกสาร')
    if (!codeOk) return fail('code', 'รหัสเอกสารไม่ถูกต้อง — ใช้รูปแบบเช่น SD-HR-002')
    if (exists) return fail('code', `มี ${c} ในทะเบียนอยู่แล้ว — ถ้าจะออกฉบับใหม่ให้เปิดเอกสารนั้นแล้วอัปโหลดฉบับใหม่`)
    if (!knownDept && !deptName.trim()) return fail('deptName', `ยังไม่มีฝ่าย ${dept} ในทะเบียน — กรุณาระบุชื่อฝ่าย`)
    if (!name.trim()) return fail('name', 'กรุณาระบุชื่อเอกสาร')
    if (!/^\d{6}$/.test(pin.trim())) return fail('pin', 'กรุณากรอก PIN 6 หลักเพื่อยืนยันการลงนาม')
    if (!chk) return fail('chk', 'กรุณาติ๊กยืนยันก่อนบันทึก')
    fe = {}
    return true
  }

  async function save() {
    if (!validate()) return
    err = ''
    busy = true
    try {
      const dataBase64 = await readB64(file)
      const { ok, body } = await api.docRegister({
        code: c, name: name.trim(), deptName: knownDept ? '' : deptName.trim(),
        rev: rev.trim(), eff: eff.trim(), note: note.trim(), filename: file.name, dataBase64, pin: pin.trim(),
      })
      if (!ok) { err = body.error || 'ขึ้นทะเบียนไม่สำเร็จ'; return }
      dispatch('done', body)
    } catch (e) {
      err = 'อ่านไฟล์ไม่ได้: ' + e
    } finally {
      busy = false
    }
  }
  const clr = (k) => () => { if (fe[k]) fe = { ...fe, [k]: '' } }
</script>

<aside class="dpanel" aria-label="ขึ้นทะเบียนเอกสารใหม่">
  <header class="dp-h">
    <div class="min-w-0 flex-1">
      <h2>ขึ้นทะเบียนเอกสารใหม่</h2>
      <p>เข้า Master List และมีผลบังคับใช้ทันที (คุณมีสิทธิ์อนุมัติ)</p>
    </div>
    <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('cancel')}><Icon name="x" size={18} /></button>
  </header>

  <div class="dp-body">
    <p class="fh rn-hint">ถ้าเป็นเอกสารที่มีอยู่แล้วและจะออกฉบับใหม่ ให้เปิดเอกสารนั้นแล้วกดอัปโหลดฉบับใหม่แทน</p>

    <div class="fld"><span class="fl">ไฟล์เอกสาร <em>*</em></span>
      <input bind:this={fileInput} type="file" class="hidden" on:change={onPick} />
      <button bind:this={el.file} class="rn-file" class:has={file} class:bad={fe.file} on:click={() => fileInput.click()}>
        <Icon name={file ? 'file-text' : 'upload'} size={18} />
        <span>{file ? file.name : 'เลือกไฟล์ (Word, Excel, PDF…)'}</span>
        {#if file}<span class="rn-chg">เปลี่ยน</span>{/if}
      </button>
      {#if fe.file}<span class="ferr">{fe.file}</span>{:else}<span class="fh">ตั้งชื่อไฟล์ขึ้นต้นด้วยรหัส ระบบจะเติมรหัสและชื่อให้</span>{/if}
    </div>

    <label class="fld"><span class="fl">รหัสเอกสาร <em>*</em></span>
      <input bind:this={el.code} bind:value={code} on:input={clr('code')} aria-invalid={!!fe.code || exists} placeholder="เช่น SD-HR-002" autocomplete="off" />
      {#if fe.code}<span class="ferr">{fe.code}</span>
      {:else if exists}<span class="ferr">มี {c} ในทะเบียนอยู่แล้ว</span>
      {:else if codeOk}<span class="fh">{type} · {typeLabel(type)} · ฝ่าย {knownDept || dept + ' (ฝ่ายใหม่)'}</span>
      {:else}<span class="fh">ประเภทและฝ่ายอ่านจากรหัส เช่น FM-QC-010</span>{/if}
    </label>

    {#if codeOk && !knownDept}
      <label class="fld"><span class="fl">ชื่อฝ่าย {dept} <em>*</em></span>
        <input bind:this={el.deptName} bind:value={deptName} on:input={clr('deptName')} aria-invalid={!!fe.deptName} placeholder="ฝ่ายใหม่ เช่น {dept} ชื่อฝ่าย" />
        {#if fe.deptName}<span class="ferr">{fe.deptName}</span>{/if}
      </label>
    {/if}

    <label class="fld"><span class="fl">ชื่อเอกสาร <em>*</em></span>
      <input bind:this={el.name} bind:value={name} on:input={clr('name')} aria-invalid={!!fe.name} placeholder="เช่น องค์ความรู้ขององค์กร" />
      {#if fe.name}<span class="ferr">{fe.name}</span>{/if}
    </label>

    <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : `ข้อมูลเพิ่มเติม (ฉบับ ${rev || revHint} · บังคับใช้ ${eff || today} · หมายเหตุ)`}</button>
    {#if more}
      <div class="fgrid">
        <label class="fld"><span class="fl">ฉบับ</span><input bind:value={rev} placeholder={revHint} /></label>
        <label class="fld"><span class="fl">วันที่บังคับใช้ (วว/ดด/พ.ศ.)</span><input bind:value={eff} placeholder={today} /></label>
      </div>
      <label class="fld"><span class="fl">หมายเหตุ</span><input bind:value={note} placeholder="เช่น นำเข้าจากเอกสารกระดาษที่อนุมัติแล้ว" /></label>
    {/if}

    <section class="rn-sign">
      <div class="rn-signer"><Icon name="pen-line" size={15} /> ผู้อนุมัติ: <b>{me?.name || '—'}</b>{#if me?.position}<span class="fh"> · {me.position}</span>{/if}</div>
      <label class="fld"><span class="fl">PIN ยืนยันการลงนาม <em>*</em></span>
        <input bind:this={el.pin} bind:value={pin} on:input={clr('pin')} aria-invalid={!!fe.pin} type="password" maxlength="6" inputmode="numeric" autocomplete="current-password" placeholder="PIN 6 หลัก" />
        {#if fe.pin}<span class="ferr">{fe.pin}</span>{/if}
      </label>
      <label class="rn-chk">
        <input bind:this={el.chk} type="checkbox" bind:checked={chk} on:change={clr('chk')} />
        <span>ข้าพเจ้าตรวจและอนุมัติเอกสารนี้แล้ว ให้ขึ้นทะเบียนและมีผลบังคับใช้ทันที</span>
      </label>
      {#if fe.chk}<span class="ferr">{fe.chk}</span>{/if}
    </section>

    {#if err}<div class="merr">{err}</div>{/if}
  </div>

  <footer class="dp-f">
    <button class="btn-sec" on:click={() => dispatch('cancel')}>ยกเลิก</button>
    <button class="btn-pri" disabled={busy} on:click={save}>{#if busy}กำลังบันทึก…{:else}<Icon name="save" size={16} /> ขึ้นทะเบียน{/if}</button>
  </footer>
</aside>

<style>
  .rn-hint { margin: 0; padding: 10px 12px; border-radius: 10px; background: var(--canvas); }
  .rn-file { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 52px; padding: 10px 14px; border: 1.5px dashed var(--line); border-radius: 10px; background: #fff; font: inherit; font-size: 14px; color: var(--brand); text-align: left; cursor: pointer; }
  .rn-file:hover, .rn-file:focus { border-color: var(--brand-600); outline: none; }
  .rn-file span:first-of-type { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .rn-file.has { border-style: solid; color: var(--ink); background: #F8FAFC; }
  .rn-file.bad { border-color: var(--danger); }
  .rn-chg { font-size: 12.5px; color: var(--brand); flex-shrink: 0; }
  .rn-sign { display: flex; flex-direction: column; gap: 10px; padding: 14px; border: 1px solid var(--line); border-radius: 12px; }
  .rn-signer { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; font-size: 14px; color: var(--ink); }
  .rn-chk { display: flex; gap: 8px; align-items: flex-start; font-size: 13.5px; color: var(--ink); line-height: 1.5; cursor: pointer; }
  .rn-chk input { margin-top: 3px; width: 17px; height: 17px; flex-shrink: 0; }
</style>
