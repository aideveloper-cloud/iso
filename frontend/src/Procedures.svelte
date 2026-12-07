<script>
  // เอกสารตามกระบวนการ: ตารางเอกสารของแผนกที่เลือก เรียงตามลำดับงาน
  //   ระเบียบปฏิบัติ (QP) → วิธีปฏิบัติงาน (WI) → แบบฟอร์ม (FM) · คลิก/Enter ที่แถว = เปิดเอกสาร
  //   ค้นหาได้ทุกแผนกในช่องเดียว (พิมพ์แล้วสลับเป็น "ทุกแผนก" ให้อัตโนมัติ ตัวเลขทางซ้ายบอกจำนวนที่พบ)
  import { createEventDispatcher } from 'svelte'
  import { typesOf, typeLabel, deptsOf, deptLabel, matchesQuery } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let docs = []
  export let jump = { n: 0, type: '', dept: '' }
  const dispatch = createEventDispatcher()

  let dept = 'all', tab = 'all', q = ''
  let sortKey = 'code', sortAsc = true

  let applied = 0
  $: if (jump.n && jump.n !== applied) {
    applied = jump.n
    dept = jump.dept || 'all'
    tab = jump.type || 'all'
    q = ''
  }

  // ลำดับกลุ่มตามการทำงาน + คำอธิบายสั้น ๆ ให้ผู้ใช้เข้าใจว่าแต่ละชั้นคืออะไร
  const STEP = {
    QM: [0, 'คู่มือคุณภาพ', 'นโยบายและภาพรวมระบบ'],
    QP: [1, 'ระเบียบปฏิบัติ', 'ภาพรวมกระบวนการ ใครทำอะไร เมื่อไร'],
    WI: [2, 'วิธีปฏิบัติงาน', 'ขั้นตอนละเอียดของแต่ละงาน / เครื่อง'],
    FM: [3, 'แบบฟอร์ม', 'ใบบันทึกที่ใช้ในกระบวนการ'],
  }
  const stepOf = (t) => STEP[t] || [9, typeLabel(t).replace(/\s*\(.*\)/, '') || t, '']
  const LEVEL = { QP: 0, WI: 1, FM: 2 }

  $: DEPTS = deptsOf(docs)
  $: needle = q.trim()
  $: hits = docs.filter((d) => matchesQuery(d, needle))
  $: deptCounts = DEPTS.reduce((m, dp) => { m[dp] = hits.filter((d) => d.dept === dp).length; return m }, {})
  $: navDepts = DEPTS.filter((dp) => docs.some((d) => d.dept === dp))
  $: inDept = hits.filter((d) => dept === 'all' || d.dept === dept)
  $: TYPES = typesOf(docs).filter((t) => docs.some((d) => d.type === t))
  $: typeCounts = Object.fromEntries(TYPES.map((t) => [t, inDept.filter((d) => d.type === t).length]))
  $: shownTypes = TYPES.filter((t) => typeCounts[t] || tab === t)
  $: rows = inDept.filter((d) => tab === 'all' || d.type === tab)

  const cmp = (a, b, k) => ((a[k] || '') + '').localeCompare((b[k] || '') + '', 'th', { numeric: true })
  $: groups = [...new Set(rows.map((d) => d.type))]
    .sort((a, b) => stepOf(a)[0] - stepOf(b)[0] || a.localeCompare(b))
    .map((t) => ({ t, items: rows.filter((d) => d.type === t).sort((a, b) => (sortAsc ? 1 : -1) * (cmp(a, b, sortKey) || cmp(a, b, 'code'))) }))

  function sortBy(k) { if (sortKey === k) sortAsc = !sortAsc; else { sortKey = k; sortAsc = true } }
  function pickDept(dp) { dept = dp; tab = 'all' }
  // เริ่มพิมพ์ค้นหา → ค้นทุกแผนก (ผู้ใช้ยังกดแผนกทางซ้ายเพื่อแคบลงได้)
  let wasSearching = false
  $: { const s = !!needle; if (s && !wasSearching) { dept = 'all'; tab = 'all' } wasSearching = s }
  $: hasFilter = !!(needle || dept !== 'all' || tab !== 'all')
  function clearFilters() { q = ''; dept = 'all'; tab = 'all' }

  function stOf(d) {
    if (d.docStatus === 'obsolete') return { k: 'obs', l: 'ยกเลิกใช้' }
    if (d.unreg) return { k: 'unreg', l: 'นอกทะเบียน' }
    if (d.missing) return { k: 'overdue', l: 'ไฟล์หาย' }
    if (d.openChange) return { k: 'in_progress', l: 'กำลังแก้ไข' }
    return { k: 'closed', l: 'ใช้งาน' }
  }
  const openDoc = (code) => dispatch('open', code)
  function rowKey(k, d) { if (k.key === 'Enter') { k.preventDefault(); openDoc(d.code) } }

  $: title = dept === 'all' ? (needle ? `ผลการค้นหา “${needle}”` : 'ทุกแผนก') : deptLabel(dept, docs)
  $: qpOfDept = dept !== 'all' ? docs.filter((d) => d.dept === dept && d.type === 'QP') : []
  $: SORTS = [['code', 'รหัส'], ['name', 'ชื่อเอกสาร'], ...(dept === 'all' ? [['deptName', 'แผนก']] : []), ['eff', 'ฉบับ / บังคับใช้']]
  $: ncol = SORTS.length + 1
</script>

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">เอกสารตามกระบวนการ</h1>
      <p class="pg-sub pg-flow">เลือกแผนกจากเมนูหรือช่องแผนก ดูระเบียบปฏิบัติ → วิธีปฏิบัติงาน → แบบฟอร์ม ของกระบวนการนั้น · คลิกแถวเพื่อเปิดเอกสาร</p>
    </div>
  </div>

  <section class="bx pc-box">
    <div>
      <div class="pc-main">
        <header class="bx-h">
          <h2 class="min-w-0">{title}</h2>
          <span class="pc-tot">{inDept.length} เอกสาร</span>
          {#if qpOfDept.length === 1 && !needle}<p class="pc-proc">กระบวนการหลัก: <button class="pc-link" on:click={() => openDoc(qpOfDept[0].code)}>{qpOfDept[0].code} {qpOfDept[0].name}</button></p>{/if}
        </header>
        <div class="ltabs" role="tablist">
          <button role="tab" aria-selected={tab === 'all'} class:on={tab === 'all'} on:click={() => (tab = 'all')}>ทั้งหมด <span class="lt-n">{inDept.length}</span></button>
          {#each shownTypes as t}
            <button role="tab" aria-selected={tab === t} class:on={tab === t} title={typeLabel(t)} on:click={() => (tab = t)}>{stepOf(t)[1]} <span class="lt-n">{typeCounts[t] || 0}</span></button>
          {/each}
        </div>
        <div class="ltools">
          <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัสหรือชื่อเอกสาร (ทุกแผนก)" aria-label="ค้นหาเอกสาร" on:keydown={(e) => e.key === 'Escape' && (q = '')} /></label>
          <select class="lsel" bind:value={dept} on:change={() => (tab = 'all')} aria-label="แผนก">
            <option value="all">ทุกแผนก ({hits.length})</option>
            {#each navDepts as dp (dp)}<option value={dp}>{deptLabel(dp, docs)} ({deptCounts[dp] || 0})</option>{/each}
          </select>
          {#if hasFilter}<button class="btn-sec" on:click={clearFilters}><Icon name="x" size={14} /> ล้าง</button>{/if}
        </div>

        {#if !rows.length}
          <div class="empty-state !py-12">
            <Icon name="search" size={38} stroke={1.5} />
            <p>{needle ? `ไม่พบเอกสารที่ตรงกับ “${needle}”` : 'ไม่มีเอกสารในหมวดนี้'}</p>
            {#if hasFilter}<button class="btn-sec" on:click={clearFilters}>ล้างตัวกรองทั้งหมด</button>{/if}
          </div>
        {:else}
          <table class="dtable pc-table">
            <thead><tr>
              {#each SORTS as [k, l]}
                <th class={k === 'deptName' ? 'c-who' : ''} aria-sort={sortKey === k ? (sortAsc ? 'ascending' : 'descending') : 'none'}>
                  <button class="pc-sort" class:on={sortKey === k} on:click={() => sortBy(k)}>{l}{#if sortKey === k}<Icon name={sortAsc ? 'chevron-up' : 'chevron-down'} size={13} />{/if}</button>
                </th>
              {/each}
              <th>สถานะ</th>
            </tr></thead>
            <tbody>
              {#each groups as g (g.t)}
                {@const s = stepOf(g.t)}
                <tr class="pc-grp"><td colspan={ncol}>
                  <span class="pc-tb t-{g.t}">{g.t}</span><b>{s[1]}</b>{#if s[2]}<span class="pc-gd"> · {s[2]}</span>{/if}<span class="pc-gn">{g.items.length}</span>
                </td></tr>
                {#each g.items as d (d.code)}
                  {@const st = stOf(d)}
                  <tr tabindex="0" aria-label="{d.code} {d.name}" on:click={() => openDoc(d.code)} on:keydown={(k) => rowKey(k, d)}>
                    <td class="c-ref"><span class="pc-ind lv-{tab === 'all' ? (LEVEL[d.type] ?? 0) : 0}"></span><span class="ref">{d.code}</span></td>
                    <td class="c-title"><span class="t">{d.name}</span>{#if d.missing}<span class="s pc-warn">ไม่พบไฟล์ต้นฉบับ — เปิดเอกสารแล้วอัปโหลดเวอร์ชันใหม่</span>{:else if d.openChange}<span class="s">คำขอแก้ไข {d.openChange.refNo || ''}</span>{/if}</td>
                    {#if dept === 'all'}<td class="c-who">{d.deptName || deptLabel(d.dept, docs)}</td>{/if}
                    <td class="c-due">{d.rev || '—'}{#if d.versionCount > 1} <span class="pc-ver" title="มี {d.versionCount} เวอร์ชัน">#{d.latestVersion}</span>{/if} · {d.eff || '—'}</td>
                    <td class="c-st"><span class="stp s-{st.k}">{st.l}</span></td>
                  </tr>
                {/each}
              {/each}
            </tbody>
          </table>
        {/if}
        <div class="pc-note">แสดง {rows.length} จาก {docs.length} เอกสาร · แก้ไขเอกสารผ่านคำขอแก้ไข (DCR) ในหน้าเอกสาร</div>
      </div>
    </div>
  </section>
</div>

<style>
  .pc-box { overflow: hidden; }
  .pc-main { min-width: 0; }
  .pc-tot { font-size: 13px; color: var(--mut); }
  .pc-proc { flex-basis: 100%; margin: 0; font-size: 13px; color: var(--mut); }
  .pc-link { border: 0; background: none; padding: 0; font: inherit; color: var(--brand); cursor: pointer; text-align: left; }
  .pc-link:hover { text-decoration: underline; }
  .pc-sort { display: inline-flex; align-items: center; gap: 3px; border: 0; background: none; padding: 0; font: inherit; color: inherit; cursor: pointer; }
  .pc-sort.on { color: var(--ink); }
  .pc-table tbody tr.pc-grp { cursor: default; background: #F8FAFC; }
  .pc-table tbody tr.pc-grp td { padding: 9px 14px; font-size: 13px; color: var(--ink); }
  .pc-gd { color: var(--mut); }
  .pc-gn { margin-left: 8px; padding: 0 7px; border-radius: 999px; background: #fff; border: 1px solid var(--line); font-size: 12px; color: var(--mut); }
  .pc-tb { display: inline-block; min-width: 30px; margin-right: 8px; padding: 1px 6px; border-radius: 5px; font-size: 11px; font-weight: 700; text-align: center; color: #fff; background: #64748B; vertical-align: 1px; }
  .pc-tb.t-QM { background: #1552A8; }
  .pc-tb.t-QP { background: #0F766E; }
  .pc-tb.t-WI { background: #B45309; }
  .pc-tb.t-FM { background: #7C3AED; }
  .pc-ind { display: inline-block; vertical-align: middle; }
  .pc-ind.lv-1, .pc-ind.lv-2 { width: 14px; height: 10px; margin-right: 6px; border-left: 1.5px solid #CBD5E1; border-bottom: 1.5px solid #CBD5E1; border-bottom-left-radius: 4px; transform: translateY(-4px); }
  .pc-ind.lv-2 { margin-left: 18px; }
  .pc-warn { color: var(--danger) !important; }
  .pc-ver { font-size: 11.5px; color: var(--brand); background: var(--brand-light); padding: 0 6px; border-radius: 999px; }
  .pc-table .c-due { font-size: 13.5px; }
  .stp.s-unreg { background: #FDF3E1; color: var(--warn); }
  .stp.s-obs { background: #EEF0F3; color: var(--faint); text-decoration: line-through; }
  .pc-note { padding: 10px 14px; font-size: 12.5px; color: var(--faint); border-top: 1px solid var(--line); }

  @media (max-width: 760px) {
    .pc-table tbody tr.pc-grp { display: block !important; padding: 8px 12px; }
    .pc-table tbody tr.pc-grp td { padding: 0; }
    .pc-ind { display: none; }
    .pc-gd { display: none; }
  }
</style>
