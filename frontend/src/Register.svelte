<script>
  // ทะเบียนเอกสาร (Master List, ISO 9001:2015 ข้อ 7.5): ตารางเดียว + แท็บตามประเภท + แผงสรุปด้านขวา
  //   คลิกแถว = ดูสรุปก่อน (ไม่ต้องเข้าหน้าเอกสารที่หนัก) · ดับเบิลคลิก/Enter = เปิดเอกสารทันที
  //   ขึ้นทะเบียนใหม่ (ผู้อนุมัติ/ผู้ดูแล) ทำในแผงขวาเดียวกัน ไม่ใช้หน้าต่างลอย
  import { createEventDispatcher } from 'svelte'
  import { fmtWhen } from './lib/changeNote.js'
  import { typesOf, typeLabel, deptsOf, deptLabel, matchesQuery, sortByField, TYPES as MAIN_TYPES } from './lib/const.js'
  import RegisterNew from './RegisterNew.svelte'
  import Icon from './Icon.svelte'
  export let docs = []
  export let jump = { n: 0, type: '', dept: '', unreg: false }
  export let me = null
  const dispatch = createEventDispatcher()

  $: canRegister = ['approver', 'admin'].includes(me?.role)

  let q = '', tab = 'all', fd = '', onlyUnreg = false
  let sortKey = 'code', sortAsc = true
  let selCode = null // เอกสารที่เปิดสรุปอยู่ในแผงขวา
  let registering = false

  // มาจากหน้าอื่น (แดชบอร์ด/สถานะแผนก/ผู้ช่วย) → ตั้งตัวกรองให้
  let applied = 0
  $: if (jump.n && jump.n !== applied) {
    applied = jump.n
    tab = jump.unreg ? 'todo' : jump.type || 'all'
    fd = jump.dept || ''
    onlyUnreg = !!jump.unreg
    q = jump.q || ''
  }

  $: DEPTS = deptsOf(docs)
  // แท็บประเภท: QM QP WI FM เสมอ + ประเภทที่เพิ่มจากเว็บ (เช่น SD) ถ้ามีเอกสาร
  $: TYPES = typesOf(docs).filter((t) => MAIN_TYPES.includes(t) || docs.some((d) => d.type === t))
  const needsAction = (d) => !!(d.unreg || d.missing || d.openChange)
  $: TABS = [
    ['all', 'ทั้งหมด', () => true],
    ...TYPES.map((t) => [t, t, (d) => d.type === t]),
    ['todo', 'ต้องดำเนินการ', needsAction],
  ]
  $: tabFn = (TABS.find(([k]) => k === tab) || TABS[0])[2]

  // ตัวกรองร่วม (ค้นหา + แผนก) → นับจำนวนในแต่ละแท็บ
  $: base = docs.filter((d) => matchesQuery(d, q.trim()) && (!fd || d.dept === fd) && (!onlyUnreg || d.unreg))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: deptCounts = DEPTS.reduce((m, dp) => { m[dp] = docs.filter((d) => d.dept === dp).length; return m }, {})

  const TORDER = (t) => { const i = MAIN_TYPES.indexOf(t); return i < 0 ? 9 : i }
  function sortRows(list, key, asc) {
    if (key !== 'code') return sortByField(list, key, asc)
    // ตามรหัส: เรียง QM → QP → WI → FM → อื่น ๆ แล้วตามเลข
    return list.slice().sort((a, b) => {
      const r = TORDER(a.type) - TORDER(b.type) || (a.code || '').localeCompare(b.code || '', 'en', { numeric: true })
      return asc ? r : -r
    })
  }
  $: rows = sortRows(base.filter(tabFn), sortKey, sortAsc)

  function sortBy(k) { if (sortKey === k) sortAsc = !sortAsc; else { sortKey = k; sortAsc = true } }
  $: hasFilter = !!(q || fd || onlyUnreg || tab !== 'all')
  function clearFilters() { q = ''; fd = ''; onlyUnreg = false; tab = 'all' }

  // ---- สถานะของเอกสาร ----
  function stOf(d) {
    if (d.docStatus === 'obsolete') return { k: 'obs', l: 'ยกเลิกใช้' }
    if (d.unreg) return { k: 'unreg', l: 'นอกทะเบียน' }
    if (d.missing) return { k: 'overdue', l: 'ไฟล์หาย' }
    if (d.openChange) return { k: 'in_progress', l: 'กำลังแก้ไข' }
    return { k: 'closed', l: 'ใช้งาน' }
  }

  // ---- แผงสรุป ----
  $: sel = selCode ? docs.find((d) => d.code === selCode) || null : null
  // จอแคบ (< 1200px) แผงเป็นลิ้นชักทับตาราง — รอสักครู่ก่อนเปิด เพื่อให้ดับเบิลคลิกเปิดเอกสารได้โดยคลิกที่สองไม่โดนลิ้นชัก
  let selTimer = null
  const narrow = () => typeof matchMedia === "function" && matchMedia("(max-width: 1199px)").matches
  function select(d) {
    clearTimeout(selTimer)
    if (narrow() && selCode !== d.code) selTimer = setTimeout(() => { registering = false; selCode = d.code }, 260)
    else { registering = false; selCode = d.code }
  }
  function openNow(d) { clearTimeout(selTimer); openDoc(d.code) }
  function openDoc(code) { dispatch('open', code) }
  function closePanel() { clearTimeout(selTimer); selCode = null; registering = false }
  function startRegister() { clearTimeout(selTimer); selCode = null; registering = true }
  function onRegistered(e) {
    registering = false
    selCode = e.detail?.code || null
    dispatch('registered', e.detail)
  }

  $: next = !sel ? null : nextOf(sel)
  function nextOf(d) {
    if (d.docStatus === 'obsolete') {
      const o = d.obsolete || {}
      return { tone: 'mut', label: 'สถานะ', items: [`ยกเลิกใช้แล้ว${o.reason ? ': ' + o.reason : ''}${o.by ? ' · โดย ' + o.by : ''}${o.at ? ' · ' + fmtWhen(o.at) : ''}`] }
    }
    const items = []
    if (d.unreg) items.push('ยังไม่อยู่ใน Master List — ผู้ควบคุมเอกสาร (DCC) ขึ้นทะเบียนรหัสนี้ถ้ายังใช้งาน หรือยกเลิกใช้ถ้าไม่ใช้แล้ว')
    if (d.missing) items.push('หาไฟล์ต้นฉบับไม่พบ — เปิดเอกสารแล้วแนบไฟล์ใหม่ผ่านคำขอแก้ไขเอกสาร (DCR)')
    if (d.openChange) {
      const c = d.openChange
      items.push(`มีคำขอแก้ไข ${c.refNo || ''} ${c.status === 'returned' ? 'ถูกส่งกลับให้แก้' : 'รออนุมัติ'}${c.newRev ? ' (ฉบับใหม่ ' + c.newRev + ')' : ''}${c.preparedName ? ' · ผู้จัดทำ ' + c.preparedName : ''} — เปิดเอกสารเพื่อดำเนินการต่อ`)
    }
    if (items.length) return { tone: 'act', label: 'ต้องดำเนินการ', items }
    return { tone: 'ok', label: 'ใช้งานอยู่', items: [`ฉบับ ${d.rev || '—'} · บังคับใช้ ${d.eff || '—'}`] }
  }

  function rowKey(k, d) {
    if (k.key === "Enter") { k.preventDefault(); openNow(d) }
    else if (k.key === ' ') { k.preventDefault(); select(d) }
  }
  function onKey(k) { if (k.key === 'Escape' && (sel || registering)) closePanel() }

  const SORTS = [['code', 'รหัส'], ['name', 'ชื่อเอกสาร'], ['deptName', 'แผนก'], ['eff', 'ฉบับ / บังคับใช้']]
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ทะเบียนเอกสาร</h1>
      <p class="pg-sub pg-flow">Master List เอกสารที่ใช้งาน · คลิกเพื่อดูสรุป ดับเบิลคลิกเพื่อเปิดเอกสาร</p>
    </div>
    {#if canRegister}<div class="pg-act"><button class="btn-pri" on:click={startRegister}><Icon name="plus" size={16} /> ขึ้นทะเบียนใหม่</button></div>{/if}
  </div>

  <div class="split {sel || registering ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} class:todo={k === 'todo'} title={k === 'all' || k === 'todo' ? '' : typeLabel(k)} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k] ?? 0}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัส หรือชื่อเอกสาร" aria-label="ค้นหาในทะเบียน" /></label>
        <select class="lsel" bind:value={fd} aria-label="แผนก">
          <option value="">ทุกแผนก</option>
          {#each DEPTS as dp}{#if deptCounts[dp] || fd === dp}<option value={dp}>{deptLabel(dp, docs)} ({deptCounts[dp] || 0})</option>{/if}{/each}
        </select>
        {#if onlyUnreg}<button class="rg-chip" on:click={() => (onlyUnreg = false)}>เฉพาะนอกทะเบียน <Icon name="x" size={13} /></button>{/if}
      </div>

      {#if !rows.length}
        <div class="empty-state !py-12">
          <Icon name={tab === 'todo' && !q && !fd ? 'check' : 'search'} size={38} stroke={1.5} />
          <p>{tab === 'todo' && !q && !fd ? 'ไม่มีเอกสารที่ต้องดำเนินการ' : 'ไม่พบเอกสารที่ตรงกับตัวกรอง'}</p>
          {#if hasFilter}<button class="btn-sec" on:click={clearFilters}>ล้างตัวกรองทั้งหมด</button>{/if}
        </div>
      {:else}
        <table class="dtable rg-table">
          <thead><tr>
            {#each SORTS as [k, l]}
              <th class={k === 'deptName' ? 'c-who' : ''} aria-sort={sortKey === k ? (sortAsc ? 'ascending' : 'descending') : 'none'}>
                <button class="rg-sort" class:on={sortKey === k} on:click={() => sortBy(k)}>{l}{#if sortKey === k}<Icon name={sortAsc ? 'chevron-up' : 'chevron-down'} size={13} />{/if}</button>
              </th>
            {/each}
            <th>สถานะ</th>
          </tr></thead>
          <tbody>
            {#each rows as d (d.code)}
              {@const st = stOf(d)}
              <tr class:sel={selCode === d.code} tabindex="0" aria-label="{d.code} {d.name}"
                on:click={() => select(d)} on:dblclick={() => openNow(d)} on:keydown={(k) => rowKey(k, d)}>
                <td class="c-ref"><span class="rg-tb t-{d.type}">{d.type}</span><span class="ref">{d.code}</span></td>
                <td class="c-title"><span class="t">{d.name}</span>{#if d.added || d.openChange}<span class="s">{#if d.added}เพิ่มจากหน้าเว็บ{/if}{#if d.added && d.openChange} · {/if}{#if d.openChange}คำขอ {d.openChange.refNo}{/if}</span>{/if}</td>
                <td class="c-who">{d.deptName || deptLabel(d.dept, docs)}</td>
                <td class="c-due">{d.rev || '—'}{#if d.versionCount > 1} <span class="rg-ver" title="มี {d.versionCount} เวอร์ชัน{d.lastAt ? ` · อัปเดต ${fmtWhen(d.lastAt)} โดย ${d.lastBy}` : ''}">#{d.latestVersion}</span>{/if} · {d.eff || '—'}</td>
                <td class="c-st"><span class="stp s-{st.k}">{st.l}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      <div class="rg-note">แสดง {rows.length} จาก {docs.length} เอกสาร</div>
    </section>

    {#if registering}
      <RegisterNew {docs} {me} on:cancel={() => (registering = false)} on:done={onRegistered} />
    {:else if sel}
      {@const st = stOf(sel)}
      <aside class="dpanel" aria-label="สรุปเอกสาร {sel.code}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref"><span class="rg-tb t-{sel.type}">{sel.type}</span> {sel.code} <span class="stp s-{st.k}">{st.l}</span></div>
            <h2>{sel.name}</h2>
            <p>{sel.deptName || deptLabel(sel.dept, docs)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          <div class="nextbox t-{next.tone}">
            <div class="nb-l">{next.label}</div>
            {#if next.items.length === 1}
              <div class="nb-t">{next.items[0]}</div>
            {:else}
              <ul class="rg-todo">{#each next.items as it}<li class="nb-t">{it}</li>{/each}</ul>
            {/if}
          </div>

          <div class="rg-facts">
            <div class="fld"><span class="fl">ประเภท</span><span class="rg-v">{sel.type} · {typeLabel(sel.type)}</span></div>
            <div class="fld"><span class="fl">แผนก</span><span class="rg-v">{sel.deptName || deptLabel(sel.dept, docs)}</span></div>
            <div class="fld"><span class="fl">ฉบับ (Revision)</span><span class="rg-v">{sel.rev || '—'}</span></div>
            <div class="fld"><span class="fl">วันที่บังคับใช้</span><span class="rg-v">{sel.eff || '—'}</span></div>
          </div>

          <details class="dsec">
            <summary>ไฟล์และประวัติในระบบ</summary>
            <div class="rg-facts">
              <div class="fld rg-wide"><span class="fl">ไฟล์ต้นฉบับ</span><span class="rg-v rg-file">{sel.file || '—'}{#if sel.missing} <span class="rg-miss">(ไม่พบไฟล์)</span>{/if}</span></div>
              <div class="fld"><span class="fl">เวอร์ชันในระบบ</span><span class="rg-v">{sel.versionCount || 1} เวอร์ชัน{#if sel.versionCount > 1} · ล่าสุด #{sel.latestVersion}{/if}</span></div>
              {#if sel.lastAt}<div class="fld"><span class="fl">อัปเดตล่าสุด</span><span class="rg-v">{fmtWhen(sel.lastAt)}{sel.lastBy ? ' · ' + sel.lastBy : ''}</span></div>{/if}
              <div class="fld rg-wide"><span class="fl">ทะเบียน</span><span class="rg-v">{sel.unreg ? 'นอกทะเบียน (ยังไม่อยู่ใน Master List)' : sel.added ? `เพิ่มจากหน้าเว็บ${sel.addedBy ? ' โดย ' + sel.addedBy : ''}${sel.addedAt ? ' · ' + fmtWhen(sel.addedAt) : ''}` : 'อยู่ใน Master List'}</span></div>
            </div>
          </details>
          <p class="fh">ดูเนื้อหา ประวัติฉบับ ส่งคำขอแก้ไข หรือยกเลิกใช้ ได้ในหน้าเอกสาร</p>
        </div>

        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ปิด</button>
          <button class="btn-pri" on:click={() => openDoc(sel.code)}><Icon name="file-text" size={16} /> เปิดเอกสาร</button>
        </footer>
      </aside>
    {/if}
  </div>
</div>
{#if sel || registering}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  .ltabs button.todo { color: var(--warn); }
  .ltabs button.todo.on { color: var(--warn); }
  .ltabs button.todo.on::after { background: var(--warn); }
  .rg-chip { display: inline-flex; align-items: center; gap: 4px; height: 38px; padding: 0 12px; border: 1px solid #F1D9A8; border-radius: 10px; background: #FDF3E1; color: var(--warn); font: inherit; font-size: 13.5px; cursor: pointer; }
  .rg-sort { display: inline-flex; align-items: center; gap: 3px; border: 0; background: none; padding: 0; font: inherit; color: inherit; cursor: pointer; }
  .rg-sort.on { color: var(--ink); }
  .rg-tb { display: inline-block; min-width: 30px; margin-right: 8px; padding: 1px 6px; border-radius: 5px; font-size: 11px; font-weight: 700; text-align: center; color: #fff; background: #64748B; vertical-align: 1px; }
  .rg-tb.t-QM { background: #1552A8; }
  .rg-tb.t-QP { background: #0F766E; }
  .rg-tb.t-WI { background: #B45309; }
  .rg-tb.t-FM { background: #7C3AED; }
  .dp-ref .rg-tb { margin-right: 0; }
  .rg-ver { font-size: 11.5px; color: var(--brand); background: var(--brand-light); padding: 0 6px; border-radius: 999px; }
  .rg-table .c-due { font-size: 13.5px; }
  .stp.s-unreg { background: #FDF3E1; color: var(--warn); }
  .stp.s-obs { background: #EEF0F3; color: var(--faint); text-decoration: line-through; }
  .rg-note { padding: 10px 14px; font-size: 12.5px; color: var(--faint); border-top: 1px solid var(--line); }
  .rg-facts { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
  .rg-wide { grid-column: 1 / -1; }
  .rg-v { font-size: 14px; color: var(--ink); line-height: 1.45; overflow-wrap: anywhere; }
  .rg-file { font-size: 13px; }
  .rg-miss { color: var(--danger); }
  .rg-todo { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 6px; }
  .dsec .rg-facts { margin-top: 2px; }
  @media (max-width: 760px) {
    .rg-tb { min-width: 0; }
    .rg-facts { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
  }
</style>
