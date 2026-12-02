<script>
  import { fmtWhen } from './lib/changeNote.js'
  import { createEventDispatcher } from 'svelte'
  import { typesOf, typeLabel, deptsOf, deptLabel, matchesQuery, sortByField } from './lib/const.js'
  import RegisterNew from './RegisterNew.svelte'
  import Icon from './Icon.svelte'
  export let docs = []
  export let jump = { n: 0, type: '', dept: '', unreg: false }
  export let me = null
  $: canRegister = ['approver', 'admin'].includes(me?.role)
  let registering = false
  const dispatch = createEventDispatcher()

  $: TYPES = typesOf(docs)
  $: DEPTS = deptsOf(docs)

  let q = '', activeType = 'all', fd = '', groupBy = 'type', sortKey = 'code', sortAsc = true
  let onlyUnreg = false
  let applied = 0
  $: if (jump.n && jump.n !== applied) {
    applied = jump.n
    activeType = jump.type || 'all'
    fd = jump.dept || ''
    onlyUnreg = !!jump.unreg
    q = ''
  }

  function sortBy(k) { if (sortKey === k) sortAsc = !sortAsc; else { sortKey = k; sortAsc = true } }
  function clearFilters() { q = ''; activeType = 'all'; fd = ''; onlyUnreg = false }
  const sortRows = (rows) => sortByField(rows, sortKey, sortAsc)

  // จำนวนตามประเภท (จากทั้งหมด)
  $: typeCounts = TYPES.reduce((m, t) => { m[t] = docs.filter((d) => d.type === t).length; return m }, {})
  // จำนวนตามแผนก (ตามประเภทที่เลือกอยู่)
  $: deptBase = docs.filter((d) => activeType === 'all' || d.type === activeType)
  $: deptCounts = DEPTS.reduce((m, dp) => { m[dp] = deptBase.filter((d) => d.dept === dp).length; return m }, {})

  $: filtered = docs.filter((d) =>
    matchesQuery(d, q) &&
    (activeType === 'all' || d.type === activeType) &&
    (!fd || d.dept === fd) &&
    (!onlyUnreg || d.unreg))

  // จัดกลุ่มตามแกนที่เลือก
  $: groups = groupBy === 'type'
    ? TYPES.filter((t) => activeType === 'all' || activeType === t)
        .map((t) => ({ key: t, kind: 'type', label: typeLabel(t), items: sortRows(filtered.filter((d) => d.type === t)) }))
        .filter((g) => g.items.length)
    : DEPTS
        .map((dp) => ({ key: dp, kind: 'dept', label: deptLabel(dp, docs), items: sortRows(filtered.filter((d) => d.dept === dp)) }))
        .filter((g) => g.items.length)

  function rowClass(d) {
    return ['clickrow', d.unreg && 'unreg', d.missing && 'missing'].filter(Boolean).join(' ')
  }
  const hasFilter = () => q || activeType !== 'all' || fd || onlyUnreg
  function openDoc(code) { dispatch('open', code) }
</script>

<!-- แท็บประเภทเอกสาร -->
<div class="type-tabs">
  <button class="type-tab {activeType === 'all' ? 'active' : ''}" on:click={() => (activeType = 'all')}>
    <Icon name="files" size={15} /> ทั้งหมด <span class="tt-n">{docs.length}</span>
  </button>
  {#each TYPES as t}
    <button class="type-tab t-{t} {activeType === t ? 'active' : ''}" on:click={() => (activeType = t)}>
      <span class="tag {t}">{t}</span> {typeLabel(t)} <span class="tt-n">{typeCounts[t]}</span>
    </button>
  {/each}
</div>

<!-- แถวเครื่องมือ: ค้นหา + จัดกลุ่มตาม -->
<div class="controls">
  <div class="search-wrap"><span class="search-ic"><Icon name="search" size={16} /></span><input placeholder="ค้นหา รหัส หรือ ชื่อเอกสาร..." bind:value={q} /></div>
  <div class="groupby">
    <span class="gb-label">จัดกลุ่มตาม</span>
    <button class="gb-btn {groupBy === 'type' ? 'active' : ''}" on:click={() => (groupBy = 'type')}>ประเภท</button>
    <button class="gb-btn {groupBy === 'dept' ? 'active' : ''}" on:click={() => (groupBy = 'dept')}>แผนก</button>
  </div>
  <label class="issue-toggle"><input type="checkbox" bind:checked={onlyUnreg} /> นอกทะเบียน</label>
  {#if hasFilter()}<button class="clearbtn inline-flex items-center gap-1.5" on:click={clearFilters}><Icon name="x" size={14} /> ล้างตัวกรอง</button>{/if}
  {#if canRegister}<button class="mbtn accent inline-flex items-center gap-1.5 ml-auto" on:click={() => (registering = true)}><Icon name="plus" size={14} /> ขึ้นทะเบียนเอกสารใหม่</button>{/if}
</div>

{#if registering}
  <RegisterNew {docs} {me} on:cancel={() => (registering = false)} on:done={(e) => { registering = false; dispatch('registered', e.detail) }} />
{/if}

<!-- ชิปกรองแผนก -->
<div class="dept-chips">
  <button class="dept-chip {fd === '' ? 'active' : ''}" on:click={() => (fd = '')}>ทุกแผนก <span class="dc-n">{deptBase.length}</span></button>
  {#each DEPTS as dp}
    {#if deptCounts[dp]}
      <button class="dept-chip {fd === dp ? 'active' : ''}" on:click={() => (fd = fd === dp ? '' : dp)}>{deptLabel(dp, docs)} <span class="dc-n">{deptCounts[dp]}</span></button>
    {/if}
  {/each}
</div>

<!-- กลุ่มเอกสาร -->
{#each groups as g (g.key)}
  <div class="doc-group">
    <div class="dg-head {g.kind === 'type' ? 't-' + g.key : 'dept'}">
      {#if g.kind === 'type'}<span class="tag {g.key}">{g.key}</span>{:else}<Icon name="folder" size={16} />{/if}
      <span class="dg-title">{g.label}</span>
      <span class="dg-count">{g.items.length} เอกสาร</span>
    </div>
    <div class="dg-table">
      <table>
        <thead><tr>
          <th on:click={() => sortBy('code')}>รหัส</th>
          <th on:click={() => sortBy('name')}>ชื่อเอกสาร</th>
          {#if groupBy !== 'type'}<th on:click={() => sortBy('type')}>ประเภท</th>{/if}
          {#if groupBy !== 'dept'}<th on:click={() => sortBy('deptName')}>แผนก</th>{/if}
          <th on:click={() => sortBy('rev')}>ฉบับ</th>
          <th on:click={() => sortBy('eff')}>บังคับใช้</th>
          <th>ไฟล์</th>
        </tr></thead>
        <tbody>
          {#each g.items as d (d.code)}
            <tr class={rowClass(d)} on:click={() => openDoc(d.code)}>
              <td class="code">{d.code}{#if d.added} <span class="badge b-mut text-[9px]" title="ขึ้นทะเบียนจากหน้าเว็บโดย {d.addedBy}">เพิ่มใหม่</span>{/if}{#if d.unreg} <span class="badge b-mut text-[9px]">นอกทะเบียน</span>{/if}{#if d.missing} <span class="badge b-mut text-[9px]">ไฟล์หาย</span>{/if}</td>
              <td>{d.name}{#if d.missing}<br /><span class="dupwarn inline-flex items-center gap-1"><Icon name="alert-triangle" size={12} /> ต้นฉบับหาย — อัปโหลดเวอร์ชันใหม่เข้าสู่ระบบ</span>{/if}</td>
              {#if groupBy !== 'type'}<td><span class="tag {d.type}" title="กรองตามประเภท {d.type}" on:click|stopPropagation={() => (activeType = d.type)}>{d.type}</span></td>{/if}
              {#if groupBy !== 'dept'}<td class="dept-cell" title="กรองตามแผนก" on:click|stopPropagation={() => (fd = d.dept)}>{d.deptName}</td>{/if}
              <td>{d.rev}</td><td>{d.eff}</td>
              <td><button class="open inline-flex items-center gap-1.5" on:click|stopPropagation={() => openDoc(d.code)} title={d.file}><Icon name="eye" size={14} /> เปิดดู</button>{#if d.versionCount > 1}<span class="verpill" title="มี {d.versionCount} เวอร์ชัน">#{d.latestVersion}</span>{#if d.lastAt}<div class="ver-last">อัปเดต {fmtWhen(d.lastAt)}<br />โดย {d.lastBy}</div>{/if}{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
{/each}

{#if !filtered.length}
  <div class="empty-state">
    <Icon name="search" size={38} stroke={1.5} />
    <p>ไม่พบเอกสารที่ตรงกับตัวกรอง</p>
    {#if hasFilter()}<button class="mbtn gh" on:click={clearFilters}>ล้างตัวกรองทั้งหมด</button>{/if}
  </div>
{/if}

<div class="note">แสดง {filtered.length} จาก {docs.length} เอกสาร · {groups.length} {groupBy === 'type' ? 'ประเภท' : 'แผนก'}</div>
