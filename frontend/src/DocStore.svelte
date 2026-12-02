<script>
  // คลังเก็บเอกสาร — อัปโหลดแล้วเก็บเลย (ไม่สร้างเวอร์ชัน/ไม่ผ่านคำขอแก้ไข) เรียงตามชื่อ คลิกเปิดดูได้
  //   ไฟล์เนื้อหาเดียวกับที่มีอยู่แล้ว server ไม่เก็บซ้ำ
  import { onMount } from 'svelte'
  import { api, storeFileUrl, storePdfUrl } from './lib/api.js'
  import { fmtKB, fileKind } from './lib/const.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DocBody from './DocBody.svelte'
  import Icon from './Icon.svelte'

  export let me = null
  let items = [], loading = true, loadErr = ''
  let q = ''
  let picker, busy = '', msg = ''
  let open = null

  $: canAdd = me && me.role !== 'viewer'
  $: isMgr = ['approver', 'admin'].includes(me?.role)
  const canEdit = (f) => isMgr || f.addedCode === me?.empCode
  $: shown = q ? items.filter((f) => (f.name + ' ' + f.filename).toLowerCase().includes(q.toLowerCase())) : items

  onMount(load)
  async function load() {
    loading = true; loadErr = ''
    try { items = (await api.store()).items || [] } catch (e) { loadErr = 'โหลดรายการไม่สำเร็จ: ' + e.message }
    loading = false
  }
  function readB64(f) {
    return new Promise((ok, no) => { const rd = new FileReader(); rd.onload = () => ok(String(rd.result).split(',')[1]); rd.onerror = () => no(rd.error); rd.readAsDataURL(f) })
  }
  async function onPick(e) {
    const files = [...(e.target.files || [])]
    e.target.value = ''
    if (!files.length) return
    const fails = [], dups = []
    let done = 0
    for (const [i, f] of files.entries()) {
      busy = `กำลังเก็บ ${i + 1}/${files.length}: ${f.name}`
      if (f.size > 40 * 1024 * 1024) { fails.push(`${f.name} (ใหญ่เกิน 40 MB)`); continue }
      try {
        const { ok, body } = await api.storeAdd({ filename: f.name, dataBase64: await readB64(f) })
        if (!ok) fails.push(`${f.name} (${body.error || 'ไม่สำเร็จ'})`)
        else if (body.duplicate) dups.push(`${f.name} → มีแล้วเป็น “${body.item?.name}”`)
        else done++
      } catch (er) { fails.push(`${f.name} (${er.message})`) }
    }
    busy = ''
    msg = `เก็บเพิ่ม ${done} ไฟล์` + (dups.length ? ` · ไม่เก็บซ้ำ ${dups.length} ไฟล์: ${dups.join(', ')}` : '') + (fails.length ? ` · ไม่สำเร็จ: ${fails.join(', ')}` : '')
    load()
  }
  async function rename(f) {
    const name = prompt('ชื่อเอกสาร', f.name)
    if (name == null || !name.trim() || name.trim() === f.name) return
    const { ok, body } = await api.storeRename(f.id, name.trim())
    msg = ok ? 'เปลี่ยนชื่อแล้ว' : body.error || 'ไม่สำเร็จ'
    if (ok) load()
  }
  async function remove(f) {
    if (!confirm(`นำ “${f.name}” ออกจากคลังเก็บเอกสาร?`)) return
    const { ok, body } = await api.storeRemove(f.id)
    msg = ok ? `นำ “${f.name}” ออกแล้ว` : body.error || 'ไม่สำเร็จ'
    if (ok) { if (open?.id === f.id) open = null; load() }
  }
  const content = (f) => (f.view === 'download'
    ? { kind: 'download', ext: f.ext, reason: 'ไฟล์ชนิดนี้เปิดอ่านบนหน้าเว็บไม่ได้ — กดดาวน์โหลดเพื่อเปิดด้วยโปรแกรมในเครื่อง' }
    : { kind: f.view, ext: f.ext })
</script>

<svelte:window on:keydown={(e) => e.key === 'Escape' && open && (open = null)} />

<div class="cat-head">
  <h2 class="cat-title inline-flex items-center gap-2"><Icon name="files" size={20} /> คลังเก็บเอกสาร</h2>
  <p class="cat-desc">ที่เก็บไฟล์อ้างอิง ไฟล์เก่า และเอกสารทั่วไป — อัปโหลดแล้วเก็บทันที ไม่ต้องผ่านคำขอแก้ไข/อนุมัติ · เรียงตามชื่อ คลิกเพื่อเปิดดู</p>
</div>

<div class="st-tools">
  <div class="relative flex-1"><span class="search-ic"><Icon name="search" size={16} /></span><input class="cat-search !mb-0 pl-[38px]" placeholder="ค้นหาชื่อเอกสาร..." bind:value={q} /></div>
  {#if canAdd}<button class="open inline-flex items-center gap-1.5" disabled={!!busy} on:click={() => { msg = ''; picker.click() }}><Icon name="upload" size={14} /> เพิ่มไฟล์</button>{/if}
</div>
<input type="file" multiple class="hidden" bind:this={picker} on:change={onPick} />
{#if busy || msg}<div class="ov-msg">{busy || msg}</div>{/if}

{#if loading}
  <div class="loadwrap"><span class="spin"></span></div>
{:else if loadErr}
  <div class="empty-state"><p>{loadErr}</p></div>
{:else if !items.length}
  <div class="empty-state"><Icon name="files" size={38} stroke={1.5} /><p>ยังไม่มีเอกสารในคลัง{#if canAdd} — กด “เพิ่มไฟล์” เลือกได้หลายไฟล์พร้อมกัน{/if}</p></div>
{:else}
  <p class="mut text-[12px] !mb-2">ทั้งหมด {items.length} ไฟล์{#if q} · ตรงคำค้น {shown.length}{/if}</p>
  <div class="ov-group">
    {#each shown as f (f.id)}
      {@const chip = fileKind(f.ext)}
      <div class="ov-row clickrow" role="button" tabindex="0" on:click={() => (open = f)} on:keydown={(ev) => ev.key === 'Enter' && (open = f)}>
        <span class="ov-ic text-brand"><Icon name={chip.icon} size={20} /></span>
        <div class="ov-name">{f.name}<span class="mut"> · {fmtKB(f.size)}</span><span class="ver-last-inline">เก็บโดย {f.addedBy || 'ระบบ'} {fmtWhen(f.addedAt)}</span></div>
        <span class="tag {chip.c}">{chip.t}</span>
        <div class="ov-btns">
          <button class="open inline-flex items-center gap-1.5" on:click|stopPropagation={() => (open = f)}><Icon name="eye" size={14} /> เปิดดู</button>
          <a class="open gh inline-flex items-center gap-1.5" href={storeFileUrl(f.id, 1)} download={f.filename} on:click|stopPropagation><Icon name="download" size={14} /> ดาวน์โหลด</a>
          {#if canAdd && canEdit(f)}
            <button class="ov-mini" title="เปลี่ยนชื่อ" on:click|stopPropagation={() => rename(f)}><Icon name="pencil" size={14} /></button>
            <button class="ov-mini danger" title="นำออกจากคลัง" on:click|stopPropagation={() => remove(f)}><Icon name="x" size={14} /></button>
          {/if}
        </div>
      </div>
    {/each}
    {#if q && !shown.length}<div class="empty-state"><Icon name="search" size={38} stroke={1.5} /><p>ไม่พบเอกสารที่ตรงกับ “{q}”</p></div>{/if}
  </div>
{/if}

{#if open}
  <div class="sgbg" on:mousedown|self={() => (open = null)}>
    <div class="sgbox store-view">
      <div class="sv-head">
        <h3 class="!m-0 flex-1 truncate" title={open.filename}>{open.name}</h3>
        <a class="mbtn gh inline-flex items-center gap-1.5" href={storeFileUrl(open.id, 1)} download={open.filename}><Icon name="download" size={14} /> ดาวน์โหลด</a>
        <button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => (open = null)}><Icon name="x" size={14} /> ปิด</button>
      </div>
      {#key open.id}
        <DocBody content={content(open)} name={open.filename} embedUrl={storeFileUrl(open.id)} downloadUrl={storeFileUrl(open.id, 1)} pdfUrl={open.view === 'pdf' ? storePdfUrl(open.id) : ''} />
      {/key}
    </div>
  </div>
{/if}

<style>
  .st-tools { display: flex; gap: 8px; align-items: center; margin-bottom: 12px; }
  .store-view { width: min(1100px, 96vw); max-width: none; height: 92vh; display: flex; flex-direction: column; gap: 8px; }
  .sv-head { display: flex; align-items: center; gap: 8px; }
  .store-view :global(.pdfwrap) { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .store-view :global(.pdfframe) { flex: 1; min-height: 0; height: auto; }
  .store-view :global(.docimg) { max-width: 100%; max-height: 100%; object-fit: contain; margin: auto; }
</style>
