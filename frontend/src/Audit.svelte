<script>
  // ดัชนีเอกสารควบคุมสำหรับ Auditor — ค้นหา กรองตามประเด็น/ประเภท/แผนก แล้วพิมพ์ (ปุ่มพิมพ์อยู่บนหัวหน้า)
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME, matchesQuery, typesOf, typeLabel } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let docs = []
  const dispatch = createEventDispatcher()

  $: TYPES = typesOf(docs)

  let q = '', issue = '', scope = '' // scope = 't:QP' | 'd:QC'
  let actions = []

  onMount(async () => { try { const x = await api.actions(); actions = Array.isArray(x) ? x : [] } catch (e) {} })

  // นับ CAR/DAR/PAR ที่ยังไม่ปิด ต่อรหัสเอกสาร
  $: openByDoc = actions.reduce((m, a) => {
    if (a.status !== 'closed' && a.docCode) m[a.docCode] = (m[a.docCode] || 0) + 1
    return m
  }, {})
  function issuesOf(d) {
    const list = []
    if (d.docStatus === 'obsolete') list.push({ t: 'ยกเลิกใช้', c: 'critical' })
    if (d.openChange) list.push({ t: `${d.openChange.refNo} รออนุมัติ`, c: 'warning' })
    if (d.unreg) list.push({ t: 'นอกทะเบียน', c: 'warning' })
    if (d.missing) list.push({ t: 'ไฟล์หาย', c: 'critical' })
    if (openByDoc[d.code]) list.push({ t: `CAR/DAR/PAR ค้าง ${openByDoc[d.code]}`, c: 'critical' })
    return list
  }

  // ตัวกรองประเด็น (แทนการ์ดสรุปเดิม — ตัวเลขอยู่ในตัวเลือก)
  $: ISSUES = [
    ['', 'ทุกสถานะ', () => true],
    ['issues', 'มีประเด็น', (d) => issuesOf(d).length > 0],
    ['ok', 'พร้อม (ไม่มีประเด็น)', (d) => issuesOf(d).length === 0],
    ['missing', 'ไฟล์หาย', (d) => d.missing],
    ['unreg', 'นอกทะเบียน', (d) => d.unreg],
    ['dcr', 'DCR รออนุมัติ', (d) => !!d.openChange],
    ['car', 'CAR/DAR/PAR ค้าง', (d) => !!openByDoc[d.code]],
    ['revised', 'มีการแก้ไข (>1 เวอร์ชัน)', (d) => (d.versionCount || 1) > 1],
  ]
  $: needle = q.trim().toLowerCase()
  $: inScope = (d) => !scope || (scope.startsWith('t:') ? d.type === scope.slice(2) : d.dept === scope.slice(2))
  $: base = docs.filter((d) => (matchesQuery(d, q) || (needle && (d.deptName || '').toLowerCase().includes(needle))) && inScope(d))
  $: counts = Object.fromEntries(ISSUES.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = base.filter((ISSUES.find(([k]) => k === issue) || ISSUES[0])[2])
  $: scopeLabel = !scope ? '' : scope.startsWith('t:') ? typeLabel(scope.slice(2)) : DEPTNAME[scope.slice(2)] || scope.slice(2)
  $: issueLabel = issue ? ISSUES.find(([k]) => k === issue)?.[1] : ''
  function clearFilters() { q = ''; issue = ''; scope = '' }
</script>

<section class="bx list-bx">
  <slot name="tabs" />
  <div class="ltools no-print">
    <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัส ชื่อเอกสาร หรือแผนก" aria-label="ค้นหาเอกสาร" /></label>
    <select class="lsel" bind:value={issue} aria-label="สถานะ">
      {#each ISSUES as [k, label]}<option value={k}>{label} ({counts[k]})</option>{/each}
    </select>
    <select class="lsel" bind:value={scope} aria-label="ประเภทหรือแผนก">
      <option value="">ทุกประเภท / ทุกแผนก</option>
      <optgroup label="ประเภท">{#each TYPES as t}<option value={'t:' + t}>{typeLabel(t)} ({t})</option>{/each}</optgroup>
      <optgroup label="แผนก">{#each DEPTS as dp}<option value={'d:' + dp}>{DEPTNAME[dp]}</option>{/each}</optgroup>
    </select>
  </div>

  <div class="ad-ptitle">ดัชนีเอกสารควบคุม ISO 9001:2015 — เตรียมตรวจประเมิน{#if scopeLabel} · {scopeLabel}{/if}{#if issueLabel} · {issueLabel}{/if} (แสดง {rows.length} รายการ)</div>
  <div class="ad-count no-print">
    แสดง {rows.length} จาก {docs.length} ฉบับ · มีประเด็น {counts.issues}
    {#if q || issue || scope}<button class="more-tg" on:click={clearFilters}><Icon name="x" size={14} /> ล้างตัวกรอง</button>{/if}
  </div>

  {#if !rows.length}
    <div class="empty-state !py-12"><Icon name="search" size={38} stroke={1.5} /><p>ไม่พบเอกสารที่ตรงกับตัวกรอง</p></div>
  {:else}
    <table class="dtable ad-t">
      <thead><tr><th>รหัส</th><th>ชื่อเอกสาร</th><th class="c-who">ฉบับ · บังคับใช้</th><th class="c-due">เวอร์ชัน</th><th>สถานะ</th></tr></thead>
      <tbody>
        {#each rows as d (d.code)}
          {@const iss = issuesOf(d)}
          <tr tabindex="0" title="เปิดดูเอกสาร" on:click={() => dispatch('open', d.code)} on:keydown={(k) => k.key === 'Enter' && dispatch('open', d.code)}>
            <td class="c-ref"><span class="ref">{d.code}</span></td>
            <td class="c-title"><span class="t">{d.name}</span><span class="s">{typeLabel(d.type)} · {d.deptName || d.dept || '—'}</span></td>
            <td class="c-who">{d.rev || '—'} · {d.eff || '—'}</td>
            <td class="c-due">{#if (d.versionCount || 1) > 1}#{d.latestVersion} ({d.versionCount}){:else}ต้นฉบับ{/if}</td>
            <td class="c-st">
              {#if iss.length}
                <span class="flags">{#each iss as x}<span class="stp s-{x.c}">{x.t}</span>{/each}</span>
              {:else}
                <span class="stp s-pass">พร้อม</span>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .stp.s-critical { background: #FDECEA; color: var(--danger); }
  .stp.s-warning { background: #FDF3E1; color: var(--warn); }
  .stp.s-pass { background: #E5F5EC; color: var(--ok); }
  .flags { display: inline-flex; flex-wrap: wrap; gap: 4px; justify-content: flex-end; }
  .ad-t .c-st { text-align: left; }
  .ad-t .c-ref .ref { color: var(--brand); }
  .ad-count { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; padding: 8px 14px; font-size: 13px; color: var(--mut); border-bottom: 1px solid var(--line); }
  .ad-count .more-tg { padding: 0; }
  .ad-ptitle { display: none; }
  @media print {
    .ad-ptitle { display: block; font-size: 15px; font-weight: 700; color: #000; margin-bottom: 8px; }
    .list-bx { border: 0; }
    .ad-t th { background: #eee !important; color: #000 !important; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
    .ad-t td { padding: 4px 6px; font-size: 10px; }
    .ad-t .stp { -webkit-print-color-adjust: exact; print-color-adjust: exact; font-size: 9px; }
  }
</style>
