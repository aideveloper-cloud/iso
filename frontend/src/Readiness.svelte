<script>
  // ความพร้อมรับการตรวจ: สรุปคะแนน → ตารางรายการตรวจ (สถานะ/หมวด/ค้นหา) → แผงขวา: ต้องทำอะไร + หลักฐาน + ปุ่มไปแก้
  import { createEventDispatcher, onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import { RD_STATUS, byStatus, exportCsv, exportJson } from './lib/readiness.js'
  import Icon from './Icon.svelte'

  export let r // ผลจาก /api/readiness
  export let me = null
  export let busy = false
  const dispatch = createEventDispatcher()

  let filter = 'open' // open | critical | warning | pass | all
  let cat = '', q = ''
  let runs = [], saving = false, msg = '', saveErr = ''
  let selId = null

  onMount(loadRuns)
  async function loadRuns() {
    try { const x = await api.readinessRuns(); runs = Array.isArray(x) ? x : [] } catch (e) { runs = [] }
  }
  async function saveRun() {
    saving = true; msg = ''; saveErr = ''
    const res = await api.readinessSave()
    saving = false
    if (!res.ok) { saveErr = res.body.error || 'บันทึกไม่สำเร็จ'; return }
    msg = `บันทึกผลครั้งนี้แล้ว (${res.body.result.score}%)`
    loadRuns()
  }

  $: canSave = ['approver', 'admin'].includes(me?.role)
  $: controls = [...(r?.controls || [])].sort(byStatus)
  $: cats = [...new Set(controls.map((c) => c.category))]
  $: needle = q.trim().toLowerCase()
  $: base = controls.filter((c) => (!cat || c.category === cat) &&
    (!needle || [c.title, c.detail, c.clause, c.category, ...c.evidence].some((s) => String(s || '').toLowerCase().includes(needle))))
  const FILTERS = [['open', 'ต้องดำเนินการ', (c) => c.status !== 'pass'], ['critical', 'วิกฤต', (c) => c.status === 'critical'], ['warning', 'ต้องติดตาม', (c) => c.status === 'warning'], ['pass', 'ผ่าน', (c) => c.status === 'pass'], ['all', 'ทั้งหมด', () => true]]
  $: counts = Object.fromEntries(FILTERS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = base.filter(FILTERS.find(([k]) => k === filter)[2])
  $: sel = selId ? controls.find((c) => c.id === selId) : null
  $: prev = runs[0]

  // ---- ไปหน้าที่ต้องแก้ ตามรหัสรายการตรวจ ----
  const MOD = [
    [/^doc-unreg/, { tab: 'reg', unreg: true }, 'ทะเบียนเอกสาร'],
    [/^doc-ack/, { tab: 'ack' }, 'รับทราบเอกสาร'],
    [/^doc-copy/, { tab: 'rev' }, 'ควบคุมฉบับ/สำเนา'],
    [/^doc-/, { tab: 'reg' }, 'ทะเบียนเอกสาร'],
    [/^dcr-/, { tab: 'dcr' }, 'คำขอแก้ไข'],
    [/^car-/, { tab: 'act' }, 'CAR / PAR'],
    [/^form-/, { tab: 'forms' }, 'แบบฟอร์ม (รออนุมัติ)'],
    [/^training-/, { tab: 'tm' }, 'Training matrix'],
    [/^ia-/, { tab: 'ia' }, 'ตรวจติดตามภายใน'],
    [/^mr-/, { tab: 'mr' }, 'ทบทวนฝ่ายบริหาร'],
    [/^kpi-/, { tab: 'kpi' }, 'KPI'],
    [/^risk-/, { tab: 'risk' }, 'ความเสี่ยงและโอกาส'],
    [/^cal-/, { tab: 'cal' }, 'สอบเทียบเครื่องมือ'],
    [/^sup-/, { tab: 'sup' }, 'ประเมินผู้ขาย'],
  ]
  const modOf = (c) => { const m = MOD.find(([re]) => re.test(c.id)); return m ? { goto: m[1], label: m[2] } : null }
  const isClause = (c) => c.id.startsWith('clause-')

  const isDoc = (code) => !!r.docNames?.[code]
  function openEvidence(code, c) {
    if (isDoc(code)) dispatch('open', code)
    else if (/^(CAR|DAR|PAR)-/.test(code)) dispatch('goto', { tab: 'act', ref: code })
    else if (/^DCR-/.test(code)) dispatch('goto', { tab: 'dcr', ref: code })
    else if (/^KPI-/.test(code)) dispatch('goto', { tab: 'kpi', ref: code.split(' ')[0] })
    else if (/^(RSK|OPP)-/.test(code)) dispatch('goto', { tab: 'risk', ref: code })
    else if (/^EQ-/.test(code)) dispatch('goto', { tab: 'cal', ref: code })
    else if (/^(SUP|SEV)-/.test(code)) dispatch('goto', { tab: 'sup', ref: code })
    else if (/^MR-/.test(code)) dispatch('goto', { tab: 'mr', ref: code })
    else dispatch('goto', modOf(c)?.goto || { tab: 'forms' })
  }
  $: mod = sel ? modOf(sel) : null
  $: clauseInfo = sel && isClause(sel) ? (r.clauses || []).find((x) => x.clause === sel.clause) : null

  function openRow(c) { selId = c.id }
  function closePanel() { selId = null }
  function onKey(k) { if (k.key === 'Escape' && sel) closePanel() }
  $: barPass = r.total ? (r.passed / r.total) * 100 : 0
  $: barWarn = r.total ? (r.warnings / r.total) * 100 : 0
</script>

<svelte:window on:keydown={onKey} />

<section class="bx rd-sum">
  <div class="rs-score t-{r.critical ? 'bad' : r.warnings ? 'warn' : 'ok'}"><b>{r.score}%</b><span>พร้อมรับตรวจ</span></div>
  <div class="rs-main">
    <div class="rs-head">
      {#if r.critical}มีประเด็นวิกฤต {r.critical} ข้อ ต้องแก้ก่อนวันตรวจ
      {:else if r.warnings}พร้อมตรวจเกือบครบ — เหลือติดตาม {r.warnings} ข้อ
      {:else}หลักฐานครบทุกรายการตรวจ{/if}
    </div>
    <div class="rs-bar" aria-hidden="true"><i class="p" style="width:{barPass}%"></i><i class="w" style="width:{barWarn}%"></i></div>
    <div class="rs-meta">
      <span><i class="dot ok"></i>ผ่าน {r.passed}</span><span><i class="dot warn"></i>ต้องติดตาม {r.warnings}</span><span><i class="dot bad"></i>วิกฤต {r.critical}</span>
      <span class="mut">ตรวจเมื่อ {fmtWhen(r.asOf)}{#if prev} · บันทึกล่าสุด {prev.score}% ({fmtWhen(prev.at)}){/if}</span>
    </div>
    {#if msg}<div class="save-ok !m-0">{msg}</div>{/if}
    {#if saveErr}<div class="merr !m-0">{saveErr}</div>{/if}
  </div>
  <div class="rs-act no-print">
    <button class="btn-sec" disabled={busy} on:click={() => dispatch('reload')}><Icon name="refresh-cw" size={15} /> {busy ? 'กำลังตรวจ…' : 'ตรวจใหม่'}</button>
    {#if canSave}<button class="btn-pri" disabled={saving} on:click={saveRun}><Icon name="save" size={15} /> {saving ? 'กำลังบันทึก…' : 'บันทึกผลครั้งนี้'}</button>{/if}
  </div>
</section>

<div class="split {sel ? 'has-panel' : ''}">
  <section class="bx list-bx">
    <slot name="tabs" />
    <div class="ltools">
      <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารายการตรวจ ข้อกำหนด หรือหลักฐาน" aria-label="ค้นหารายการตรวจ" /></label>
      <select class="lsel" bind:value={filter} aria-label="สถานะ">
        {#each FILTERS as [k, label]}<option value={k}>{label} ({counts[k]})</option>{/each}
      </select>
      <select class="lsel" bind:value={cat} aria-label="หมวด">
        <option value="">ทุกหมวด</option>
        {#each cats as c}<option value={c}>{c}</option>{/each}
      </select>
    </div>

    {#if !rows.length}
      <div class="empty-state !py-12"><Icon name="circle-check" size={38} stroke={1.5} /><p>{needle || cat ? 'ไม่พบรายการที่ตรงกับตัวกรอง' : 'ไม่มีรายการในกลุ่มนี้'}</p></div>
    {:else}
      <table class="dtable">
        <thead><tr><th>ข้อ</th><th>รายการตรวจ</th><th class="c-who">หมวด</th><th class="c-due">หลักฐาน</th><th>สถานะ</th></tr></thead>
        <tbody>
          {#each rows as c (c.id)}
            <tr class:sel={selId === c.id} tabindex="0" on:click={() => openRow(c)} on:keydown={(k) => k.key === 'Enter' && openRow(c)}>
              <td class="c-ref"><span class="ref">{c.clause}</span></td>
              <td class="c-title"><span class="t">{c.title}</span><span class="s">{c.detail}</span></td>
              <td class="c-who">{c.category}</td>
              <td class="c-due">{c.evidence.length ? `${c.evidence.length} รายการ` : '—'}</td>
              <td class="c-st"><span class="stp s-{c.status}">{RD_STATUS[c.status]}</span></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>

  {#if sel}
    <aside class="dpanel" aria-label="รายละเอียด {sel.title}">
      <header class="dp-h">
        <div class="min-w-0 flex-1">
          <div class="dp-ref">ข้อ {sel.clause} · {sel.category} <span class="stp s-{sel.status}">{RD_STATUS[sel.status]}</span></div>
          <h2>{sel.title}</h2>
        </div>
        <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
      </header>
      <div class="dp-body">
        <div class="nextbox {sel.status === 'pass' ? 't-ok' : 't-act'}">
          <div class="nb-l">{sel.status === 'pass' ? 'ผ่าน' : 'ต้องทำอะไร'}</div>
          <div class="nb-t">{sel.detail}</div>
          {#if isClause(sel)}
            <button class={sel.status === 'pass' ? 'btn-sec' : 'btn-pri'} on:click={() => dispatch('clause', sel.clause)}><Icon name="list-checks" size={15} /> ดูหลักฐานข้อ {sel.clause}</button>
          {:else if mod}
            <button class={sel.status === 'pass' ? 'btn-sec' : 'btn-pri'} on:click={() => dispatch('goto', mod.goto)}><Icon name="arrow-right" size={15} /> ไปที่ {mod.label}</button>
          {/if}
        </div>

        <details class="dsec" open>
          <summary>หลักฐาน ({sel.evidence.length})</summary>
          {#if sel.evidence.length}
            <ul class="evl">
              {#each sel.evidence as code}
                <li>
                  <button on:click={() => openEvidence(code, sel)}>
                    <span class="ev-c">{code}</span>
                    <span class="ev-n">{r.docNames?.[code] || ''}</span>
                    <Icon name={isDoc(code) ? 'eye' : 'chevron-right'} size={15} />
                  </button>
                </li>
              {/each}
            </ul>
          {:else}<p class="dtext mut">ไม่มีรายการอ้างอิง</p>{/if}
        </details>

        {#if clauseInfo?.docs?.length}
          <details class="dsec">
            <summary>สถานะเอกสารหลักฐาน</summary>
            <ul class="evl">
              {#each clauseInfo.docs as d}
                <li><button disabled={!d.name} on:click={() => dispatch('open', d.code)}><span class="ev-c">{d.code}</span><span class="ev-n">{d.name || '—'}</span><span class="stp {d.active && d.status === 'ใช้งาน' ? 's-pass' : d.active ? 's-warning' : 's-critical'}">{d.status}</span></button></li>
              {/each}
            </ul>
          </details>
        {/if}
      </div>
    </aside>
  {/if}
</div>
{#if sel}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<details class="bx rd-more no-print">
  <summary>ประวัติผลที่บันทึก ({runs.length}) · ส่งออก · วิธีคิดคะแนน</summary>
  <div class="rm-body">
    <div class="flex gap-2 flex-wrap">
      <button class="btn-sec" on:click={() => exportCsv(r)}><Icon name="download" size={15} /> ส่งออก CSV</button>
      <button class="btn-sec" on:click={() => exportJson(r)}><Icon name="download" size={15} /> ส่งออก JSON</button>
    </div>
    {#if runs.length}
      <div class="overflow-auto">
        <table class="rm-t">
          <thead><tr><th>วันเวลา</th><th>คะแนน</th><th>ผ่าน</th><th>ต้องติดตาม</th><th>วิกฤต</th><th>บันทึกโดย</th></tr></thead>
          <tbody>
            {#each runs as x}
              <tr><td class="nowrap">{fmtWhen(x.at)}</td><td><b>{x.score}%</b></td><td>{x.passed}</td><td>{x.warnings}</td><td>{x.critical}</td><td>{x.actorName}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}<p class="dtext mut">ยังไม่มีผลที่บันทึกไว้{canSave ? ' — กด "บันทึกผลครั้งนี้" เพื่อเก็บเป็นหลักฐาน' : ''}</p>{/if}
    <p class="rm-meth"><Icon name="note" size={13} /> {r.methodology}</p>
  </div>
</details>

<style>
  .rd-sum { display: flex; align-items: center; gap: 18px; padding: 16px; flex-wrap: wrap; }
  .rs-score { display: flex; flex-direction: column; align-items: center; justify-content: center; width: 96px; height: 96px; border-radius: 50%; border: 6px solid var(--ok); flex-shrink: 0; }
  .rs-score.t-warn { border-color: var(--warn); }
  .rs-score.t-bad { border-color: var(--danger); }
  .rs-score b { font-size: 24px; font-weight: 600; color: var(--ink); line-height: 1.1; }
  .rs-score span { font-size: 11px; color: var(--mut); }
  .rs-main { flex: 1 1 320px; min-width: 0; display: flex; flex-direction: column; gap: 8px; }
  .rs-head { font-size: 16px; font-weight: 600; color: var(--ink); }
  .rs-bar { display: flex; height: 10px; border-radius: 999px; overflow: hidden; background: #FDECEA; }
  .rs-bar .p { background: var(--ok); }
  .rs-bar .w { background: var(--warn); }
  .rs-meta { display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: 13px; color: var(--ink); }
  .rs-meta .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-right: 5px; vertical-align: 1px; }
  .dot.ok { background: var(--ok); } .dot.warn { background: var(--warn); } .dot.bad { background: var(--danger); }
  .mut { color: var(--mut); }
  .rs-act { display: flex; gap: 8px; flex-wrap: wrap; }
  .stp.s-critical { background: #FDECEA; color: var(--danger); }
  .stp.s-warning { background: #FDF3E1; color: var(--warn); }
  .stp.s-pass { background: #E5F5EC; color: var(--ok); }
  .dtable .c-ref .ref { color: var(--brand); }
  .evl { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .evl li + li { border-top: 1px solid var(--line); }
  .evl button { display: flex; align-items: center; gap: 10px; width: 100%; padding: 10px 2px; border: 0; background: none; font: inherit; text-align: left; cursor: pointer; color: var(--faint); }
  .evl button:hover:not(:disabled) { background: #F8FAFC; }
  .evl button:disabled { cursor: default; }
  .ev-c { flex-shrink: 0; font-size: 13.5px; font-weight: 600; color: var(--brand); }
  .ev-n { flex: 1; min-width: 0; font-size: 13.5px; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rd-more > summary { list-style: none; cursor: pointer; padding: 14px 16px; font-size: 14.5px; font-weight: 600; color: var(--ink); }
  .rd-more > summary::-webkit-details-marker { display: none; }
  .rd-more[open] > summary { border-bottom: 1px solid var(--line); }
  .rm-body { padding: 14px 16px; display: flex; flex-direction: column; gap: 12px; }
  .rm-t { width: 100%; border-collapse: collapse; font-size: 13.5px; }
  .rm-t th { text-align: left; font-size: 12.5px; font-weight: 600; color: var(--mut); padding: 8px 10px; border-bottom: 1px solid var(--line); white-space: nowrap; }
  .rm-t td { padding: 8px 10px; border-bottom: 1px solid var(--line); }
  .nowrap { white-space: nowrap; }
  .rm-meth { margin: 0; font-size: 12.5px; color: var(--mut); line-height: 1.6; }
  @media (max-width: 640px) {
    .rd-sum { gap: 12px; padding: 12px; }
    .rs-score { width: 76px; height: 76px; border-width: 5px; }
    .rs-score b { font-size: 20px; }
    .rs-act { width: 100%; }
    .rs-act > button { flex: 1; justify-content: center; }
  }
</style>
