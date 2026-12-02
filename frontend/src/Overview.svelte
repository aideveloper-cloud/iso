<script>
  import { createEventDispatcher } from 'svelte'
  import { fmtKB, fileExt, fileKind } from './lib/const.js'
  import { api, ovFileUrl } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import Icon from './Icon.svelte'
  export let overview = []
  export let jump = { n: 0, q: '', section: '' }
  const dispatch = createEventDispatcher()
  let active = '', q = ''
  let applied = 0
  $: if (!active && overview.length) active = overview[0].key
  $: if (jump.n && jump.n !== applied) {
    applied = jump.n
    if (jump.section) active = jump.section
    if (jump.q != null) q = jump.q
  }
  $: sec = overview.find((s) => s.key === active)
  const matchFile = (f) => !q || f.name.toLowerCase().includes(q.toLowerCase())
  const openFile = (f) => dispatch('preview', f)
  // เวอร์ชันล่าสุดของแต่ละไฟล์ (path → { version, by, at }) — เฉพาะไฟล์ที่มีการแก้/อัปโหลดแล้ว
  export let refresh = 0
  export let me = null
  let latest = {}
  // ---- เพิ่ม/นำออกไฟล์ (ทุกบัญชีที่ไม่ใช่ผู้อ่านอย่างเดียว) — แต่ละไฟล์เป็นรายการแยก ไม่ใช่เวอร์ชันใหม่ของไฟล์เดิม ----
  $: canAdd = me && me.role !== 'viewer'
  $: isMgr = ['approver', 'admin'].includes(me?.role)
  const canRemove = (f) => isMgr || (f.added && f.addedCode === me?.empCode)
  let picker, target = null, busy = '', msg = '', newGroup = ''
  function pickFor(group) { target = group; msg = ''; picker.click() }
  function readB64(f) {
    return new Promise((ok, no) => { const rd = new FileReader(); rd.onload = () => ok(String(rd.result).split(',')[1]); rd.onerror = () => no(rd.error); rd.readAsDataURL(f) })
  }
  async function onPick(e) {
    const files = [...(e.target.files || [])]
    e.target.value = ''
    if (!files.length || !target) return
    const fails = []
    let done = 0
    for (const f of files) {
      busy = `กำลังเพิ่ม ${done + 1}/${files.length}: ${f.name}`
      if (f.size > 40 * 1024 * 1024) { fails.push(`${f.name} (ใหญ่เกิน 40 MB)`); continue }
      try {
        const { ok, body } = await api.overviewAdd({ section: active, group: target, filename: f.name, dataBase64: await readB64(f) })
        if (ok) done++; else fails.push(`${f.name} (${body.error || 'ไม่สำเร็จ'})`)
      } catch (er) { fails.push(`${f.name} (${er.message})`) }
    }
    busy = ''
    msg = `เพิ่ม ${done} ไฟล์ในกลุ่ม “${target}”` + (fails.length ? ` · ไม่สำเร็จ: ${fails.join(', ')}` : '')
    if (target === newGroup.trim()) newGroup = ''
    target = null
    dispatch('changed')
  }
  function addNewGroup() {
    const g = newGroup.trim()
    if (!g) { msg = 'พิมพ์ชื่อกลุ่มก่อน เช่น “ใบสมัครงาน ปี 2569”'; return }
    pickFor(g)
  }
  async function removeFile(f) {
    const how = f.added ? 'นำไฟล์นี้ออกจากรายการ' : 'ซ่อนไฟล์ตั้งต้นนี้จากรายการ'
    if (!confirm(`${how}?\n${f.name}\n\n(ไฟล์และประวัติเวอร์ชันยังเก็บไว้ในระบบ)`)) return
    const { ok, body } = await api.overviewRemove(f.path)
    msg = ok ? `นำ “${f.name}” ออกแล้ว` : body.error || 'ไม่สำเร็จ'
    if (ok) dispatch('changed')
  }
  async function renameFile(f) {
    const name = prompt('ชื่อที่แสดง', f.name)
    if (name == null || !name.trim() || name.trim() === f.name) return
    const { ok, body } = await api.overviewRename(f.path, { name: name.trim() })
    msg = ok ? 'เปลี่ยนชื่อแล้ว' : body.error || 'ไม่สำเร็จ'
    if (ok) dispatch('changed')
  }
  async function loadLatest() { try { latest = await api.overviewLatest() } catch (e) { latest = {} } }
  $: refresh, loadLatest()
</script>

<div class="cat-head"><h2 class="cat-title inline-flex items-center gap-2"><Icon name="folder" size={20} /> ภาพรวมองค์กร</h2><p class="cat-desc">ข้อมูลบริษัท บทบาทองค์กร SWOT และเอกสารทั่วไป — คลิกแถวเพื่อเปิดดูบนหน้าเว็บได้ทุกไฟล์</p></div>
<div class="subtabs">
  {#each overview as s}
    <button class="st-btn {s.key === active ? 'active' : ''}" on:click={() => (active = s.key)}>{s.icon || ''} {s.name} <span class="st-n">{s.groups.reduce((a, g) => a + g.items.length, 0)}</span></button>
  {/each}
</div>
<div class="relative mb-4"><span class="search-ic"><Icon name="search" size={16} /></span><input class="cat-search !mb-0 pl-[38px]" placeholder="ค้นหาชื่อไฟล์ในหมวดนี้..." bind:value={q} /></div>
<input type="file" multiple class="hidden" bind:this={picker} on:change={onPick} />
{#if sec}
  <p class="ov-sub">{sec.sub || ''}</p>
  {#if busy || msg}<div class="ov-msg">{busy || msg}</div>{/if}
  {#each sec.groups as g}
    {@const files = g.items.filter(matchFile)}
    {#if files.length || (!q && g.items.length === 0)}
      <div class="ov-group">
        <div class="ovg-head">{g.label} <span class="mut">({files.length})</span>
          {#if canAdd}<button class="ovg-add" disabled={!!busy} title="เพิ่มไฟล์ในกลุ่มนี้ (เลือกได้หลายไฟล์ แต่ละไฟล์เป็นรายการแยก)" on:click={() => pickFor(g.label)}><Icon name="plus" size={14} /> เพิ่มไฟล์</button>{/if}
        </div>
        {#each files as f}
          {@const e = fileExt(f)}
          {@const chip = fileKind(e)}
          <div class="ov-row clickrow" role="button" tabindex="0" on:click={() => openFile(f)} on:keydown={(ev) => ev.key === 'Enter' && openFile(f)}>
            <span class="ov-ic text-brand"><Icon name={chip.icon} size={20} /></span>
            <div class="ov-name">{f.name}<span class="mut"> · {fmtKB(f.size)}</span>
              {#if f.added}<span class="ver-last-inline">เพิ่มโดย {f.addedBy} {fmtWhen(f.addedAt)}</span>{/if}
              {#if latest[f.path]}<span class="verpill" title="มี {latest[f.path].count} เวอร์ชัน">#{latest[f.path].version}</span><span class="ver-last-inline">อัปเดต {fmtWhen(latest[f.path].at)} โดย {latest[f.path].by}</span>{/if}</div>
            <span class="tag {chip.c}">{chip.t}</span>
            <div class="ov-btns">
              <button class="open inline-flex items-center gap-1.5" on:click|stopPropagation={() => openFile(f)}><Icon name="eye" size={14} /> เปิดดู</button>
              <a class="open gh inline-flex items-center gap-1.5" href={ovFileUrl(f.path, 1)} download={f.name} on:click|stopPropagation><Icon name="download" size={14} /> ดาวน์โหลด</a>
              {#if canAdd && f.added && canRemove(f)}<button class="ov-mini" title="เปลี่ยนชื่อที่แสดง" on:click|stopPropagation={() => renameFile(f)}><Icon name="pencil" size={14} /></button>{/if}
              {#if canRemove(f)}<button class="ov-mini danger" title="นำออกจากรายการ" on:click|stopPropagation={() => removeFile(f)}><Icon name="x" size={14} /></button>{/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {/each}
  {#if canAdd && !q}
    <div class="ov-newgrp">
      <Icon name="folder" size={16} />
      <input placeholder="สร้างกลุ่มใหม่ในหมวดนี้ เช่น “ใบสมัครงาน ปี 2569”" bind:value={newGroup} maxlength="120" on:keydown={(e) => e.key === 'Enter' && addNewGroup()} />
      <button class="open inline-flex items-center gap-1.5" disabled={!!busy} on:click={addNewGroup}><Icon name="upload" size={14} /> เลือกไฟล์</button>
    </div>
  {/if}
  {#if q && !sec.groups.some((g) => g.items.some(matchFile))}
    <div class="empty-state"><Icon name="search" size={38} stroke={1.5} /><p>ไม่พบไฟล์ที่ตรงกับ “{q}”</p></div>
  {/if}
{/if}
