<script>
  // ขึ้นทะเบียนเอกสารใหม่เข้า Master List — เฉพาะผู้มีสิทธิ์อนุมัติ มีผลทันที
  import { createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { typeLabel } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let docs = []
  export let me = null
  const dispatch = createEventDispatcher()

  const now = new Date()
  const today = `${String(now.getDate()).padStart(2, '0')}/${String(now.getMonth() + 1).padStart(2, '0')}/${now.getFullYear() + 543}`
  let code = '', name = '', deptName = '', rev = '', eff = today, note = '', pin = ''
  let file = null, fileInput, chk = false, err = '', busy = false

  $: c = code.trim().toUpperCase()
  $: parts = c.split('-')
  $: codeOk = /^[A-Z]+(-[A-Z0-9]+)+$/.test(c)
  $: type = codeOk ? parts[0] : ''
  $: dept = codeOk ? parts[1] : ''
  $: knownDept = dept ? docs.find((d) => d.dept === dept)?.deptName || '' : ''
  $: exists = codeOk && docs.some((d) => d.code === c)
  $: isForm = type === 'FM'
  $: revHint = isForm ? 'Rev.00' : 'v1.0'

  // เลือกไฟล์แล้วเติมชื่อเอกสาร/รหัสจากชื่อไฟล์ให้ (ถ้ายังว่าง) เช่น "SD-HR-002 องค์ความรู้ขององค์กร.doc"
  function onPick(e) {
    const f = e.target.files?.[0]
    e.target.value = ''
    if (!f) return
    file = f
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

  async function save() {
    if (!codeOk) return (err = 'รหัสเอกสารไม่ถูกต้อง — ใช้รูปแบบเช่น SD-HR-002')
    if (exists) return (err = `มี ${c} ในทะเบียนอยู่แล้ว — ถ้าจะออกฉบับใหม่ให้เปิดเอกสารนั้นแล้วอัปโหลดฉบับใหม่`)
    if (!name.trim()) return (err = 'กรุณาระบุชื่อเอกสาร')
    if (!knownDept && !deptName.trim()) return (err = `ยังไม่มีฝ่าย ${dept} ในทะเบียน — กรุณาระบุชื่อฝ่าย`)
    if (!file) return (err = 'กรุณาเลือกไฟล์เอกสาร')
    if (!/^\d{6}$/.test(pin.trim())) return (err = 'กรุณากรอก PIN 6 หลักเพื่อยืนยันการลงนาม')
    if (!chk) return (err = 'กรุณาติ๊กยืนยันก่อนบันทึก')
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
</script>

<div class="sgbg" on:mousedown|self={() => dispatch('cancel')}>
  <div class="sgbox wide">
    <h3>ขึ้นทะเบียนเอกสารใหม่</h3>
    <div class="sgs">เอกสารเข้า Master List และมีผลบังคับใช้ทันที (คุณมีสิทธิ์อนุมัติ) · ถ้าเป็นเอกสารที่มีอยู่แล้วและจะออกฉบับใหม่ ให้เปิดเอกสารนั้นแล้วกดอัปโหลดฉบับใหม่แทน</div>

    <div class="sgf">
      <label>ไฟล์เอกสาร <em>*</em></label>
      <input bind:this={fileInput} type="file" class="hidden" on:change={onPick} />
      <button class="mbtn inline-flex items-center gap-1.5" on:click={() => fileInput.click()}>
        <Icon name="upload" size={14} /> {file ? file.name : 'เลือกไฟล์'}
      </button>
    </div>
    <div class="grid grid-cols-2 gap-3">
      <div class="sgf">
        <label>รหัสเอกสาร <em>*</em></label>
        <input bind:value={code} placeholder="เช่น SD-HR-002" autocomplete="off" />
      </div>
      <div class="sgf">
        <label>ประเภท / ฝ่าย</label>
        <input value={codeOk ? `${type} / ${knownDept || dept}` : '— จากรหัส —'} title={codeOk ? `${typeLabel(type)} · ${knownDept || dept}` : ''} disabled />
      </div>
    </div>
    {#if exists}<div class="merr">มี {c} ในทะเบียนอยู่แล้ว</div>{/if}
    {#if codeOk && !knownDept}
      <div class="sgf">
        <label>ชื่อฝ่าย {dept} <em>*</em></label>
        <input bind:value={deptName} placeholder="ฝ่ายใหม่ เช่น {dept} ชื่อฝ่าย" />
      </div>
    {/if}
    <div class="sgf">
      <label>ชื่อเอกสาร <em>*</em></label>
      <input bind:value={name} placeholder="เช่น องค์ความรู้ขององค์กร" />
    </div>
    <div class="grid grid-cols-2 gap-3">
      <div class="sgf"><label>ฉบับ</label><input bind:value={rev} placeholder={revHint} /></div>
      <div class="sgf"><label>วันที่บังคับใช้ (วว/ดด/พ.ศ.)</label><input bind:value={eff} placeholder={today} /></div>
    </div>
    <div class="sgf">
      <label>หมายเหตุ</label>
      <input bind:value={note} placeholder="เช่น นำเข้าจากเอกสารกระดาษที่อนุมัติแล้ว" />
    </div>

    <div class="sg-sec">ผู้อนุมัติ</div>
    <div class="sg-signer inline-flex items-center gap-1.5"><Icon name="pen-line" size={14} /> <b>{me?.name || '—'}</b>{#if me?.position} · {me.position}{/if}</div>
    <div class="sgf">
      <label>PIN ยืนยันการลงนาม <em>*</em></label>
      <input bind:value={pin} type="password" maxlength="6" inputmode="numeric" autocomplete="current-password" placeholder="PIN 6 หลัก" />
    </div>
    <label class="sgchk">
      <input type="checkbox" bind:checked={chk} />
      <span>ข้าพเจ้าตรวจและอนุมัติเอกสารนี้แล้ว ให้ขึ้นทะเบียนและมีผลบังคับใช้ทันที</span>
    </label>
    {#if err}<div class="merr">{err}</div>{/if}
    <div class="sgact">
      <button class="mbtn gh" on:click={() => dispatch('cancel')}>ยกเลิก</button>
      <button class="mbtn accent inline-flex items-center gap-1.5" disabled={busy} on:click={save}>
        {#if busy}กำลังบันทึก…{:else}<Icon name="save" size={14} /> ขึ้นทะเบียน{/if}
      </button>
    </div>
  </div>
</div>
