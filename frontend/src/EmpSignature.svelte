<script>
  // ผู้ดูแลตั้งลายเซ็นให้พนักงานจากรูปที่เซ็นส่งมา (ยืนยันด้วย PIN ของผู้ดูแล)
  import { createEventDispatcher, onMount } from 'svelte'
  import { api } from './lib/api.js'
  import SignaturePad from './SignaturePad.svelte'

  export let emp

  const dispatch = createEventDispatcher()
  let current = '', drawn = '', pin = '', err = '', busy = false, replacing = false

  onMount(async () => {
    const { ok, body } = await api.empSignatureGet(emp.empCode)
    if (ok) current = body.image || ''
    replacing = !current
  })

  async function save(remove = false) {
    err = ''
    if (!remove && !drawn) { err = 'อัปโหลดรูปหรือเซ็นในกรอบก่อน'; return }
    if (!/^\d{6}$/.test(pin.trim())) { err = 'กรอก PIN ของคุณ (ผู้ดูแล) 6 หลักเพื่อยืนยัน'; return }
    busy = true
    const { ok, body } = await api.empSignatureSave(emp.empCode, remove ? '' : drawn, pin.trim())
    busy = false
    if (!ok) { err = body.error || 'บันทึกไม่ได้'; return }
    dispatch('saved', { has: !remove })
  }
</script>

<div class="sgbg" on:mousedown|self={() => dispatch('close')}>
  <div class="sgbox wide">
    <h3>ลายเซ็นของพนักงาน</h3>
    <div class="sgs">{emp.nameTh} ({emp.empCode}){#if emp.position} · {emp.position}{/if}</div>
    <p class="note mt-0">ใช้รูปที่พนักงานเซ็นส่งมาเอง — รูปจะถูกวางในเอกสารเฉพาะตอนพนักงานคนนี้ลงนามด้วย PIN ของตนเอง · พนักงานเปลี่ยนเองได้ที่ “บัญชีของฉัน”</p>
    {#if current && !replacing}
      <div class="es-cur"><img src={current} alt="ลายเซ็นปัจจุบัน" /></div>
      <div class="flex gap-2 mt-2"><button class="mbtn gh" on:click={() => (replacing = true)}>เปลี่ยนรูป</button></div>
    {:else}
      <SignaturePad bind:value={drawn} />
      {#if drawn}<div class="note mt-2">ตัวอย่างที่จะบันทึก:</div><div class="es-cur"><img src={drawn} alt="ตัวอย่าง" /></div>{/if}
    {/if}
    <div class="flex flex-wrap items-end gap-2 mt-3">
      <div class="sgf !m-0"><label>PIN ของคุณ (ผู้ดูแล)</label><input bind:value={pin} type="password" maxlength="6" inputmode="numeric" class="!w-[150px]" /></div>
      {#if replacing}<button class="mbtn accent" disabled={busy} on:click={() => save(false)}>บันทึกลายเซ็น</button>{/if}
      {#if current}<button class="mbtn danger" disabled={busy} on:click={() => save(true)}>ลบลายเซ็น</button>{/if}
    </div>
    {#if err}<div class="merr mt-2">{err}</div>{/if}
    <div class="sgact"><button class="mbtn gh" on:click={() => dispatch('close')}>ปิด</button></div>
  </div>
</div>

<style>
  .es-cur { border: 1px solid #e3e8f0; border-radius: 10px; background: #fff; padding: 10px; display: flex; justify-content: center; }
  .es-cur img { max-height: 90px; max-width: 100%; }
</style>
