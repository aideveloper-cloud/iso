<script>
  // ขึ้นทะเบียนเครื่องมือวัดใหม่ — แผงขวา (ช่องบังคับก่อน ช่องเสริมพับไว้)
  import { createEventDispatcher, onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let me = null
  export let METHOD = {}
  export let addMonths = () => ''
  export let today = () => ''
  const dispatch = createEventDispatcher()

  const myCode = me?.empCode || me?.code || ''
  let f = {
    name: '', assetNo: '', serialNo: '', maker: '', location: '', dept: me?.dept || '', ownerCode: myCode, ownerName: me?.name || '',
    rangeText: '', accuracy: '', acceptance: '', calMethod: 'external', intervalMonths: 12, nextDue: '',
    initialCalDate: '', initialCertRef: '', initialProvider: '',
  }
  let hasCal = false, more = false, saving = false, formErr = ''
  let fe = {} // ข้อความผิดพลาดรายช่อง
  let nameEl, rangeEl, locEl, ownerEl, intEl, calDateEl
  onMount(() => nameEl?.focus())

  // ---- เลือกผู้รับผิดชอบ ----
  let people = [], pq = f.ownerName
  async function findPeople() {
    if (!pq.trim()) { people = []; return }
    try { people = (await api.employees(pq.trim())).slice(0, 8) } catch (x) { people = [] }
  }
  function pickPerson(p) { f.ownerCode = p.empCode; f.ownerName = p.nameTh; pq = p.nameTh; people = []; fe.owner = '' }
  function clearOwnerIfTyped() { if (pq !== f.ownerName) { f.ownerCode = ''; f.ownerName = '' } fe.owner = ''; findPeople() }

  $: autoNext = hasCal && f.initialCalDate ? addMonths(f.initialCalDate, f.intervalMonths) : ''

  async function save() {
    fe = {}
    if (!f.name.trim()) fe.name = 'กรุณาระบุชื่อเครื่องมือ'
    if (!f.rangeText.trim() && !f.accuracy.trim()) fe.range = 'ระบุช่วงวัด หรือความแม่นยำ (ข้อมูลเพิ่มเติม) อย่างน้อยหนึ่งช่อง'
    if (!f.location.trim() && !f.dept) fe.loc = 'ระบุสถานที่ใช้งาน หรือแผนก อย่างน้อยหนึ่งช่อง'
    if (!f.ownerCode) fe.owner = 'เลือกผู้รับผิดชอบจากรายชื่อพนักงาน'
    const n = Number(f.intervalMonths)
    if (!(n >= 1 && n <= 60)) fe.int = 'รอบสอบเทียบต้องอยู่ระหว่าง 1–60 เดือน'
    if (hasCal) {
      if (!f.initialCalDate) fe.calDate = 'ระบุวันที่สอบเทียบครั้งล่าสุด'
      else if (f.initialCalDate > today()) fe.calDate = 'วันที่ต้องไม่เกินวันนี้'
    }
    const first = [['name', nameEl], ['range', rangeEl], ['loc', locEl], ['owner', ownerEl], ['int', intEl], ['calDate', calDateEl]].find(([k]) => fe[k])
    if (first) { fe = fe; first[1]?.focus(); return }
    saving = true; formErr = ''
    const keys = ['name', 'assetNo', 'serialNo', 'maker', 'location', 'dept', 'ownerCode', 'rangeText', 'accuracy', 'acceptance', 'calMethod', 'intervalMonths']
    const payload = Object.fromEntries(keys.map((k) => [k, k === 'intervalMonths' ? Number(f[k]) : f[k]]))
    Object.assign(payload, hasCal
      ? { nextDue: f.nextDue, initialCalDate: f.initialCalDate, initialCertRef: f.initialCertRef, initialProvider: f.initialProvider }
      : { nextDue: '', initialCalDate: '', initialCertRef: '', initialProvider: '' })
    const r = await api.equipmentCreate(payload)
    saving = false
    if (!r.ok) { formErr = r.body.error || 'ขึ้นทะเบียนไม่สำเร็จ'; return }
    dispatch('created', r.body.equipment)
  }
</script>

<aside class="dpanel" aria-label="ขึ้นทะเบียนเครื่องมือวัด">
  <header class="dp-h">
    <div class="min-w-0 flex-1"><h2>ขึ้นทะเบียนเครื่องมือวัด</h2><p>รหัส EQ-xxx ออกให้อัตโนมัติ · ผู้บันทึก: {me?.name || ''}</p></div>
    <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('close')}><Icon name="x" size={18} /></button>
  </header>
  <div class="dp-body">
    <label class="fld"><span class="fl">ชื่อเครื่องมือ <em>*</em></span>
      <input bind:this={nameEl} bind:value={f.name} on:input={() => (fe.name = '')} aria-invalid={!!fe.name} placeholder="เช่น เวอร์เนียร์คาลิปเปอร์ ดิจิทัล 150 มม." />
      {#if fe.name}<span class="ferr">{fe.name}</span>{/if}</label>
    <label class="fld"><span class="fl">ช่วงวัด <em>*</em></span>
      <input bind:this={rangeEl} bind:value={f.rangeText} on:input={() => (fe.range = '')} aria-invalid={!!fe.range} placeholder="เช่น 0–150 มม." />
      {#if fe.range}<span class="ferr">{fe.range}</span>{/if}</label>
    <div class="fgrid">
      <label class="fld"><span class="fl">สถานที่ใช้งาน <em>*</em></span>
        <input bind:this={locEl} bind:value={f.location} on:input={() => (fe.loc = '')} aria-invalid={!!fe.loc} placeholder="เช่น ห้อง QC, ไลน์ผลิต 2" /></label>
      <label class="fld"><span class="fl">แผนก</span>
        <select bind:value={f.dept} on:change={() => (fe.loc = '')}><option value="">— ไม่ระบุ —</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
    </div>
    {#if fe.loc}<span class="ferr -mt-2">{fe.loc}</span>{/if}
    <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบ <em>*</em></span>
      <input bind:this={ownerEl} bind:value={pq} on:input={clearOwnerIfTyped} aria-invalid={!!fe.owner} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
      {#if f.ownerCode}<span class="fh">เลือก: {f.ownerName} ({f.ownerCode})</span>{/if}
      {#if fe.owner}<span class="ferr">{fe.owner}</span>{/if}
      {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
    </div>
    <label class="fld"><span class="fl">สอบเทียบทุก (เดือน) <em>*</em></span>
      <input bind:this={intEl} type="number" min="1" max="60" bind:value={f.intervalMonths} on:input={() => (fe.int = '')} aria-invalid={!!fe.int} />
      {#if fe.int}<span class="ferr">{fe.int}</span>{/if}</label>

    <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (เลขทะเบียน S/N ยี่ห้อ ความแม่นยำ เกณฑ์ยอมรับ วิธี)'}</button>
    {#if more}
      <div class="fgrid">
        <label class="fld"><span class="fl">เลขทะเบียนเดิม / ป้าย</span><input bind:value={f.assetNo} /></label>
        <label class="fld"><span class="fl">Serial No.</span><input bind:value={f.serialNo} /></label>
        <label class="fld"><span class="fl">ยี่ห้อ / รุ่น</span><input bind:value={f.maker} /></label>
        <label class="fld"><span class="fl">ความแม่นยำ / ความละเอียด</span><input bind:value={f.accuracy} on:input={() => (fe.range = '')} placeholder="เช่น 0.02 มม." /></label>
      </div>
      <label class="fld"><span class="fl">เกณฑ์ยอมรับผลสอบเทียบ</span><input bind:value={f.acceptance} placeholder="เช่น คลาดเคลื่อนไม่เกิน ±0.03 มม. ทุกจุด" /></label>
      <label class="fld"><span class="fl">วิธีสอบเทียบ</span><select bind:value={f.calMethod}>{#each Object.entries(METHOD) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
    {/if}

    <div class="cn-cal">
      <span class="fl">เครื่องนี้เคยสอบเทียบแล้วหรือยัง?</span>
      <div class="seg w-full">
        <button class:on={!hasCal} on:click={() => (hasCal = false)}>ยังไม่เคย</button>
        <button class:on={hasCal} on:click={() => (hasCal = true)}>เคยแล้ว มีใบรับรอง</button>
      </div>
      {#if !hasCal}
        <span class="fh">ระบบจะตั้งเป็น “หยุดใช้งาน” จนกว่าจะบันทึกผลสอบเทียบผ่าน</span>
      {:else}
        <div class="fgrid">
          <label class="fld"><span class="fl">วันที่สอบเทียบล่าสุด <em>*</em></span>
            <input bind:this={calDateEl} type="date" max={today()} bind:value={f.initialCalDate} on:input={() => (fe.calDate = '')} aria-invalid={!!fe.calDate} />
            {#if fe.calDate}<span class="ferr">{fe.calDate}</span>{/if}</label>
          <label class="fld"><span class="fl">ครบกำหนดครั้งถัดไป</span>
            <input type="date" bind:value={f.nextDue} min={f.initialCalDate || undefined} />
            {#if autoNext && !f.nextDue}<span class="fh">ว่าง = {autoNext} (ทุก {f.intervalMonths} เดือน)</span>{/if}</label>
          <label class="fld"><span class="fl">เลขที่ใบรับรอง</span><input bind:value={f.initialCertRef} placeholder="เช่น CERT-2026-0412" /></label>
          <label class="fld"><span class="fl">ผู้สอบเทียบ</span><input bind:value={f.initialProvider} placeholder="ห้องปฏิบัติการ" /></label>
        </div>
      {/if}
    </div>
    {#if formErr}<div class="merr">{formErr}</div>{/if}
  </div>
  <footer class="dp-f">
    <button class="btn-sec" on:click={() => dispatch('close')}>ยกเลิก</button>
    <button class="btn-pri" disabled={saving} on:click={save}>{saving ? 'กำลังบันทึก…' : 'ขึ้นทะเบียน'}</button>
  </footer>
</aside>

<style>
  .cn-cal { display: flex; flex-direction: column; gap: 8px; padding: 12px; border: 1px solid var(--line); border-radius: 12px; background: #FAFBFD; }
</style>
