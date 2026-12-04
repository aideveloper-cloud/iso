<script>
  // แผงขวา: การตรวจติดตามภายในหนึ่งครั้ง (ISO 9001:2015 ข้อ 9.2)
  //   วางแผน → ตรวจ (checklist) → รายงาน (หัวหน้าผู้ตรวจลงนาม PIN) → ติดตามปิด (CAR ปิดครบ → ผู้อนุมัติปิด PIN)
  //   กล่อง "ขั้นถัดไป" บอกสิ่งเดียวที่ผู้ใช้ต้องทำพร้อมปุ่ม
  import { onMount, createEventDispatcher, tick } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTNAME } from './lib/const.js'
  import { fmtDate, fmtWhen } from './lib/changeNote.js'
  import DecisionDialog from './DecisionDialog.svelte'
  import IaChecklist from './IaChecklist.svelte'
  import IaPlanForm from './IaPlanForm.svelte'
  import Icon from './Icon.svelte'

  export let id
  export let me = null
  export let docs = []
  export let coverage = []
  export let auditors = []
  export let dialogOpen = false // ให้หน้าหลักรู้ว่ามีกล่องลงนามเปิดอยู่ (Escape ไม่ปิดแผง)
  const dispatch = createEventDispatcher()

  const STATUS = { planned: 'วางแผน', in_progress: 'กำลังตรวจ', reported: 'รอปิด CAR', closed: 'เสร็จแล้ว', cancelled: 'ยกเลิก' }
  const RESULT = { ofi: 'ข้อสังเกต', minor: 'NC เล็กน้อย', major: 'NC สำคัญ' }
  const CAR = { open: 'แจ้งแล้ว', in_progress: 'กำลังแก้ไข', verify: 'รอทวนสอบ', closed: 'ปิดแล้ว', cancelled: 'ยกเลิก' }
  const STEPS = ['วางแผน', 'ตรวจ', 'รายงาน', 'ติดตามปิด']
  const natSort = (l) => [...l].sort((x, y) => x.localeCompare(y, undefined, { numeric: true }))

  let a = null, err = '', msg = '', deciding = null, busy = false
  let checklist, ckOpen = true, ckFilter = 'all'
  $: dialogOpen = !!deciding

  async function load() {
    err = ''
    try { const r = await api.iaGet(id); if (r.error) throw new Error(r.error); setA(r) } catch (e) { err = 'โหลดไม่สำเร็จ: ' + e.message }
  }
  onMount(load)
  function setA(x) { a = x; resetPlan() }
  function apply(r, okMsg) {
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; if (r.status === 409) load(); return false }
    setA(r.body); err = ''; msg = okMsg || ''
    dispatch('changed')
    return true
  }

  $: can = a?.can || {}
  $: sc = a?.summaryCounts || {}
  $: findings = a ? a.items.filter((i) => ['ofi', 'minor', 'major'].includes(i.result)) : []
  $: ncNoCar = findings.filter((i) => ['minor', 'major'].includes(i.result) && !i.carRef)
  $: stepIdx = !a ? -1 : a.status === 'planned' ? 0 : a.status === 'in_progress' ? (can.pending === 0 && can.ncWithoutCar === 0 ? 2 : 1) : a.status === 'reported' ? 3 : 4
  $: isLead = a && (a.leadCode === me?.empCode || me?.role === 'admin')
  $: dateTxt = a ? (a.actualDate ? fmtDate(a.actualDate) : a.plannedDate ? 'แผน ' + fmtDate(a.plannedDate) : '') : ''

  // ขั้นถัดไป: ข้อความเดียว + ปุ่มเดียว
  $: next = !a ? null
    : a.status === 'cancelled' ? { tone: 'mut', text: `ยกเลิกแล้ว: ${a.cancelReason || ''}` }
    : a.status === 'closed' ? { tone: 'ok', text: `ปิดการตรวจแล้ว · โดย ${a.closedBy || '—'}${a.closedAt ? ' เมื่อ ' + fmtWhen(a.closedAt) : ''}` }
    : a.status === 'planned' ? (can.start
      ? { tone: 'act', text: `ถึงวันตรวจแล้วกด “เริ่มตรวจ” ระบบจะสร้าง checklist จาก ${a.clauses.length} ข้อกำหนด พร้อมเอกสารอ้างอิงของแผนกที่ถูกตรวจ`, btn: 'start' }
      : { tone: 'wait', text: `รอทีมผู้ตรวจเริ่มตรวจ${dateTxt ? ' (' + dateTxt + ')' : ''}` })
    : a.status === 'in_progress' ? (
      can.report ? { tone: 'act', text: 'บันทึกผลครบทุกข้อและเปิด CAR ครบแล้ว สรุปผลและลงนามรายงาน (PIN)', btn: 'report' }
      : can.conduct && can.pending > 0 ? { tone: 'act', text: `บันทึกผลการตรวจ — เหลือ ${can.pending} จาก ${a.items.length} ข้อ`, btn: 'nextItem' }
      : can.conduct && can.ncWithoutCar > 0 ? { tone: 'act', text: `เปิด CAR ให้ข้อบกพร่อง (NC) ที่ยังไม่มีใบ ${can.ncWithoutCar} ข้อ`, btn: 'cars' }
      : can.conduct ? { tone: 'wait', text: `บันทึกครบแล้ว รอหัวหน้าผู้ตรวจ ${a.leadName} ลงนามรายงาน` }
      : { tone: 'wait', text: `ทีมผู้ตรวจกำลังบันทึกผล (เหลือ ${can.pending} ข้อ${can.ncWithoutCar ? ` · NC ที่ยังไม่เปิด CAR ${can.ncWithoutCar}` : ''})` })
    : a.status === 'reported' ? (
      can.close ? { tone: 'act', text: 'CAR จากการตรวจนี้ปิดครบแล้ว ปิดการตรวจได้ (ลงนาม PIN)', btn: 'close' }
      : can.openCars > 0 ? { tone: 'wait', text: `รอปิด CAR อีก ${can.openCars} ใบ (ติดตามในเมนู CAR / PAR) แล้วผู้อนุมัติที่ไม่อยู่ในทีมผู้ตรวจจึงปิดการตรวจได้` }
      : { tone: 'wait', text: 'CAR ปิดครบแล้ว รอผู้อนุมัติที่ไม่อยู่ในทีมผู้ตรวจปิดการตรวจ' })
    : { tone: 'mut', text: STATUS[a.status] || a.status }

  async function nextItem() { ckOpen = true; ckFilter = 'all'; await tick(); checklist?.openFirstPending() }

  // ---- เปิด CAR ----
  let raising = 0
  async function raiseCar(it) {
    raising = it.id
    const r = await api.iaRaiseCar(a.id, it.id)
    raising = 0
    return apply(r, `เปิด ${r.body?.items?.find((x) => x.id === it.id)?.carRef || 'CAR'} จากข้อ ${it.clause} แล้ว — ติดตามต่อในเมนู CAR / PAR`)
  }
  async function raiseAll() {
    busy = true
    let n = 0
    for (const it of ncNoCar) { if (!(await raiseCar(it))) break; n++ }
    busy = false
    if (n) msg = `เปิด CAR ${n} ใบแล้ว — ผู้รับผิดชอบเริ่มต้นคือผู้รับการตรวจ ติดตามต่อในเมนู CAR / PAR`
  }

  // ---- ลงนาม/เปลี่ยนสถานะ ----
  const DECIDE = {
    start: { title: 'เริ่มตรวจ', label: 'เริ่มตรวจ', comment: 'หมายเหตุ', noPin: true },
    report: { title: 'ลงนามรายงานการตรวจ (หัวหน้าผู้ตรวจ)', label: 'ลงนามรายงาน', comment: 'สรุปผลการตรวจ (จุดแข็ง ข้อบกพร่อง ข้อสังเกต)', required: true },
    close: { title: 'ปิดการตรวจ', label: 'ปิดการตรวจ', comment: 'หมายเหตุ' },
    cancel: { title: 'ยกเลิกการตรวจ', label: 'ยกเลิกการตรวจ', comment: 'เหตุผล', required: true, danger: true, noPin: true },
  }
  $: dd = deciding ? DECIDE[deciding] : null
  async function onDecide(e) {
    const { comment, pin, fail } = e.detail
    const r = await api.iaAct(a.id, a.version, deciding, comment, pin)
    if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); if (r.status === 409) load(); return }
    const was = deciding; deciding = null
    apply(r, { start: 'เริ่มตรวจแล้ว — สร้าง checklist จากข้อกำหนดที่เลือก', report: 'ลงนามรายงานแล้ว', close: 'ปิดการตรวจแล้ว', cancel: 'ยกเลิกการตรวจแล้ว' }[was])
    if (was === 'start') { ckOpen = true; ckFilter = 'all' }
  }
  function go(btn) {
    if (btn === 'nextItem') nextItem()
    else if (btn === 'cars') raiseAll()
    else deciding = btn
  }

  // ---- แก้แผน (ก่อนเริ่มตรวจ, ผู้อนุมัติขึ้นไป) ----
  let pf = null, pf0 = '', perrs = {}, planForm, saving = false
  const planOf = (x) => ({ title: x.title, year: x.year, clauses: [...x.clauses], depts: [...x.depts], criteria: x.criteria, plannedDate: x.plannedDate,
    leadCode: x.leadCode, team: (x.team || []).map((m) => m.code).filter((c) => c !== x.leadCode), auditeeCode: x.auditeeCode, auditeeName: x.auditeeName })
  function resetPlan() { if (!a) return; pf = planOf(a); pf0 = JSON.stringify(pf); perrs = {} }
  $: planDirty = !!pf && JSON.stringify(pf) !== pf0
  async function savePlan() {
    perrs = {}
    if (!pf.title.trim()) perrs.title = 'กรุณาตั้งชื่อการตรวจ'
    else if (!pf.leadCode) perrs.leadCode = 'เลือกหัวหน้าผู้ตรวจ'
    else if (!pf.clauses.length) perrs.clauses = 'เลือกข้อกำหนดอย่างน้อย 1 ข้อ'
    const k = Object.keys(perrs)[0]
    if (k) { planForm?.focusField(k); return }
    saving = true
    const { auditeeName, ...fields } = pf
    const r = await api.iaUpdate(a.id, a.version, { ...fields, year: Number(fields.year) || a.year })
    saving = false
    apply(r, 'บันทึกแผนแล้ว')
  }
</script>

<aside class="dpanel ia-panel" aria-label="การตรวจ {a?.refNo || ''}">
  <header class="dp-h">
    <div class="min-w-0 flex-1">
      {#if a}
        <div class="dp-ref">{a.refNo} <span class="stp s-{a.status}">{STATUS[a.status]}</span></div>
        <h2>{a.title}</h2>
        <p>{a.depts.map((d) => DEPTNAME[d] || d).join(', ') || 'ทุกแผนก'}{dateTxt ? ' · ' + dateTxt : ''} · หัวหน้าผู้ตรวจ {a.leadName || '—'}</p>
      {:else}<h2>กำลังโหลด…</h2>{/if}
    </div>
    <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('close')}><Icon name="x" size={18} /></button>
  </header>

  <div class="dp-body">
    {#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={load}>โหลดใหม่</button></div>{/if}
    {#if !a}
      {#if !err}<div class="loadwrap !py-10"><span class="spin"></span></div>{/if}
    {:else}
      {#if a.status !== 'cancelled'}
        <ol class="flow">
          {#each STEPS as l, i}
            <li class:done={stepIdx > i} class:cur={stepIdx === i}><span class="fn">{#if stepIdx > i}<Icon name="check" size={13} />{:else}{i + 1}{/if}</span>{l}</li>
          {/each}
        </ol>
      {/if}

      {#if msg}<div class="save-ok !mb-0">{msg}</div>{/if}

      <div class="nextbox t-{next.tone}">
        <div class="nb-l">{next.tone === 'ok' ? 'เสร็จสิ้น' : next.tone === 'act' ? 'ขั้นถัดไปของคุณ' : 'สถานะ'}</div>
        <div class="nb-t">{next.text}</div>
        {#if next.btn === 'start'}<button class="btn-pri" on:click={() => go('start')}><Icon name="clipboard-check" size={15} /> เริ่มตรวจ</button>
        {:else if next.btn === 'nextItem'}<button class="btn-pri" on:click={() => go('nextItem')}><Icon name="arrow-right" size={15} /> บันทึกข้อถัดไป</button>
        {:else if next.btn === 'cars'}<button class="btn-pri" disabled={busy} on:click={() => go('cars')}><Icon name="flag" size={15} /> {busy ? 'กำลังเปิด CAR…' : `เปิด CAR ${ncNoCar.length} ใบ`}</button>
        {:else if next.btn === 'report'}<button class="btn-pri" on:click={() => go('report')}><Icon name="pen-line" size={15} /> ลงนามรายงาน</button>
        {:else if next.btn === 'close'}<button class="btn-pri" on:click={() => go('close')}><Icon name="pen-line" size={15} /> ปิดการตรวจ</button>{/if}
        {#if a.status === 'in_progress' && isLead && !can.report && next.btn !== 'report' && can.conduct}<span class="fh">ลงนามรายงานได้เมื่อบันทึกผลครบ (ค้าง {can.pending}) และ NC ทุกข้อเปิด CAR แล้ว (ค้าง {can.ncWithoutCar})</span>{/if}
      </div>

      {#if sc.total}
        <div class="ia-sum" aria-label="สรุปผล">
          <span><b>{sc.conform}</b> สอดคล้อง</span>
          <span class="w"><b>{sc.ofi}</b> ข้อสังเกต</span>
          <span class="d"><b>{sc.minor + sc.major}</b> NC{#if sc.major} (สำคัญ {sc.major}){/if}</span>
          <span class="m"><b>{sc.pending}</b> ยังไม่ตรวจ</span>
          {#if sc.na}<span class="m"><b>{sc.na}</b> ไม่เกี่ยวข้อง</span>{/if}
        </div>
      {/if}

      {#if findings.length}
        <details class="dsec" open>
          <summary>ข้อพบและ CAR ({findings.length}){#if ncNoCar.length}<span class="gap-n">ยังไม่เปิด CAR {ncNoCar.length}</span>{/if}</summary>
          <ul class="fd-list">
            {#each findings as it (it.id)}
              <li>
                <div class="fd-top"><b class="fd-cl">ข้อ {it.clause || '—'}</b><span class="fd-r r-{it.result}">{RESULT[it.result]}</span></div>
                <p class="fd-t">{it.finding}</p>
                {#if it.carRef}
                  <span class="fd-car"><Icon name="flag" size={13} /> {it.carRef} · {CAR[it.carStatus] || it.carStatus || ''}{#if it.carEffectiveness === 'effective'} · แก้ได้ผล{/if}</span>
                {:else if ['minor', 'major'].includes(it.result)}
                  {#if can.conduct}<button class="btn-sec fd-btn" disabled={!!raising || busy} on:click={() => raiseCar(it)}>{raising === it.id ? 'กำลังเปิด…' : 'เปิด CAR'}</button>
                  {:else}<span class="fd-car need">ยังไม่เปิด CAR</span>{/if}
                {/if}
              </li>
            {/each}
          </ul>
          {#if ncNoCar.length && can.conduct}<p class="fh !mt-2">CAR ที่เปิดจะมีผู้รับการตรวจเป็นผู้รับผิดชอบ กำหนดแก้: NC สำคัญ 14 วัน · NC เล็กน้อย 30 วัน (แก้ได้ในใบ CAR)</p>{/if}
        </details>
      {/if}

      {#if a.items.length}
        <details class="dsec" bind:open={ckOpen}>
          <summary>Checklist ตามข้อกำหนด ({a.items.length})</summary>
          <IaChecklist bind:this={checklist} bind:filter={ckFilter} {a} {docs} on:update={(e) => apply({ ok: true, body: e.detail.audit }, e.detail.msg)} />
        </details>
      {/if}

      {#if a.reportAt}
        <details class="dsec" open={a.status !== 'in_progress'}>
          <summary>รายงานการตรวจ</summary>
          <p class="dtext whitespace-pre-line">{a.summary}</p>
          <p class="fh">ลงนามโดย {a.reportBy} · {fmtWhen(a.reportAt)} · SHA-256 {a.reportSha.slice(0, 16)}</p>
          {#if a.closedAt}<p class="fh">ปิดการตรวจโดย {a.closedBy} · {fmtWhen(a.closedAt)}</p>{/if}
        </details>
      {/if}

      <details class="dsec" open={can.plan}>
        <summary>แผนการตรวจ{#if can.plan}<span class="ia-ed">แก้ได้ก่อนเริ่มตรวจ</span>{/if}</summary>
        {#if can.plan && pf}
          <div class="ia-pf"><IaPlanForm bind:this={planForm} bind:form={pf} {coverage} {auditors} errs={perrs} /></div>
        {:else}
          <dl class="kv">
            <dt>ข้อกำหนด</dt><dd>{natSort(a.clauses).join(', ')}</dd>
            <dt>แผนก</dt><dd>{a.depts.map((d) => DEPTNAME[d] || d).join(', ') || '—'}</dd>
            <dt>ทีมผู้ตรวจ</dt><dd>{#each a.team as m, i}{i ? ', ' : ''}{m.name}{i === 0 ? ' (หัวหน้า)' : ''}{/each}</dd>
            <dt>ผู้รับการตรวจ</dt><dd>{a.auditeeName || '—'}</dd>
            <dt>เกณฑ์</dt><dd>{a.criteria || '—'}</dd>
            <dt>วันที่</dt><dd>{a.plannedDate ? 'แผน ' + fmtDate(a.plannedDate) : '—'}{a.actualDate ? ' · ตรวจจริง ' + fmtDate(a.actualDate) : ''}</dd>
            <dt>ปี</dt><dd>{a.year}</dd>
            <dt>วางแผนโดย</dt><dd>{a.createdName} · {fmtWhen(a.createdAt)}</dd>
          </dl>
        {/if}
      </details>

      {#if can.cancel}<button class="link-danger" on:click={() => (deciding = 'cancel')}>ยกเลิกการตรวจนี้</button>{/if}
    {/if}
  </div>

  {#if can.plan && planDirty}
    <footer class="dp-f">
      <span class="dp-dirty">แก้แผนแล้ว ยังไม่บันทึก</span>
      <button class="btn-sec" disabled={saving} on:click={resetPlan}>ยกเลิกการแก้ไข</button>
      <button class="btn-pri" disabled={saving} on:click={savePlan}>{saving ? 'กำลังบันทึก…' : 'บันทึกแผน'}</button>
    </footer>
  {/if}
</aside>

{#if dd}
  <DecisionDialog title={dd.title} message="{a.refNo} · {a.title}" {me} commentLabel={dd.comment} commentRequired={!!dd.required}
    withPin={!dd.noPin} confirmLabel={dd.label} danger={!!dd.danger} on:confirm={onDecide} on:cancel={() => (deciding = null)} />
{/if}

<style>
  @media (max-width: 1199px) { .dpanel.ia-panel { width: min(640px, 100%); } }
  .stp.s-planned { background: #E8EEF8; color: var(--brand); }
  .stp.s-reported { background: #EEE9FB; color: #5B3FB0; }
  .stp.s-cancelled { background: var(--canvas); color: var(--faint); text-decoration: line-through; }
  .ia-sum { display: flex; flex-wrap: wrap; gap: 6px 16px; font-size: 13px; color: var(--ok); }
  .ia-sum b { font-size: 16px; margin-right: 2px; }
  .ia-sum .w { color: var(--warn); }
  .ia-sum .d { color: var(--danger); }
  .ia-sum .m { color: var(--mut); }
  .ia-ed { font-size: 12px; font-weight: 500; color: var(--brand); background: var(--brand-light); padding: 1px 8px; border-radius: 999px; }
  .ia-pf { display: flex; flex-direction: column; gap: 12px; }
  .fd-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .fd-list li { border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px; display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
  .fd-top { display: flex; align-items: center; gap: 8px; }
  .fd-cl { font-size: 13px; color: var(--brand); }
  .fd-r { font-size: 12px; font-weight: 600; padding: 1px 9px; border-radius: 999px; }
  .fd-r.r-ofi { background: #FDF3E1; color: var(--warn); }
  .fd-r.r-minor { background: #FDECEA; color: var(--danger); }
  .fd-r.r-major { background: var(--danger); color: #fff; }
  .fd-t { margin: 0; font-size: 13.5px; color: var(--ink); line-height: 1.5; white-space: pre-line; }
  .fd-car { display: inline-flex; align-items: center; gap: 5px; font-size: 12.5px; font-weight: 600; color: var(--mut); }
  .fd-car.need { color: var(--danger); font-weight: 500; }
  .fd-btn { height: 32px; font-size: 13px; }
  .kv { display: grid; grid-template-columns: max-content 1fr; gap: 6px 12px; margin: 0; font-size: 14px; }
  .kv dt { color: var(--mut); }
  .kv dd { margin: 0; color: var(--ink); min-width: 0; overflow-wrap: anywhere; }
</style>
