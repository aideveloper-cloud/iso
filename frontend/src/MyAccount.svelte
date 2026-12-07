<script>
  // บัญชีของฉัน: ชื่อ-นามสกุล + ลายเซ็นประจำตัว + เปลี่ยน PIN
  import { createEventDispatcher, onMount } from 'svelte'
  import { api } from './lib/api.js'
  import SignaturePad from './SignaturePad.svelte'

  export let me = null
  /** เปิดมาเพื่อตั้งลายเซ็นโดยตรง (เช่น ตอนอนุมัติแต่ยังไม่มีลายเซ็น) */
  export let focusSign = false

  const dispatch = createEventDispatcher()
  let current = '', editing = focusSign, removing = false, drawn = '', pin = '', err = '', msg = '', busy = false
  let pinOld = '', pinNew = '', pinNew2 = '', pinErr = '', pinMsg = ''
  let nameNew = me?.name || '', namePin = '', nameErr = '', nameMsg = '', nameBusy = false

  async function changeName() {
    nameErr = ''; nameMsg = ''
    if (nameNew.trim().length < 2) { nameErr = 'กรุณากรอกชื่อ-นามสกุล'; return }
    if (nameNew.trim() === me?.name) { nameErr = 'ชื่อใหม่เหมือนชื่อเดิม'; return }
    if (!/^\d{6}$/.test(namePin.trim())) { nameErr = 'กรอก PIN 6 หลักเพื่อยืนยัน'; return }
    nameBusy = true
    const { ok, body } = await api.changeName(nameNew.trim(), namePin.trim())
    nameBusy = false
    if (!ok) { nameErr = body.error || 'เปลี่ยนชื่อไม่ได้'; return }
    namePin = ''; nameNew = body.name
    nameMsg = 'เปลี่ยนชื่อแล้ว — ใช้กับเอกสารที่ลงนามต่อจากนี้ (ประวัติเดิมยังเป็นชื่อตอนที่ลงนาม)'
    dispatch('renamed', { name: body.name })
  }

  onMount(async () => {
    const { ok, body } = await api.signatureGet()
    if (ok) { current = body.image || ''; if (!current) editing = true }
  })

  async function saveSig(remove = false) {
    err = ''; msg = ''
    if (!remove && !drawn) { err = 'กรุณาเซ็นชื่อหรืออัปโหลดรูปก่อน'; return }
    if (!/^\d{6}$/.test(pin.trim())) { err = 'กรอก PIN 6 หลักเพื่อยืนยัน'; return }
    busy = true
    const { ok, body } = await api.signatureSave(remove ? '' : drawn, pin.trim())
    busy = false
    if (!ok) { err = body.error || 'บันทึกไม่ได้'; return }
    current = body.image || ''
    editing = !current; removing = false
    drawn = ''; pin = ''
    msg = remove ? 'ลบลายเซ็นแล้ว' : 'บันทึกลายเซ็นแล้ว — จะใช้กับเอกสารที่คุณลงนามต่อจากนี้'
    dispatch('signature', { has: !!current })
  }

  async function changePin() {
    pinErr = ''; pinMsg = ''
    if (!/^\d{6}$/.test(pinNew)) { pinErr = 'PIN ใหม่ต้องเป็นตัวเลข 6 หลัก'; return }
    if (pinNew !== pinNew2) { pinErr = 'PIN ใหม่สองช่องไม่ตรงกัน'; return }
    const { ok, body } = await api.changePin(pinOld, pinNew)
    if (!ok) { pinErr = body.error || 'เปลี่ยนไม่ได้'; return }
    pinMsg = 'เปลี่ยน PIN แล้ว กรุณาเข้าสู่ระบบใหม่'
    setTimeout(() => dispatch('relogin'), 1200)
  }
</script>

<svelte:window on:keydown={(e) => e.key === 'Escape' && dispatch('close')} />
<div class="sgbg" on:mousedown|self={() => dispatch('close')}>
  <div class="sgbox wide">
    <h3>บัญชีของฉัน</h3>
    <div class="sgs">{me?.name} ({me?.empCode}){#if me?.position} · {me.position}{/if}</div>

    <div class="sg-sec">ชื่อ-นามสกุล</div>
    <div class="flex flex-wrap items-end gap-2">
      <div class="sgf !m-0 grow"><label for="ma-name">ชื่อที่แสดงในระบบ</label><input id="ma-name" bind:value={nameNew} maxlength="100" placeholder="เช่น นางสาว ทัศนีย์ ปานทอง" /></div>
      <div class="sgf !m-0"><label for="ma-npin">PIN ยืนยัน</label><input id="ma-npin" bind:value={namePin} type="password" maxlength="6" inputmode="numeric" placeholder="PIN 6 หลัก" class="!w-[140px]" on:keydown={(e) => e.key === 'Enter' && changeName()} /></div>
      <button class="mbtn gh" disabled={nameBusy} on:click={changeName}>เปลี่ยนชื่อ</button>
    </div>
    {#if nameErr}<div class="merr mt-2">{nameErr}</div>{/if}
    {#if nameMsg}<div class="okmsg mt-2">{nameMsg}</div>{/if}

    <div class="sg-sec mt-5">ลายเซ็นของฉัน</div>
    <p class="note mt-0">ใช้วางในช่องลงนามของแบบฟอร์มที่คุณส่งหรืออนุมัติ — ทุกครั้งที่ลงนามต้องยืนยันด้วย PIN</p>
    {#if current && !editing}
      <div class="sig-cur"><img src={current} alt="ลายเซ็นปัจจุบัน" /></div>
      {#if !removing}
        <div class="flex gap-2 mt-2">
          <button class="mbtn gh" on:click={() => { editing = true; msg = ''; err = '' }}>เปลี่ยนลายเซ็น</button>
          <button class="mbtn gh" on:click={() => { removing = true; msg = ''; err = '' }}>ลบลายเซ็น</button>
        </div>
      {/if}
    {:else}
      <SignaturePad bind:value={drawn} />
    {/if}
    {#if editing || removing}
      <div class="flex flex-wrap items-end gap-2 mt-3">
        <div class="sgf !m-0"><label>PIN ยืนยัน</label><input bind:value={pin} type="password" maxlength="6" inputmode="numeric" placeholder="PIN 6 หลัก" class="!w-[140px]" on:keydown={(e) => e.key === 'Enter' && saveSig(removing)} /></div>
        {#if editing}<button class="mbtn accent" disabled={busy} on:click={() => saveSig(false)}>บันทึกลายเซ็น</button>{/if}
        {#if removing}<button class="mbtn danger" disabled={busy} on:click={() => saveSig(true)}>ยืนยันลบลายเซ็น</button>{/if}
        {#if current}<button class="mbtn gh" on:click={() => { editing = false; removing = false; drawn = ''; pin = ''; err = '' }}>ยกเลิก</button>{/if}
      </div>
    {/if}
    {#if err}<div class="merr mt-2">{err}</div>{/if}
    {#if msg}<div class="okmsg mt-2">{msg}</div>{/if}

    <div class="sg-sec mt-5">เปลี่ยน PIN</div>
    <div class="grid gap-2 sm:grid-cols-3">
      <div class="sgf !m-0"><label>PIN เดิม</label><input type="password" maxlength="6" inputmode="numeric" bind:value={pinOld} /></div>
      <div class="sgf !m-0"><label>PIN ใหม่</label><input type="password" maxlength="6" inputmode="numeric" bind:value={pinNew} /></div>
      <div class="sgf !m-0"><label>PIN ใหม่อีกครั้ง</label><input type="password" maxlength="6" inputmode="numeric" bind:value={pinNew2} /></div>
    </div>
    <div class="flex items-center gap-2 mt-2">
      <button class="mbtn gh" on:click={changePin}>เปลี่ยน PIN</button>
      {#if pinErr}<span class="text-danger text-[12.5px]">{pinErr}</span>{/if}
      {#if pinMsg}<span class="text-[12.5px]">{pinMsg}</span>{/if}
    </div>

    <div class="sgact"><button class="mbtn gh" on:click={() => dispatch('close')}>ปิด</button></div>
  </div>
</div>

<style>
  .sig-cur { border: 1px solid #e3e8f0; border-radius: 10px; background: #fff; padding: 10px; display: flex; justify-content: center; }
  .okmsg { color: #1f7a3d; background: #e8f6ec; border: 1px solid #bfe3c9; border-radius: 8px; padding: 8px 12px; font-size: 13px; }
  .sig-cur img { max-height: 90px; max-width: 100%; }
</style>
