<script>
  // หน้าต่างลงนามแบบเดียวทั้งระบบ: เห็นรูปลายเซ็นให้เลือก → (PIN) → ลงนาม
  //   ผู้ดูแล/ผู้อนุมัติ: เลือกลายเซ็นของใครก็ได้ในระบบ · ผู้ใช้ทั่วไป: เห็นเฉพาะของตนเอง
  //   onConfirm({ signAs, pin, comment, image, name }) → คืนข้อความผิดพลาด หรือ '' เมื่อสำเร็จ
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTNAME } from './lib/const.js'
  import Icon from './Icon.svelte'
  import SignaturePad from './SignaturePad.svelte'
  export let title = 'ลงนาม'
  export let subtitle = ''
  export let slotLabel = '' // ช่องที่จะลง เช่น "ผู้อนุมัติ"
  export let confirmLabel = 'ลงนาม'
  export let pinAlways = false // ลงนามผ่านขั้น: ต้อง PIN เสมอ
  export let withComment = false
  export let allowDraw = false // เซ็นสดบนจอได้ (ตารางผู้เข้าอบรม)
  export let preferCode = ''
  export let allowNoImage = false // ยังไม่มีลายเซ็นก็ลงนามได้ (พิมพ์เฉพาะชื่อ)
  export let onConfirm = async () => ''
  export let withPending = false // แสดงลายเซ็นของคนที่ยังไม่มีบัญชีด้วย (ใส่ในตัวแก้ไขเอกสาร)
  const dispatch = createEventDispatcher()

  let info = null, sel = '', q = '', pin = '', comment = '', err = '', busy = false
  let drawing = false, canvas, drawn = ''
  // อัปโหลดลายเซ็นให้คนที่ยังไม่มี (ผู้ดูแล/ผู้อนุมัติ)
  let uploading = false, upWho = '', upName = '', upImg = '', okMsg = ''
  async function load() {
    try { info = await api.signatures() } catch (e) { info = { canPickOthers: false, people: [] } }
  }
  onMount(async () => {
    await load()
    const mine = info.people.find((p) => p.mine)
    sel = preferCode && info.people.some((p) => p.code === preferCode) ? preferCode : mine ? mine.code : ''
  })
  $: people = [...(info?.people || []), ...(withPending ? info?.pending || [] : [])]
  $: mine = people.find((p) => p.mine)
  $: needle = q.trim().toLowerCase()
  $: shown = people.filter((p) => !needle || p.name.toLowerCase().includes(needle) || (p.position || '').toLowerCase().includes(needle) || p.code.includes(needle))
  $: cur = people.find((p) => p.code === sel)
  $: other = !!cur && !cur.mine
  $: showPin = pinAlways || other
  $: noImg = allowNoImage && !mine && !sel && !drawing
  $: canGo = drawing || !!cur || noImg

  function startDraw() {
    drawing = true; sel = ''; drawn = ''
    setTimeout(() => {
      if (!canvas) return
      const ctx = canvas.getContext('2d')
      ctx.lineWidth = 2.4; ctx.lineCap = 'round'; ctx.strokeStyle = '#14286e'
      let on = false
      const pos = (e) => { const r = canvas.getBoundingClientRect(); return [(e.clientX - r.left) * canvas.width / r.width, (e.clientY - r.top) * canvas.height / r.height] }
      canvas.onpointerdown = (e) => { on = true; canvas.setPointerCapture(e.pointerId); ctx.beginPath(); ctx.moveTo(...pos(e)) }
      canvas.onpointermove = (e) => { if (!on) return; ctx.lineTo(...pos(e)); ctx.stroke(); drawn = 'x' }
      canvas.onpointerup = () => { on = false }
    }, 30)
  }
  function clearDraw() { const ctx = canvas?.getContext('2d'); ctx?.clearRect(0, 0, canvas.width, canvas.height); drawn = '' }
  function pick(code) { drawing = false; uploading = false; sel = code; err = ''; okMsg = '' }
  function startUpload() { uploading = true; drawing = false; err = ''; okMsg = ''; upImg = ''; upName = ''; upWho = info?.noSignature?.[0]?.code || '__new' }

  async function doUpload() {
    err = ''
    const isNew = upWho === '__new'
    if (isNew && upName.trim().length < 2) { err = 'พิมพ์ชื่อ-นามสกุลของเจ้าของลายเซ็น'; return }
    if (!upImg) { err = 'อัปโหลดรูปหรือเซ็นในกรอบก่อน'; return }
    if (!/^\d{6}$/.test(pin.trim())) { err = 'กรอก PIN 6 หลักของคุณเพื่อยืนยัน'; return }
    busy = true
    const { ok, body } = await api.signatureUpload(isNew ? { name: upName.trim(), image: upImg, pin: pin.trim() } : { empCode: upWho, image: upImg, pin: pin.trim() })
    busy = false
    if (!ok) { err = body.error || 'บันทึกลายเซ็นไม่ได้'; return }
    await load()
    uploading = false; upImg = ''
    const hit = people.find((p) => p.code === body.code) || people.find((p) => p.name === body.name)
    if (hit) sel = hit.code
    okMsg = `บันทึกลายเซ็นของ ${body.name} แล้ว` + (body.pending ? (withPending ? ' (ยังไม่มีบัญชี — ใช้ในตัวแก้ไขเอกสารได้)' : ' (ยังไม่มีบัญชี — เลือกใช้ได้ในตัวแก้ไขเอกสาร)') : '')
  }

  async function removePending() {
    err = ''
    if (!/^\d{6}$/.test(pin.trim())) { err = 'กรอก PIN 6 หลักของคุณก่อนลบ'; return }
    if (!confirm(`ลบลายเซ็นของ ${cur.name} ออกจากระบบ?`)) return
    busy = true
    const { ok, body } = await api.signaturePendingDelete(cur.code, pin.trim())
    busy = false
    if (!ok) { err = body.error || 'ลบไม่ได้'; return }
    okMsg = `ลบลายเซ็นของ ${cur.name} แล้ว`; sel = mine ? mine.code : ''
    await load()
  }

  async function go() {
    err = ''
    if (uploading) return doUpload()
    if (drawing) {
      if (!drawn) { err = 'เซ็นชื่อในกรอบก่อน'; return }
      busy = true
      const e = await onConfirm({ signAs: '', pin: '', comment, image: canvas.toDataURL('image/png'), name: '', drawn: true })
      busy = false
      if (e) err = e
      return
    }
    if (!cur && !noImg) { err = 'เลือกลายเซ็นก่อน'; return }
    if (showPin && !/^\d{6}$/.test(pin.trim())) { err = 'กรอก PIN 6 หลักของคุณ'; return }
    busy = true
    const e = await onConfirm(cur ? { signAs: cur.mine ? '' : cur.code, pin: pin.trim(), comment, image: cur.image, name: cur.name, code: cur.code } : { signAs: '', pin: pin.trim(), comment, image: '', name: '' })
    busy = false
    if (e) err = e
  }
</script>

<svelte:window on:keydown={(e) => e.key === 'Escape' && !busy && dispatch('close')} />
<div class="sgbg" role="presentation" on:mousedown|self={() => !busy && dispatch('close')}>
  <div class="sgbox spad" role="dialog" aria-label={title}>
    <header class="sp-h">
      <div class="min-w-0">
        <h3>{title}</h3>
        {#if subtitle}<div class="sgs">{subtitle}</div>{/if}
      </div>
      <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('close')}><Icon name="x" size={18} /></button>
    </header>

    {#if !info}
      <div class="loadwrap !py-8"><span class="spin"></span></div>
    {:else}
      <div class="sp-l">{slotLabel ? `เลือกลายเซ็นสำหรับช่อง “${slotLabel}”` : 'เลือกลายเซ็น'}</div>
      {#if info.canPickOthers && people.length > 6}
        <label class="lsearch sp-q"><Icon name="search" size={15} /><input bind:value={q} placeholder="ค้นหาชื่อ ตำแหน่ง หรือรหัส" aria-label="ค้นหาลายเซ็น" /></label>
      {/if}
      <div class="sp-grid" role="radiogroup" aria-label="ลายเซ็น">
        {#if !mine && !needle}
          <button class="sp-card none" class:on={noImg} on:click={() => { sel = ''; drawing = false }}><span class="sp-img"><Icon name="pen-line" size={22} /></span><b>ลายเซ็นของคุณ</b><small>{allowNoImage ? 'ยังไม่ได้ตั้ง — จะพิมพ์เฉพาะชื่อ' : 'ยังไม่ได้ตั้งลายเซ็น'}</small></button>
        {/if}
        {#each shown as p (p.code)}
          <button class="sp-card" class:on={sel === p.code && !drawing && !uploading} role="radio" aria-checked={sel === p.code && !drawing && !uploading} on:click={() => pick(p.code)}>
            <span class="sp-img"><img src={p.image} alt="ลายเซ็น {p.name}" /></span>
            <b>{p.mine ? 'ของฉัน' : p.name}</b>
            <small>{p.mine ? p.name : p.pending ? 'ยังไม่มีบัญชีผู้ใช้' : [p.position, DEPTNAME[p.dept] || p.dept].filter(Boolean).join(' · ')}</small>
            {#if sel === p.code && !drawing && !uploading}<span class="sp-tick"><Icon name="check" size={14} /></span>{/if}
          </button>
        {/each}
        {#if info.canUpload && !needle}
          <button class="sp-card up" class:on={uploading} on:click={startUpload}>
            <span class="sp-img"><Icon name="upload" size={22} /></span><b>อัปโหลดลายเซ็น</b><small>ให้คนที่ยังไม่มีในระบบ</small>
          </button>
        {/if}
        {#if allowDraw}
          <button class="sp-card draw" class:on={drawing} on:click={startDraw}>
            <span class="sp-img"><Icon name="pen-line" size={24} /></span><b>เซ็นสดบนจอ</b><small>ใช้นิ้วหรือเมาส์เซ็น</small>
          </button>
        {/if}
      </div>
      {#if !mine}<div class="sp-note">ยังไม่มีลายเซ็นของคุณในระบบ · <button class="link" on:click={() => dispatch('setup')}>ตั้งลายเซ็นตอนนี้</button></div>{/if}
      {#if needle && !shown.length}<div class="sp-note">ไม่พบชื่อที่ค้นหา</div>{/if}

      {#if uploading}
        <div class="sp-up">
          <div class="sgf !mt-0"><label for="sp-who">ลายเซ็นของ</label>
            <select id="sp-who" bind:value={upWho}>
              {#each info.noSignature || [] as e (e.code)}<option value={e.code}>{e.name} ({e.code})</option>{/each}
              <option value="__new">คนที่ยังไม่มีบัญชีผู้ใช้ — พิมพ์ชื่อ</option>
            </select></div>
          {#if upWho === '__new'}
            <div class="sgf"><label for="sp-name">ชื่อ-นามสกุล</label><input id="sp-name" bind:value={upName} maxlength="100" placeholder="เช่น นาย จักรี ใจดี" /></div>
          {/if}
          <SignaturePad bind:value={upImg} />
          <div class="sp-note">ใช้รูปที่เจ้าของเซ็นเอง (พื้นขาวจะถูกทำให้โปร่งใส) · บันทึกด้วย PIN ของคุณ ระบบบันทึกว่าคุณเป็นผู้อัปโหลด{#if upWho === '__new'} · เมื่อสร้างบัญชีให้คนนี้ภายหลัง ลายเซ็นจะผูกกับบัญชีอัตโนมัติ{/if}</div>
        </div>
      {/if}

      {#if drawing}
        <div class="sp-draw">
          <canvas bind:this={canvas} width="560" height="180" aria-label="กรอบเซ็นชื่อ"></canvas>
          <button class="link-danger" on:click={clearDraw}>ล้าง</button>
        </div>
      {/if}

      {#if other && !uploading}
        <div class="sp-warn"><Icon name="alert-triangle" size={15} /> <span class="grow">ใช้ลายเซ็นของ <b>{cur.name}</b> — ใส่ PIN ของคุณเพื่อยืนยัน ระบบจะบันทึกว่าคุณเป็นผู้ใส่</span>
          {#if cur.pending && info.canRemovePending}<button class="link-danger" disabled={busy} on:click={removePending}>ลบลายเซ็นนี้</button>{/if}</div>
      {/if}
      {#if withComment}
        <div class="sgf"><label for="sp-c">ความเห็น (ถ้ามี)</label><input id="sp-c" bind:value={comment} /></div>
      {/if}
      {#if (showPin || uploading) && !drawing}
        <div class="sgf"><label for="sp-pin">PIN ของคุณ <em>*</em></label>
          <input id="sp-pin" bind:value={pin} type="password" maxlength="6" inputmode="numeric" autocomplete="current-password" placeholder="PIN 6 หลัก" on:keydown={(e) => e.key === 'Enter' && go()} /></div>
      {/if}
      {#if err}<div class="merr" role="alert">{err}</div>{/if}
      {#if okMsg}<div class="okmsg mt-2" role="status">{okMsg}</div>{/if}
    {/if}

    <div class="sgact">
      <button class="btn-sec" disabled={busy} on:click={() => dispatch('close')}>ยกเลิก</button>
      <button class="btn-pri" disabled={busy || !info || (!canGo && !uploading)} on:click={go}><Icon name={uploading ? 'upload' : 'pen-line'} size={15} /> {uploading ? (busy ? 'กำลังบันทึก…' : 'บันทึกลายเซ็น') : busy ? 'กำลังลงนาม…' : confirmLabel}</button>
    </div>
  </div>
</div>

<style>
  .spad { max-width: 620px; width: 100%; max-height: calc(100vh - 40px); overflow: auto; }
  .sp-h { display: flex; align-items: flex-start; gap: 10px; justify-content: space-between; }
  .sp-h h3 { margin: 0; }
  .sp-l { font-size: 13.5px; font-weight: 600; margin: 12px 0 8px; }
  .sp-q { margin-bottom: 10px; }
  .sp-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 10px; max-height: 340px; overflow: auto; padding: 2px; }
  .sp-card { position: relative; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 8px 10px 10px; border: 1.5px solid var(--line); border-radius: 10px; background: #fff; font: inherit; text-align: left; cursor: pointer; min-width: 0; }
  .sp-card:hover { border-color: #9DB0CF; }
  .sp-card.on { border-color: var(--side-bg, #0A2454); box-shadow: 0 0 0 3px rgba(10,36,84,.12); }
  .sp-card.none { background: #FAFBFC; border-style: dashed; }
  .link { color: var(--side-bg, #0A2454); text-decoration: underline; font: inherit; background: none; border: 0; padding: 0; cursor: pointer; }
  .sp-img { width: 100%; height: 64px; display: grid; place-items: center; background: #FAFBFC; border-radius: 6px; margin-bottom: 6px; color: var(--mut); }
  .sp-img img { max-width: 100%; max-height: 60px; object-fit: contain; }
  .sp-card b { font-size: 13.5px; font-weight: 600; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sp-card small { font-size: 12px; color: var(--mut); max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sp-tick { position: absolute; top: 6px; right: 6px; width: 22px; height: 22px; border-radius: 50%; background: var(--side-bg, #0A2454); color: #fff; display: grid; place-items: center; }
  .sp-card.draw .sp-img { border: 1px dashed var(--line); }
  .sp-draw { margin-top: 10px; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .sp-draw canvas { width: 100%; height: auto; aspect-ratio: 560 / 180; border: 1.5px dashed #9DB0CF; border-radius: 10px; background: #fff; touch-action: none; }
  .sp-warn { display: flex; gap: 8px; align-items: flex-start; margin-top: 12px; padding: 8px 10px; border-radius: 8px; background: #FFF8EB; border: 1px solid #F0D9A8; color: #7A4A00; font-size: 13px; }
  .sp-warn .link-danger { white-space: nowrap; }
  .sp-card.up { background: #FAFBFC; border-style: dashed; }
  .sp-up { margin-top: 12px; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: #FBFCFE; }
  .sp-up select, .sp-up input { width: 100%; }
  .sp-note { font-size: 13px; color: var(--mut); margin-top: 6px; }
  @media (max-width: 560px) { .sp-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
