<script>
  // ตรวจติดตามคุณภาพภายใน (ISO 9001:2015 ข้อ 9.2): ตารางการตรวจของปี + แท็บสถานะ + แผงขวา
  //   วางแผน → ตรวจ (checklist ตามข้อกำหนด) → รายงาน (ลงนาม PIN) → ติดตามปิด (CAR ปิดครบ)
  //   วางแผนใหม่ในแผงขวาเดียวกัน · ความครอบคลุมข้อกำหนดของปีพับไว้ใต้ตาราง
  import { onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTNAME } from './lib/const.js'
  import { fmtDate } from './lib/changeNote.js'
  import IaDetail from './IaDetail.svelte'
  import IaPlanForm from './IaPlanForm.svelte'
  import Icon from './Icon.svelte'

  export let me = null
  export let docs = []
  export let refresh = 0
  export let focus = '' // เลขที่การตรวจที่ต้องเปิดทันที (จากงานของฉัน/กระดิ่ง)

  const STATUS = { planned: 'วางแผน', in_progress: 'กำลังตรวจ', reported: 'รอปิด CAR', closed: 'เสร็จแล้ว', cancelled: 'ยกเลิก' }
  const TABS = [
    ['in_progress', 'กำลังตรวจ', (a) => a.status === 'in_progress'],
    ['planned', 'วางแผน', (a) => a.status === 'planned'],
    ['reported', 'รอปิด CAR', (a) => a.status === 'reported'],
    ['closed', 'เสร็จแล้ว', (a) => a.status === 'closed'],
    ['all', 'ทั้งหมด', () => true],
  ]

  let data = null, err = '', loading = true, year = null, q = '', tab = 'in_progress', firstLoad = true
  let openId = null, creating = false, dialogOpen = false

  async function load() {
    loading = true; err = ''
    try { data = await api.iaList(year); year = data.year } catch (e) { err = 'โหลดไม่สำเร็จ: ' + e.message }
    loading = false
    if (!data) return
    if (firstLoad) { firstLoad = false; tab = (TABS.find(([k, , fn]) => k !== 'all' && data.audits.some(fn)) || TABS[4])[0] }
    if (focus) {
      const f = focus
      const a = data.audits.find((x) => x.refNo === f)
      const fy = +(f.match(/^IA-(\d{4})-/)?.[1] || 0)
      if (a) { focus = ''; tab = (TABS.find(([, , fn]) => fn(a)) || TABS[4])[0]; openDetail(a) }
      else if (fy && fy !== year) { year = fy; load() } // การตรวจของปีอื่น → โหลดปีนั้น
      else focus = ''
    }
  }
  onMount(load)
  let lastRefresh = refresh
  $: if (refresh !== lastRefresh) { lastRefresh = refresh; load() }

  $: audits = data?.audits || []
  $: years = data ? [...new Set([data.year, ...data.years, (data.year || 0) + 1])].sort((a, b) => b - a) : []
  $: needle = q.trim().toLowerCase()
  $: base = audits.filter((a) => !needle || [a.refNo, a.title, a.leadName, ...a.depts.map((d) => DEPTNAME[d] || d), ...a.clauses].some((s) => (s || '').toLowerCase().includes(needle)))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = base.filter((TABS.find(([k]) => k === tab) || TABS[4])[2])
  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  const late = (a) => a.status === 'planned' && a.plannedDate && a.plannedDate < today()
  const nc = (a) => a.summaryCounts.minor + a.summaryCounts.major

  // ภาพรวมปี
  $: covered = data ? data.coverage.filter((c) => c.audits.length).length : 0
  $: missing = data ? data.coverage.filter((c) => !c.audits.length) : []
  $: live = audits.filter((a) => a.status !== 'cancelled')
  $: ncTotal = live.reduce((n, a) => n + nc(a), 0)
  $: carOpen = live.reduce((n, a) => n + a.openCars, 0)
  $: topClauses = data ? [...new Set(data.coverage.map((c) => c.clause.split('.')[0]))] : []

  function openDetail(a) { creating = false; openId = a.id }
  function closePanel() { openId = null; creating = false }

  // ---- วางแผนใหม่ (ผู้อนุมัติขึ้นไป) ----
  let form = null, errs = {}, saving = false, formErr = '', planForm, more = false
  function openCreate() {
    // เลือกข้อกำหนดที่ยังไม่อยู่ในแผนปีนี้ไว้ให้เลย (ถ้าครบแล้วเลือกทั้งหมด) — กดเอาออกได้
    const todo = data.coverage.filter((c) => !c.audits.length).map((c) => c.clause)
    form = { title: '', year: data.year, clauses: todo.length ? todo : data.coverage.map((c) => c.clause), depts: [], criteria: 'ISO 9001:2015 และระเบียบปฏิบัติของบริษัท',
      plannedDate: '', leadCode: data.auditors.some((a) => a.code === me?.empCode) ? me.empCode : '', team: [], auditeeCode: '', auditeeName: '' }
    errs = {}; formErr = ''; more = false
    openId = null; creating = true
    setTimeout(() => planForm?.focusField('title'), 50)
  }
  async function create() {
    errs = {}
    if (!form.title.trim()) errs.title = 'กรุณาตั้งชื่อการตรวจ'
    else if (!form.leadCode) errs.leadCode = 'เลือกหัวหน้าผู้ตรวจ'
    else if (!form.clauses.length) errs.clauses = 'เลือกข้อกำหนดอย่างน้อย 1 ข้อ'
    const k = Object.keys(errs)[0]
    if (k) { planForm?.focusField(k); return }
    saving = true; formErr = ''
    const { auditeeName, ...fields } = form
    const r = await api.iaCreate({ ...fields, year: Number(fields.year) || data.year, team: fields.team.filter((c) => c !== fields.leadCode) })
    saving = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    creating = false
    if (r.body.year && r.body.year !== year) year = r.body.year
    await load()
    tab = 'planned'
    openId = r.body.id
  }

  function onKey(k) { if (k.key === 'Escape' && !dialogOpen && (openId || creating)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ตรวจติดตามภายใน</h1>
      <p class="pg-sub pg-flow">วางแผน → ตรวจตาม checklist → ลงนามรายงาน → ติดตามปิด CAR</p>
    </div>
    {#if data?.canPlan}<div class="pg-act"><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> วางแผนการตรวจ</button></div>{/if}
  </div>

  <div class="split ia-split {openId || creating ? 'has-panel' : ''}">
    <div class="ia-left">
      <section class="bx list-bx">
        <div class="ltabs" role="tablist">
          {#each TABS as [k, label]}
            <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k] ?? 0}</span></button>
          {/each}
        </div>
        <div class="ltools">
          <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาเลขที่ ชื่อการตรวจ แผนก ผู้ตรวจ" aria-label="ค้นหาการตรวจ" /></label>
          <select class="lsel ia-year" bind:value={year} on:change={() => { closePanel(); load() }} aria-label="ปี พ.ศ.">
            {#each years as y}<option value={y}>ปี {y}</option>{/each}
          </select>
        </div>

        {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
        {#if loading && !data}
          <div class="loadwrap !py-10"><span class="spin"></span></div>
        {:else if !rows.length}
          <div class="empty-state !py-12"><Icon name="list-checks" size={38} stroke={1.5} />
            <p>{needle ? 'ไม่พบการตรวจที่ตรงกับคำค้น' : audits.length ? 'ไม่มีการตรวจในแท็บนี้' : `ยังไม่มีแผนตรวจติดตามภายในของปี ${year}`}</p>
            {#if !audits.length && data?.canPlan}<button class="btn-sec" on:click={openCreate}><Icon name="plus" size={15} /> วางแผนการตรวจแรกของปี</button>{/if}
          </div>
        {:else}
          <table class="dtable">
            <thead><tr><th>เลขที่</th><th>การตรวจ</th><th class="c-who">ผู้ตรวจ</th><th class="c-due">วันที่</th><th class="c-fd">ข้อพบ</th><th>สถานะ</th></tr></thead>
            <tbody>
              {#each rows as a (a.id)}
                <tr class:sel={openId === a.id} tabindex="0" on:click={() => openDetail(a)} on:keydown={(k) => k.key === 'Enter' && openDetail(a)}>
                  <td class="c-ref"><span class="ref">{a.refNo}</span></td>
                  <td class="c-title"><span class="t">{a.title}</span><span class="s">{a.depts.map((d) => DEPTNAME[d] || d).join(', ') || 'ทุกแผนก'} · {a.clauses.length} ข้อกำหนด</span></td>
                  <td class="c-who">{a.leadName || '—'}{#if a.team.length > 1}<span class="ia-plus"> +{a.team.length - 1}</span>{/if}</td>
                  <td class="c-due {late(a) ? 'late' : ''} {a.actualDate || a.plannedDate ? '' : 'none'}">{a.actualDate ? fmtDate(a.actualDate) : a.plannedDate ? fmtDate(a.plannedDate) : '—'}</td>
                  <td class="c-fd {a.summaryCounts.total && a.status !== 'planned' ? '' : 'none'}">
                    {#if a.summaryCounts.total && a.status !== 'planned'}
                      {#if nc(a)}<span class="fdn d">NC {nc(a)}</span>{/if}
                      {#if a.summaryCounts.ofi}<span class="fdn w">ข้อสังเกต {a.summaryCounts.ofi}</span>{/if}
                      {#if !nc(a) && !a.summaryCounts.ofi}<span class="fdn ok">{a.summaryCounts.pending ? `ค้างตรวจ ${a.summaryCounts.pending}` : 'ไม่พบข้อบกพร่อง'}</span>{/if}
                      {#if a.openCars}<span class="fdn d b">CAR ค้าง {a.openCars}</span>{/if}
                    {:else}<span class="fdn">—</span>{/if}
                  </td>
                  <td class="c-st"><span class="stp s-{a.status}">{STATUS[a.status]}</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>

      {#if data}
        <details class="bx ia-cov">
          <summary>
            <span class="ia-cov-t">ภาพรวมปี {data.year}</span>
            <span class="ia-stat {covered === data.coverage.length ? 'ok' : 'w'}">ครอบคลุมข้อกำหนด {covered}/{data.coverage.length}</span>
            <span class="ia-stat {ncTotal ? 'd' : ''}">NC {ncTotal}</span>
            <span class="ia-stat {carOpen ? 'd' : ''}">CAR ค้าง {carOpen}</span>
            <span class="ia-stat {data.auditors.length >= 2 ? '' : 'w'}">ผู้ตรวจ {data.auditors.length} คน</span>
          </summary>
          <div class="ia-cov-b">
            {#if missing.length}<p class="fh">ยังไม่อยู่ในแผนปีนี้ {missing.length} ข้อ: {missing.map((c) => c.clause).join(', ')}</p>
            {:else}<p class="fh">ทุกข้อกำหนดอยู่ในแผนปีนี้แล้ว</p>{/if}
            <div class="ia-grid">
              {#each topClauses as h}
                <div class="ia-col">
                  <div class="ia-ch">ข้อ {h}</div>
                  {#each data.coverage.filter((c) => c.clause.split('.')[0] === h) as c}
                    <div class="ia-cr" title="{c.clause} {c.title}{c.audits.length ? ' · ' + c.audits.join(', ') : ''}"><i class:on={c.audits.length}></i><b>{c.clause}</b><span>{c.title}</span></div>
                  {/each}
                </div>
              {/each}
            </div>
            <p class="fh !mt-3">ผู้ตรวจที่ขึ้นทะเบียน: {data.auditors.length ? data.auditors.map((a) => `${a.name} (${a.dept})`).join(', ') : 'ยังไม่มี — ผู้ดูแลระบบกำหนดในหน้า “ผู้ใช้และสิทธิ์”'}</p>
          </div>
        </details>
      {/if}
    </div>

    {#if creating && form}
      <aside class="dpanel ia-panel" aria-label="วางแผนการตรวจใหม่">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>วางแผนการตรวจ</h2><p>เลขที่ออกให้อัตโนมัติ (IA-ปี-ลำดับ) · ผู้ตรวจต้องไม่ตรวจแผนกตนเอง</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <IaPlanForm bind:this={planForm} bind:form bind:more coverage={data.coverage} auditors={data.auditors} {errs} />
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={saving} on:click={create}>{saving ? 'กำลังบันทึก…' : 'บันทึกแผน'}</button>
        </footer>
      </aside>
    {:else if openId}
      {#key openId}
        <IaDetail id={openId} {me} {docs} coverage={data?.coverage || []} auditors={data?.auditors || []} bind:dialogOpen on:close={closePanel} on:changed={load} />
      {/key}
    {/if}
  </div>
</div>
{#if openId || creating}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  @media (min-width: 1200px) { .split.ia-split.has-panel { grid-template-columns: minmax(0, 1fr) 600px; } }
  @media (max-width: 1199px) { .ia-split .dpanel.ia-panel { width: min(640px, 100%); } }
  .ia-left { display: flex; flex-direction: column; gap: 16px; min-width: 0; }
  .ia-year { flex: 0 1 140px; }
  .stp.s-planned { background: #E8EEF8; color: var(--brand); }
  .stp.s-reported { background: #EEE9FB; color: #5B3FB0; }
  .stp.s-cancelled { background: var(--canvas); color: var(--faint); text-decoration: line-through; }
  .dtable .c-st { white-space: nowrap; }
  .dtable .c-fd { white-space: nowrap; }
  .ia-plus { color: var(--faint); font-size: 12.5px; }
  .fdn { display: block; font-size: 12.5px; color: var(--mut); }
  .fdn.d { color: var(--danger); }
  .fdn.w { color: var(--warn); }
  .fdn.ok { color: var(--ok); }
  .fdn.b { font-weight: 600; }
  .split.has-panel .dtable .c-fd { display: none; }
  @media (max-width: 1199px) { .split.has-panel .dtable .c-fd { display: table-cell; } }

  .ia-cov { padding: 0; }
  .ia-cov > summary { list-style: none; cursor: pointer; display: flex; align-items: center; flex-wrap: wrap; gap: 6px 14px; padding: 12px 16px; font-size: 13.5px; }
  .ia-cov > summary::-webkit-details-marker { display: none; }
  .ia-cov > summary::after { content: ""; margin-left: auto; width: 8px; height: 8px; border-right: 2px solid var(--faint); border-bottom: 2px solid var(--faint); transform: rotate(45deg); transition: transform .15s; }
  .ia-cov[open] > summary::after { transform: rotate(-135deg); }
  .ia-cov-t { font-weight: 600; color: var(--ink); font-size: 14.5px; }
  .ia-stat { color: var(--mut); white-space: nowrap; }
  .ia-stat.ok { color: var(--ok); }
  .ia-stat.w { color: var(--warn); }
  .ia-stat.d { color: var(--danger); }
  .ia-cov-b { padding: 0 16px 16px; border-top: 1px solid var(--line); }
  .ia-cov-b > .fh:first-child { display: block; margin: 12px 0; }
  .ia-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 12px 16px; }
  .ia-col { min-width: 0; }
  .ia-ch { font-size: 12.5px; font-weight: 600; color: var(--mut); margin-bottom: 4px; }
  .ia-cr { display: flex; align-items: center; gap: 6px; font-size: 12.5px; padding: 2px 0; min-width: 0; color: var(--ink); }
  .ia-cr i { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--warn); }
  .ia-cr i.on { background: var(--ok); }
  .ia-cr b { flex: none; font-weight: 600; }
  .ia-cr span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--mut); }
  @media (max-width: 760px) {
    .dtable .c-fd, .split.has-panel .dtable .c-fd { display: flex; flex-wrap: wrap; gap: 2px 10px; grid-column: 1 / 3; }
    .ia-year { flex: 1 1 100%; }
    .dtable td.none, .split.has-panel .dtable td.none { display: none; }
  }
</style>
