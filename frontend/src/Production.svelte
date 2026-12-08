<script>
  // สต็อกและสถานะการสั่งผลิต — ดึงจาก Google Sheets "รายงานสถานะการสั่งผลิต" (อ่านอย่างเดียว แก้ที่ชีต)
  import { onMount, onDestroy } from 'svelte'
  import { api } from './lib/api.js'
  import Icon from './Icon.svelte'

  let data = null
  let fetchedAt = ''
  let warning = ''
  let error = ''
  let loading = false
  let cur = 0
  let q = ''
  let onlyIssue = false
  let timer

  async function load(refresh = false) {
    loading = true
    error = ''
    try {
      const r = await api.productionSheet(refresh)
      if (r.error) throw new Error(r.error)
      data = r.data
      fetchedAt = r.fetchedAt
      warning = r.warning || ''
      if (cur >= (data.tabs || []).length) cur = 0
    } catch (e) {
      error = e.message || 'ดึงข้อมูลไม่ได้'
    }
    loading = false
  }
  onMount(() => { load(); timer = setInterval(() => load(), 5 * 60 * 1000) })
  onDestroy(() => clearInterval(timer))

  $: tabs = data?.tabs || []
  $: tab = tabs[cur]
  $: cols = tab?.columns || []
  $: statusIdx = cols.findIndex((c) => c === 'สถานะ')
  $: problemIdx = cols.findIndex((c) => c === 'ปัญหา')
  // ระดับสถานะ: bad = ขาดแคลน/มีปัญหา · ok = สำเร็จ/พร้อม · run = อื่น ๆ (กำลังทำ)
  function level(row) {
    const s = statusIdx >= 0 ? row.cells[statusIdx] || '' : ''
    if (problemIdx >= 0 && row.cells[problemIdx]?.trim() && !/สำเร็จ|ส่งแล้ว/.test(s)) return 'bad'
    if (/ขาด|ยกเลิก|ล่าช้า|เลย/.test(s)) return 'bad'
    if (/สำเร็จ|พร้อม|ส่งแล้ว|เสร็จ/.test(s)) return 'ok'
    return s.trim() ? 'run' : ''
  }
  $: ql = q.trim().toLowerCase()
  // ค้นหา: แสดงหัวกลุ่มเฉพาะเมื่อมีรายการในกลุ่มตรงคำค้น
  $: shown = (() => {
    const rows = tab?.rows || []
    if (!ql && !onlyIssue) return rows
    const out = []
    let grp = null
    for (const r of rows) {
      if (r.group) { grp = r; continue }
      const hit = (!ql || r.cells.join(' ').toLowerCase().includes(ql)) && (!onlyIssue || level(r) === 'bad')
      if (hit) { if (grp) { out.push(grp); grp = null } out.push(r) }
    }
    return out
  })()
  $: issues = (tab?.rows || []).filter((r) => !r.group && level(r) === 'bad').length
  $: count = (tab?.rows || []).filter((r) => !r.group).length
  const fmt = (iso) => (iso ? new Date(iso).toLocaleString('th-TH', { dateStyle: 'medium', timeStyle: 'short' }) : '')
  const tabIssues = (t) => {
    const si = t.columns.indexOf('สถานะ'), pi = t.columns.indexOf('ปัญหา')
    return t.rows.filter((r) => {
      if (r.group) return false
      const s = si >= 0 ? r.cells[si] || '' : ''
      return (pi >= 0 && r.cells[pi]?.trim() && !/สำเร็จ|ส่งแล้ว/.test(s)) || /ขาด|ยกเลิก|ล่าช้า|เลย/.test(s)
    }).length
  }
  // คอลัมน์ข้อความยาว (รายการ/ลูกค้า/หมายเหตุ) ให้กว้างพอ ไม่หักบรรทัดถี่
  $: wide = cols.map((_, i) => (tab?.rows || []).some((r) => !r.group && (r.cells[i] || '').length > 24))
  const numeric = (c) => /^-?[\d,]+(\.\d+)?$/.test(c.trim())
</script>

<div class="ps">
  <div class="ps-head">
    <div>
      <div class="ps-title">{data?.title || 'สต็อกและสถานะการสั่งผลิต'}</div>
      <div class="ps-sub">
        ข้อมูลจาก Google Sheets · ดูอย่างเดียว แก้ไขที่ชีต
        {#if fetchedAt}· ดึงล่าสุด {fmt(fetchedAt)}{/if}
      </div>
    </div>
    <div class="ps-act">
      <button class="btn-sec" id="ps-refresh" on:click={() => load(true)} disabled={loading}>{loading ? 'กำลังดึง…' : 'ดึงใหม่'}</button>
      {#if data?.url}
        <a class="btn-sec" href={data.url} target="_blank" rel="noopener"><Icon name="external-link" size={16} /> เปิดใน Google Sheets</a>
      {/if}
    </div>
  </div>

  {#if warning}<div class="ps-warn">{warning}</div>{/if}
  {#if error}<div class="ps-err">{error}</div>{/if}

  {#if tabs.length}
    <div class="ps-tabs" role="tablist">
      {#each tabs as t, i}
        <button role="tab" class:on={i === cur} aria-selected={i === cur} on:click={() => { cur = i; q = ''; onlyIssue = false }}>
          {t.name}
          {#if tabIssues(t)}<span class="pill warn">{tabIssues(t)}</span>{/if}
        </button>
      {/each}
    </div>

    {#if tab}
      <div class="ps-bar">
        <input type="search" placeholder="ค้นหา รายการ / ลูกค้า / รหัส…" bind:value={q} id="ps-q" />
        {#if statusIdx >= 0 || problemIdx >= 0}
          <label class="ps-chk"><input type="checkbox" bind:checked={onlyIssue} /> เฉพาะที่ขาดแคลน/มีปัญหา ({issues})</label>
        {/if}
        <span class="ps-meta">
          {count} รายการ
          {#if tab.updated} · {tab.updated}{/if}
          {#each tab.notes as n} · {n}{/each}
        </span>
      </div>

      {#if cols.length}
        <div class="ps-wrap">
          <table class="ps-table">
            <thead><tr>{#each cols as c, i}<th class:wide={wide[i]}>{c}</th>{/each}</tr></thead>
            <tbody>
              {#each shown as r}
                {#if r.group}
                  <tr class="grp"><td colspan={cols.length}>{r.cells[0]}</td></tr>
                {:else}
                  <tr class={level(r)}>
                    {#each r.cells as c, i}
                      <td class:num={numeric(c)} class:st={i === statusIdx} class:pb={i === problemIdx && c.trim()}>{c}</td>
                    {/each}
                  </tr>
                {/if}
              {:else}
                <tr><td colspan={cols.length} class="empty">ไม่พบรายการ</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <div class="empty">แท็บนี้ไม่มีตารางที่อ่านได้</div>
      {/if}
    {/if}
  {:else if loading}
    <div class="empty">กำลังดึงข้อมูลจาก Google Sheets…</div>
  {/if}
</div>

<style>
  .ps { display: flex; flex-direction: column; gap: 12px; }
  .ps-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; flex-wrap: wrap; }
  .ps-title { font-size: 18px; font-weight: 600; }
  .ps-sub { font-size: 13px; color: var(--mut); margin-top: 2px; }
  .ps-act { display: flex; gap: 8px; }
  .ps-act a { text-decoration: none; }
  .ps-warn { background: #FDF3DE; color: var(--warn); padding: 8px 12px; border-radius: 8px; font-size: 13px; }
  .ps-err { background: #FDECEC; color: var(--danger); padding: 8px 12px; border-radius: 8px; font-size: 13px; }
  .ps-tabs { display: flex; gap: 6px; flex-wrap: wrap; }
  .ps-tabs button { border: 1px solid var(--line); background: #fff; border-radius: 999px; padding: 6px 14px; font: inherit; font-size: 13.5px; cursor: pointer; display: inline-flex; gap: 6px; align-items: center; color: var(--ink); }
  .ps-tabs button.on { background: var(--brand); border-color: var(--brand); color: #fff; }
  .ps-bar { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .ps-bar input[type='search'] { height: 38px; border: 1px solid var(--line); border-radius: 10px; padding: 0 12px; font: inherit; min-width: 260px; flex: 0 1 360px; }
  .ps-chk { font-size: 13.5px; display: inline-flex; gap: 6px; align-items: center; cursor: pointer; }
  .ps-meta { font-size: 12.5px; color: var(--mut); }
  .ps-wrap { overflow: auto; max-height: calc(100vh - 260px); border: 1px solid var(--line); border-radius: 10px; background: #fff; }
  .ps-table { border-collapse: collapse; width: 100%; font-size: 13px; }
  .ps-table th { position: sticky; top: 0; background: var(--canvas); text-align: left; font-weight: 600; padding: 8px 10px; border-bottom: 1px solid var(--line); white-space: nowrap; z-index: 1; }
  .ps-table th.wide { min-width: 240px; }
  .ps-table td { padding: 6px 10px; border-bottom: 1px solid var(--line); vertical-align: top; }
  .ps-table td.num { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .ps-table tr.grp td { background: #F4F6F8; font-weight: 600; }
  .ps-table tr.bad td.st, .ps-table td.pb { color: var(--danger); font-weight: 600; }
  .ps-table tr.ok td.st { color: #15803D; }
  .ps-table tr.run td.st { color: var(--warn); }
  .empty { color: var(--mut); padding: 16px; text-align: center; }
</style>
