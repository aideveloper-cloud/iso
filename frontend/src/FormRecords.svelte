<script>
  import { toViewable } from './lib/heic.js'
  import PdfView from './PdfView.svelte'
  import { needPdfJs } from './lib/pdfmode.js'
  // แท็บ "ดูเอกสารทั้งหมด" ในหน้าเอกสาร FM — บันทึกที่กรอกแล้วของแบบฟอร์มนี้ทั้งหมด (เช่น FM-HR-001 ใบสมัครงานของผู้สมัครทุกคน)
  // ค้นหาชื่อ/เลขที่/ข้อความในใบ → คลิกเปิดดูทีละใบ · ข้อมูลจาก /api/forms/browse (ไม่รวมร่าง/ยกเลิก · คนทั่วไปเห็นของแผนกตนเอง)
  import { onMount, createEventDispatcher } from 'svelte'
  import { api, bytesToB64 } from './lib/api.js'
  import Icon from './Icon.svelte'
  export let formCode
  export let canNew = false
  export let me = null
  const dispatch = createEventDispatcher()

  const STATUS = { approve: 'รออนุมัติ', approved: 'อนุมัติแล้ว', returned: 'ตีกลับแก้ไข', superseded: 'ถูกแทนที่', imported: 'เอกสารเดิม' }
  let list = null, q = '', err = '', loading = false, rec = null, html = '', frame, qTimer
  // ไฟล์ของใบที่นำเข้า (สแกน/รูป/PDF) — แสดงไฟล์จริงแทนหน้าพิมพ์แบบฟอร์มว่าง
  let fileUrl = '', fileKind = '', fileErr = '', viewUrl = '', viewErr = ''
  // เพิ่มเอกสารหลายไฟล์ — 1 ไฟล์ = 1 ใบ
  let picker, up = null, dragging = false

  async function load() {
    loading = true; err = ''
    try { const r = await api.formBrowse(formCode, q.trim()); if (r.error) throw new Error(r.error); list = r; dispatch('count', q.trim() ? null : r.records.length) }
    catch (e) { err = 'โหลดไม่สำเร็จ: ' + e.message }
    loading = false
  }
  onMount(load)
  function onSearch() { clearTimeout(qTimer); qTimer = setTimeout(load, 300) }
  async function view(r) {
    rec = r; html = ''
    if (fileUrl) { URL.revokeObjectURL(fileUrl); fileUrl = '' }
    if (viewUrl) { URL.revokeObjectURL(viewUrl); viewUrl = '' }
    fileKind = ''; viewErr = ''
    if (r.status === 'imported' && r.fileId) {
      const ext = (r.fileName || '').split('.').pop().toLowerCase()
      fileKind = ext === 'pdf' ? 'pdf' : ['jpg', 'jpeg', 'png', 'webp', 'gif'].includes(ext) ? 'img' : ['doc', 'docx', 'xls', 'xlsx'].includes(ext) ? 'office' : 'other'
      fileErr = ''
      try { const b = await api.formFileBlob(r.fileId); fileUrl = URL.createObjectURL(fileKind === 'pdf' ? new Blob([b], { type: 'application/pdf' }) : b) } catch (e) { fileErr = 'เปิดไฟล์ไม่สำเร็จ — ไม่พบไฟล์ในระบบ หรือไฟล์เสียหาย (' + e.message + ')' }
      html = 'file'
      // Word/Excel: ระบบแปลงเป็น PDF ให้ดูบนหน้าเว็บ (ไฟล์ใหญ่อาจใช้เวลาครู่หนึ่ง) — ปุ่มดาวน์โหลดยังให้ไฟล์ต้นฉบับ
      if (fileKind === 'office' && fileUrl) {
        const id = r.id
        try { const pb = await api.formFilePdf(r.fileId); if (rec?.id === id) viewUrl = URL.createObjectURL(new Blob([pb], { type: 'application/pdf' })) }
        catch (e) { if (rec?.id === id) viewErr = e.message }
      }
      return
    }
    try { html = await api.formPrint(r.id) } catch (e) { html = '<p style="font-family:sans-serif;padding:20px">เปิดเอกสารไม่สำเร็จ</p>' }
  }
  async function addFiles(files) {
    files = [...(files || [])]
    if (!files.length) return
    up = { total: files.length, done: 0, failed: [] }
    for (let f of files) {
      try {
        f = await toViewable(f)
        if (f.size > 25 * 1024 * 1024) throw new Error('ใหญ่เกิน 25MB')
        const { ok, body } = await api.formImport(formCode, f.name, bytesToB64(new Uint8Array(await f.arrayBuffer())))
        if (!ok) throw new Error(body.error || 'เพิ่มไม่สำเร็จ')
      } catch (e) { up.failed = [...up.failed, `${f.name}: ${e.message}`] }
      up = { ...up, done: up.done + 1 }
    }
    q = ''
    await load()
    up = { ...up, finished: true }
  }
  // ผู้ดูแลระบบ: ลบใบได้ทุกสถานะ (เช่น นำเข้าผิดแบบฟอร์ม) — ข้อมูลยังเก็บไว้ กู้คืนได้
  async function deleteIt() {
    const reason = prompt(`ลบ ${rec.refNo} ออกจากระบบ\nระบุเหตุผล (เช่น นำเข้าผิดแบบฟอร์ม):`)
    if (reason === null) return
    if (!reason.trim()) { err = 'กรุณาระบุเหตุผลที่ลบ'; return }
    const { ok, body } = await api.formDelete(rec.id, reason.trim())
    if (!ok) { err = body.error || 'ลบไม่สำเร็จ'; return }
    rec = null; html = ''; await load()
  }
  async function removeIt() {
    if (me?.role === 'admin') return deleteIt()
    if (!confirm(`ลบ ${rec.refNo} (${rec.fileName}) ออกจากระบบ? — ใช้เมื่อเพิ่มไฟล์ผิด`)) return
    const { ok, body } = await api.formDiscard(rec.id)
    if (!ok) { err = body.error || 'ลบไม่สำเร็จ'; return }
    rec = null; html = ''; await load()
  }
  function onDrop(e) { dragging = false; if (list?.canImport) addFiles(e.dataTransfer?.files) }
  function printIt() { try { frame?.contentWindow?.focus(); frame?.contentWindow?.print() } catch (e) {} }
  const thDate = (s) => { const d = (s || '').slice(0, 10); if (!/^\d{4}-\d{2}-\d{2}$/.test(d)) return ''; const [y, m, dd] = d.split('-'); return `${dd}/${m}/${+y + 543}` }
  const cell = (v) => (/^\d{4}-\d{2}-\d{2}$/.test(v) ? thDate(v) : v) || '—'
</script>

<div class="fr-wrap" class:has-rec={!!rec}>
  <section class="fr-list" class:fr-drop={dragging} on:dragover|preventDefault={() => { if (list?.canImport) dragging = true }} on:dragleave={() => (dragging = false)} on:drop|preventDefault={onDrop}>
    <div class="fr-tools">
      <input class="fr-search" placeholder="ค้นหาชื่อ เลขที่ หรือข้อความในเอกสาร…" bind:value={q} on:input={onSearch} />
      {#if canNew}<button class="mbtn accent inline-flex items-center gap-1.5" on:click={() => dispatch('new')}><Icon name="plus" size={14} /> กรอกใหม่</button>{/if}
      {#if list?.canImport}
        <button class="mbtn inline-flex items-center gap-1.5" disabled={up && !up.finished} title="เพิ่มเอกสารเดิม (สแกน/รูป/PDF/Word) ได้ทีละหลายไฟล์ — 1 ไฟล์ = 1 ใบ" on:click={() => picker.click()}><Icon name="upload" size={14} /> เพิ่มเอกสาร (หลายไฟล์)</button>
        <input bind:this={picker} type="file" multiple class="hidden" accept=".pdf,.jpg,.jpeg,.png,.webp,.heic,.gif,.doc,.docx,.xls,.xlsx" on:change={(e) => { const fs = [...e.currentTarget.files]; e.currentTarget.value = ''; addFiles(fs) }} />
      {/if}
    </div>
    {#if up}
      <div class={up.failed.length ? 'merr' : 'save-ok'}>
        {#if !up.finished}กำลังเพิ่มเอกสาร {up.done}/{up.total}…
        {:else}เพิ่มเอกสารแล้ว {up.total - up.failed.length}/{up.total} ไฟล์{#if up.failed.length} — ไม่สำเร็จ: {up.failed.join(' · ')}{/if}
          <button class="mbtn gh !py-0 ml-2" on:click={() => (up = null)}>ปิด</button>{/if}
      </div>
    {/if}
    {#if err}<div class="merr">{err}</div>{/if}
    {#if loading && !list}<div class="loadwrap !py-6"><span class="spin"></span></div>
    {:else if list}
      <div class="mut text-[12.5px] mb-2">{list.records.length} ฉบับ{#if !list.all}{#if list.ownDept} · แบบฟอร์มของแผนกคุณ{:else} · แบบฟอร์มของแผนก {list.formDept} — คุณเห็นเฉพาะใบที่คุณจัดทำ ลงนาม หรือจัดทำในแผนกคุณ{/if}{/if}</div>
      {#if !list.records.length}
        <div class="empty-state !py-8"><Icon name="files" size={30} stroke={1.5} /><p>{q.trim() ? `ไม่พบเอกสารที่ตรงกับ “${q}”` : 'ยังไม่มีบันทึกที่กรอกแล้วของแบบฟอร์มนี้'}</p></div>
      {:else}
        <div class="fr-table-wrap">
          <table class="chg-table fr-table">
            <thead><tr><th>เลขที่</th>{#each list.columns as c}<th>{c}</th>{/each}<th>วันที่</th><th>สถานะ</th></tr></thead>
            <tbody>
              {#each list.records as r (r.id)}
                <tr class="clickrow" class:on={rec?.id === r.id} on:click={() => view(r)}>
                  <td class="nowrap"><b>{r.refNo}</b></td>
                  {#each r.values as v, i}<td>{i === 0 && !v && r.title ? r.title : cell(v)}{#if i === 0 && r.status === 'imported'}{' '}<span class="mut text-[11px]">(ไฟล์)</span>{/if}</td>{/each}
                  <td class="nowrap">{thDate(r.submittedAt || r.updatedAt)}</td>
                  <td class="nowrap"><span class="status-badge">{STATUS[r.status] || r.status}</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {/if}
  </section>

  {#if rec}
    <section class="fr-view">
      <div class="fr-tools">
        <button class="mbtn gh fr-back" on:click={() => { rec = null; html = '' }}><Icon name="chevrons-left" size={14} /> รายการ</button>
        <b class="truncate">{rec.refNo}</b>
        <span class="flex-1"></span>
        {#if html === 'file'}
          {#if fileUrl}<a class="mbtn gh inline-flex items-center gap-1.5" href={fileUrl} download={rec.fileName}><Icon name="download" size={14} /> ดาวน์โหลด</a>
          {#if fileKind === 'img' || (!needPdfJs && (fileKind === 'pdf' || viewUrl))}<a class="mbtn gh inline-flex items-center gap-1.5" href={viewUrl || fileUrl} target="_blank" rel="noopener"><Icon name="eye" size={14} /> เปิดแท็บใหม่</a>{/if}{/if}
          {#if rec.preparedBy === me?.empCode || me?.role === 'admin'}<button class="mbtn gh text-danger" on:click={removeIt}>ลบ</button>{/if}
        {:else}
          <button class="mbtn gh inline-flex items-center gap-1.5" disabled={!html} on:click={printIt}><Icon name="printer" size={14} /> พิมพ์</button>
          <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => dispatch('full', rec.refNo)}><Icon name="eye" size={14} /> เปิดเต็มหน้า</button>
          {#if me?.role === 'admin'}<button class="mbtn gh text-danger" title="ผู้ดูแลระบบ: ลบใบนี้ออกจากระบบ (ข้อมูลยังเก็บไว้ กู้คืนได้)" on:click={deleteIt}>ลบ</button>{/if}
        {/if}
        <button class="mbtn gh inline-flex items-center" title="ปิด" on:click={() => { rec = null; html = '' }}><Icon name="x" size={14} /></button>
      </div>
      {#if !html}<div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if html === 'file'}
        {#if fileErr}<div class="empty-state !py-10"><Icon name="alert-triangle" size={34} stroke={1.5} /><p>{fileErr}</p></div>
        {:else if !fileUrl}<div class="loadwrap !py-10"><span class="spin"></span></div>
        {:else if fileKind === 'pdf' && needPdfJs}<div class="fr-pdfv"><PdfView src={fileUrl} title={rec.refNo} /></div>
        {:else if fileKind === 'pdf'}<iframe bind:this={frame} class="fr-frame" title={rec.refNo} src={fileUrl}></iframe>
        {:else if fileKind === 'office' && viewUrl && needPdfJs}<div class="fr-pdfv"><PdfView src={viewUrl} title={rec.refNo} /></div>
        {:else if fileKind === 'office' && viewUrl}<iframe class="fr-frame" title={rec.refNo} src={viewUrl}></iframe>
        {:else if fileKind === 'office' && !viewErr}<div class="loadwrap !py-10"><span class="spin"></span><p class="mut text-[13px] mt-2">กำลังแปลงไฟล์เป็น PDF เพื่อแสดง…</p></div>
        {:else if fileKind === 'img'}<div class="fr-img"><img src={fileUrl} alt={rec.fileName} /></div>
        {:else}<div class="empty-state"><Icon name="file-text" size={34} stroke={1.5} /><p>{rec.fileName}<br />ดูตัวอย่างในหน้าเว็บไม่ได้ — ดาวน์โหลดเพื่อเปิด</p><a class="mbtn accent inline-flex items-center gap-1.5" href={fileUrl} download={rec.fileName}><Icon name="download" size={14} /> ดาวน์โหลด</a></div>{/if}
      {:else}<iframe bind:this={frame} class="fr-frame" title={rec.refNo} srcdoc={html}></iframe>{/if}
    </section>
  {/if}
</div>
