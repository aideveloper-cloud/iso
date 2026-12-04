<script>
  // คลังไฟล์ — ที่เก็บไฟล์ทั่วไป อัปโหลดแล้วเก็บทันที (ไม่มีฉบับ/ไม่ผ่านอนุมัติ)
  //   ตารางเดียว + แท็บตามชนิดไฟล์ + แผงขวา (ดูตัวอย่าง · เปลี่ยนชื่อ · นำออก)
  //   เพิ่มไฟล์: ปุ่มเดียว → แผงขวาที่ลากไฟล์มาวางหรือเลือกได้หลายไฟล์ · ไฟล์เนื้อหาเดียวกับที่มีอยู่ server ไม่เก็บซ้ำ (sha256)
  import { onMount } from 'svelte'
  import { api, storeFileUrl, storePdfUrl } from './lib/api.js'
  import { fmtKB, fileKind } from './lib/const.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DocBody from './DocBody.svelte'
  import Icon from './Icon.svelte'

  export let me = null

  const MAX = 40 * 1024 * 1024
  let items = [], loading = true, err = ''
  let tab = 'all', q = '', sortBy = 'name'
  let selId = null, adding = false

  $: canAdd = !!me && me.role !== 'viewer'
  $: isMgr = ['approver', 'admin'].includes(me?.role)
  $: canEdit = (f) => canAdd && (isMgr || f.addedCode === me?.empCode)

  onMount(load)
  async function load() {
    loading = true; err = ''
    try { items = (await api.store()).items || [] } catch (x) { err = 'โหลดรายการไม่สำเร็จ: ' + x.message }
    loading = false
  }

  // ---- แท็บตามชนิดไฟล์ (คลังไม่มีโฟลเดอร์ ใช้ชนิดไฟล์แทน) ----
  const groupOf = (f) => {
    const e = (f.ext || '').toLowerCase()
    if (e === 'pdf') return 'pdf'
    if (['doc', 'docx'].includes(e)) return 'word'
    if (['xls', 'xlsx'].includes(e)) return 'excel'
    if (['ppt', 'pptx'].includes(e)) return 'ppt'
    if (['jpg', 'jpeg', 'png'].includes(e)) return 'img'
    return 'other'
  }
  const GROUPS = [['pdf', 'PDF'], ['word', 'Word'], ['excel', 'Excel'], ['ppt', 'PowerPoint'], ['img', 'รูปภาพ'], ['other', 'อื่น ๆ']]
  $: needle = q.trim().toLowerCase()
  $: base = items.filter((f) => !needle || `${f.name} ${f.filename} ${f.addedBy}`.toLowerCase().includes(needle))
  $: TABS = [
    ['all', 'ทั้งหมด', () => true],
    ...GROUPS.filter(([k]) => items.some((f) => groupOf(f) === k)).map(([k, l]) => [k, l, (f) => groupOf(f) === k]),
    ...(canAdd ? [['mine', 'ที่ฉันเพิ่ม', (f) => f.addedCode === me?.empCode]] : []),
  ]
  $: tabFn = (TABS.find(([k]) => k === tab) || TABS[0])[2]
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  // server เรียงชื่อแบบคนอ่านให้แล้ว (FM-2 ก่อน FM-10)
  $: rows = sortBy === 'new' ? base.filter(tabFn).slice().sort((a, b) => (b.addedAt || '').localeCompare(a.addedAt || '')) : base.filter(tabFn)

  // ---- แผงรายละเอียด ----
  $: sel = selId != null ? items.find((f) => f.id === selId) || null : null
  let newName = '', nameErr = '', saving = false, msg = '', pErr = '', confirmDel = false
  function openRow(f) { adding = false; selId = f.id; newName = f.name; nameErr = ''; msg = ''; pErr = ''; confirmDel = false }
  function closePanel() { selId = null; adding = false }
  const content = (f) => (f.view === 'download'
    ? { kind: 'download', ext: f.ext, reason: 'ไฟล์ชนิดนี้เปิดดูบนหน้าเว็บไม่ได้ — กดดาวน์โหลดเพื่อเปิดด้วยโปรแกรมในเครื่อง' }
    : { kind: f.view, ext: f.ext })

  let nameEl
  async function rename() {
    const name = newName.trim()
    if (!name) { nameErr = 'กรุณาใส่ชื่อ'; nameEl?.focus(); return }
    if (name === sel.name) return
    saving = true; pErr = ''; msg = ''
    const { ok, body } = await api.storeRename(sel.id, name)
    saving = false
    if (!ok) { pErr = body.error || 'เปลี่ยนชื่อไม่สำเร็จ'; return }
    msg = 'เปลี่ยนชื่อแล้ว'
    await load()
  }
  async function remove() {
    saving = true; pErr = ''
    const f = sel
    const { ok, body } = await api.storeRemove(f.id)
    saving = false
    if (!ok) { pErr = body.error || 'นำออกไม่สำเร็จ'; confirmDel = false; return }
    selId = null
    note = `นำ “${f.name}” ออกจากคลังแล้ว`
    load()
  }
  let note = '' // ข้อความบนรายการหลังนำออก

  // ---- เพิ่มไฟล์ ----
  let picker, drag = false, queue = [], uploading = false
  function openAdd() { selId = null; adding = true; if (!uploading) queue = [] }
  function readB64(f) {
    return new Promise((ok, no) => { const rd = new FileReader(); rd.onload = () => ok(String(rd.result).split(',')[1]); rd.onerror = () => no(rd.error); rd.readAsDataURL(f) })
  }
  async function upload(files) {
    files = [...(files || [])]
    if (!files.length || !canAdd) return
    adding = true; selId = null; note = ''
    const start = queue.length
    queue = [...queue, ...files.map((f) => ({ name: f.name, size: f.size, st: 'wait', text: 'รอคิว' }))]
    if (uploading) { pending.push(...files.map((f, i) => [start + i, f])); return }
    uploading = true
    pending = files.map((f, i) => [start + i, f])
    while (pending.length) {
      const [i, f] = pending.shift()
      const set = (st, text, id) => { queue[i] = { ...queue[i], st, text, id }; queue = queue }
      if (f.size > MAX) { set('fail', 'ใหญ่เกิน 40 MB'); continue }
      set('busy', 'กำลังเก็บ…')
      try {
        const { ok, body } = await api.storeAdd({ filename: f.name, dataBase64: await readB64(f) })
        if (!ok) set('fail', body.error || 'ไม่สำเร็จ')
        else if (body.duplicate) set('dup', `มีอยู่แล้วชื่อ “${body.item?.name}” — ไม่เก็บซ้ำ`, body.item?.id)
        else set('ok', 'เก็บแล้ว', body.item?.id)
      } catch (x) { set('fail', x.message) }
    }
    uploading = false
    load()
  }
  let pending = []
  function onPick(e) { const fs = e.target.files; upload(fs); e.target.value = '' }
  function onDrop(e) { drag = false; upload(e.dataTransfer?.files) }
  function dragOver(e) { if (canAdd && [...(e.dataTransfer?.types || [])].includes('Files')) { e.preventDefault(); drag = true } }
  $: done = queue.filter((x) => x.st === 'ok').length
  $: QST = { wait: '', busy: 's-in_progress', ok: 's-closed', dup: 's-open', fail: 's-overdue' }

  function onKey(k) { if (k.key === 'Escape' && (sel || adding)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />
<input type="file" multiple class="hidden" bind:this={picker} on:change={onPick} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">คลังไฟล์</h1>
      <p class="pg-sub">ที่เก็บไฟล์อ้างอิงและเอกสารทั่วไป — อัปโหลดแล้วเก็บทันที ไม่ต้องขออนุมัติ · คลิกไฟล์เพื่อดู</p>
    </div>
    {#if canAdd}<div class="pg-act"><button class="btn-pri" on:click={openAdd}><Icon name="upload" size={16} /> เพิ่มไฟล์</button></div>{/if}
  </div>

  <div class="split {sel || adding ? 'has-panel' : ''}">
    <section class="bx list-bx ds-list" class:ds-drag={drag} on:dragover={dragOver} on:dragleave|self={() => (drag = false)} on:drop|preventDefault={onDrop} aria-label="รายการไฟล์">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k] ?? 0}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาชื่อไฟล์ หรือผู้เพิ่ม" aria-label="ค้นหาในคลังไฟล์" /></label>
        <select class="lsel" bind:value={sortBy} aria-label="เรียงลำดับ">
          <option value="name">เรียงตามชื่อ</option>
          <option value="new">เพิ่มล่าสุดก่อน</option>
        </select>
      </div>
      {#if note}<div class="save-ok ds-note">{note}</div>{/if}

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !items.length}
        <div class="empty-state !py-12"><Icon name="files" size={38} stroke={1.5} />
          <p>ยังไม่มีไฟล์ในคลัง{#if canAdd} — กด “เพิ่มไฟล์” หรือลากไฟล์มาวางที่นี่{/if}</p>
        </div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="search" size={38} stroke={1.5} /><p>{needle ? `ไม่พบไฟล์ที่ตรงกับ “${q.trim()}”` : 'ไม่มีไฟล์ในแท็บนี้'}</p>
          {#if needle || tab !== 'all'}<button class="btn-sec" on:click={() => { q = ''; tab = 'all' }}>ล้างตัวกรอง</button>{/if}
        </div>
      {:else}
        <table class="dtable">
          <thead><tr><th>ชนิด</th><th>ชื่อไฟล์</th><th class="c-who">เพิ่มโดย</th><th class="c-due">ขนาด</th></tr></thead>
          <tbody>
            {#each rows as f (f.id)}
              {@const k = fileKind(f.ext)}
              <tr class:sel={selId === f.id} tabindex="0" aria-label={f.name} on:click={() => openRow(f)} on:keydown={(e) => e.key === 'Enter' && openRow(f)}>
                <td class="c-ref"><span class="ds-kind g-{groupOf(f)}"><Icon name={k.icon} size={15} /> {k.t}</span></td>
                <td class="c-title"><span class="t">{f.name}</span><span class="s">{f.filename}</span></td>
                <td class="c-who">{f.addedBy || 'ระบบ'}<span class="ds-when">{fmtWhen(f.addedAt)}</span></td>
                <td class="c-due c-st">{fmtKB(f.size)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if items.length}<div class="ds-foot">แสดง {rows.length} จาก {items.length} ไฟล์{#if canAdd} · ลากไฟล์มาวางในรายการนี้เพื่อเพิ่มได้{/if}</div>{/if}
      {#if drag}<div class="ds-dropmask"><Icon name="cloud-upload" size={40} stroke={1.5} /><span>ปล่อยเพื่อเก็บไฟล์เข้าคลัง</span></div>{/if}
    </section>

    {#if adding}
      <aside class="dpanel" aria-label="เพิ่มไฟล์">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>เพิ่มไฟล์เข้าคลัง</h2><p>เลือกได้หลายไฟล์ · ไม่เกิน 40 MB ต่อไฟล์ · ชื่อไฟล์ใช้เป็นชื่อในคลัง</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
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
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>{uploading ? 'ซ่อน (เก็บต่อเบื้องหลัง)' : 'ปิด'}</button>
          <button class="btn-pri" disabled={uploading} on:click={() => picker.click()}><Icon name="upload" size={16} /> เลือกไฟล์</button>
        </footer>
      </aside>
    {:else if sel}
      {@const k = fileKind(sel.ext)}
      <aside class="dpanel" aria-label="ไฟล์ {sel.name}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref"><span class="ds-kind g-{groupOf(sel)}"><Icon name={k.icon} size={15} /> {k.t}</span> {fmtKB(sel.size)}</div>
            <h2>{sel.name}</h2>
            <p>เก็บโดย {sel.addedBy || 'ระบบ'} · {fmtWhen(sel.addedAt)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          {#if msg}<div class="save-ok">{msg}</div>{/if}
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
              <div class="fld"><span class="fl">เพิ่มโดย</span><span class="ds-v">{sel.addedBy || 'ระบบ'}{sel.addedCode ? ` (${sel.addedCode})` : ''}</span></div>
              <div class="fld"><span class="fl">เมื่อ</span><span class="ds-v">{fmtWhen(sel.addedAt)}</span></div>
            </div>
          </details>

          {#if canEdit(sel)}
            <details class="dsec">
              <summary>เปลี่ยนชื่อ / นำออก</summary>
              <div class="fld"><span class="fl">ชื่อที่แสดงในคลัง</span>
                <div class="ds-row">
                  <input bind:this={nameEl} bind:value={newName} on:input={() => (nameErr = '')} on:keydown={(e) => e.key === 'Enter' && rename()} aria-invalid={!!nameErr} aria-label="ชื่อที่แสดงในคลัง" />
                  <button class="btn-sec" disabled={saving || newName.trim() === sel.name} on:click={rename}>บันทึกชื่อ</button>
                </div>
                {#if nameErr}<span class="ferr">{nameErr}</span>{/if}
              </div>
              <div class="ds-del">
                {#if !confirmDel}
                  <button class="link-danger" on:click={() => (confirmDel = true)}>นำไฟล์นี้ออกจากคลัง</button>
                {:else}
                  <span class="fh">นำ “{sel.name}” ออกจากคลัง? ผู้อื่นจะไม่เห็นไฟล์นี้อีก</span>
                  <div class="flex gap-2"><button class="btn-sec" on:click={() => (confirmDel = false)}>ไม่ใช่</button><button class="btn-sec danger" disabled={saving} on:click={remove}>ยืนยันนำออก</button></div>
                {/if}
              </div>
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
  @media (max-width: 760px) {
    .ds-when { display: inline; margin-left: 6px; }
    .ds-prev :global(.pdfframe) { height: 50vh; }
  }
</style>
