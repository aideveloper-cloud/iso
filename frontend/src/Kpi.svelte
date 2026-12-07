<script>
  // วัตถุประสงค์คุณภาพและตัวชี้วัด (ISO 9001:2015 ข้อ 6.2, 9.1)
  //   ตั้งเป้า (ผู้อนุมัติขึ้นไป) → ผู้รับผิดชอบบันทึกผลรายงวด → ไม่ถึงเป้าเปิด CAR → ป้อนการทบทวนฝ่ายบริหารอัตโนมัติ
  //   รายการแบบตาราง + แท็บ + แผงขวา: แผงบอก "ขั้นถัดไป" อย่างเดียว (บันทึกผลงวดที่ถึงกำหนด / เปิด CAR) พร้อมฟอร์มในกล่องนั้นเลย
  import { onMount, tick, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DecisionDialog from './DecisionDialog.svelte'
  import KpiFields, { FREQ, periodLabel, recentPeriods, fmtNum, cmp } from './KpiFields.svelte'
  import KpiSpark from './KpiSpark.svelte'
  import Icon from './Icon.svelte'
  export let me = null
  export let focus = '' // รหัส KPI ที่ต้องเปิดทันที (จากงานของฉัน/กระดิ่ง)
  const dispatch = createEventDispatcher()

  let objectives = [], canCreate = false, graceDays = 15, loading = true, err = ''
  let tab = 'active', dept = '', q = ''

  async function load() {
    loading = true; err = ''
    try {
      const r = await api.kpiList()
      if (r.error) throw new Error(r.error)
      objectives = r.objectives; canCreate = r.canCreate; graceDays = r.graceDays
      if (focus) { const o = objectives.find((x) => x.code === focus); focus = ''; if (o) openDetail(o) }
      else if (d) { const o = objectives.find((x) => x.id === d.id); if (o && o.version !== d.version && !dirty) setDetail(o) }
    } catch (x) { err = 'โหลดข้อมูลไม่สำเร็จ: ' + x.message }
    loading = false
  }
  onMount(load)

  // ---- สถานะของแต่ละตัวชี้วัด ----
  const isActive = (o) => o.status === 'active'
  const offNow = (o) => isActive(o) && o.latest && !o.latest.met
  const due = (o) => isActive(o) && (o.missing || o.pending)
  const noCar = (o) => isActive(o) && o.offTargetNoCar?.length > 0
  const isMine = (o) => o.ownerCode === me?.empCode || (!!me?.dept && o.dept === me.dept)
  function stOf(o) {
    if (o.status === 'retired') return ['retired', 'เลิกใช้']
    if (o.missing) return ['overdue', 'ค้างบันทึก ' + periodLabel(o.expectedPeriod)]
    if (noCar(o)) return ['off', 'ไม่ถึงเป้า · ยังไม่เปิด CAR']
    if (o.pending) return ['in_progress', 'รอบันทึก ' + periodLabel(o.expectedPeriod)]
    if (offNow(o)) return ['off', 'ไม่ถึงเป้า · มี CAR แล้ว']
    if (o.latest) return ['closed', 'ถึงเป้า']
    return ['open', 'ยังไม่มีผล']
  }

  const TABS = [
    ['active', 'ทั้งหมด', isActive],
    ['mine', 'ของฉัน', (o) => isActive(o) && isMine(o)],
    ['off', 'ไม่ถึงเป้า', (o) => offNow(o) || noCar(o)],
    ['due', 'ยังไม่บันทึก', due],
    ['retired', 'เลิกใช้', (o) => o.status === 'retired'],
  ]
  $: needle = q.trim().toLowerCase()
  $: byDept = objectives.filter((o) => !dept || o.dept === dept)
  $: base = byDept.filter((o) => !needle || [o.code, o.title, o.ownerName, o.process].some((s) => (s || '').toLowerCase().includes(needle)))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  const rank = (o) => (o.missing ? 0 : noCar(o) ? 1 : o.pending ? 2 : offNow(o) ? 3 : 4)
  $: rows = base.filter(TABS.find(([k]) => k === tab)[2]).slice().sort((a, b) => rank(a) - rank(b) || (a.code || '').localeCompare(b.code || ''))
  $: deptsUsed = DEPTS.filter((dp) => objectives.some((o) => o.dept === dp))
  // การ์ดสรุป (ตามแผนกที่เลือก)
  $: act = byDept.filter(isActive)
  $: kMet = act.filter((o) => o.latest?.met).length
  $: kOff = act.filter(offNow).length
  $: kDue = act.filter(due).length
  $: kMissing = act.filter((o) => o.missing).length
  $: kNoCar = act.filter(noCar).length
  const resLabel = (o) => (r) => `${periodLabel(r.period)}: ${fmtNum(r.actual)} ${o.unit || ''} (${r.met ? 'ถึงเป้า' : 'ไม่ถึงเป้า'})`

  // ---- สร้างใหม่ ----
  const KEYS = ['title', 'dept', 'process', 'ownerCode', 'unit', 'direction', 'target', 'frequency', 'startPeriod', 'formula', 'plan', 'resources', 'evaluation']
  const blank = () => ({ title: '', dept: me?.dept || '', process: '', ownerCode: '', ownerName: '', unit: '%', direction: 'gte', target: '', frequency: 'monthly', startPeriod: '', formula: '', plan: '', resources: '', evaluation: '' })
  let creating = false, f = blank(), more = false, errs = {}, saving = false, formErr = ''
  function openCreate() { d = null; f = blank(); more = false; errs = {}; formErr = ''; creating = true }
  async function validate(x) {
    errs = {}
    if (!String(x.title || '').trim()) errs.title = 'กรุณาระบุตัวชี้วัด'
    else if (x.target === '' || x.target === null || isNaN(Number(x.target))) errs.target = 'กรุณาระบุเป้าหมายเป็นตัวเลข'
    else if (!x.ownerCode) errs.ownerCode = 'กรุณาเลือกผู้รับผิดชอบจากรายชื่อ'
    else if (!String(x.plan || '').trim()) errs.plan = 'กรุณาระบุแผนการบรรลุ (ISO 6.2.2)'
    const k = Object.keys(errs)[0]
    if (k) { await tick(); document.querySelector(`.dpanel [data-f="${k}"]`)?.focus(); return false }
    return true
  }
  const payload = (x) => Object.fromEntries(KEYS.map((k) => [k, k === 'target' ? Number(x[k]) : x[k] ?? '']))
  async function submitCreate() {
    if (!(await validate(f))) return
    saving = true; formErr = ''
    const r = await api.kpiCreate(payload(f))
    saving = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    creating = false
    openDetail(r.body.objective)
    msg = `สร้าง ${r.body.objective.code} แล้ว`
    load()
  }

  // ---- รายละเอียด ----
  let d = null, e = null, msg = '', actErr = '', busy = false
  let rec = null, recErr = '', recEl, recMore = false
  let carAsk = null // { period, from: 'next' | 'row' }
  let retiring = false
  let fk = 0 // เปลี่ยนเมื่อรีเซ็ตฟอร์ม → ช่องเลือกผู้รับผิดชอบเริ่มใหม่
  function setDetail(o) { d = o; e = { ...o }; errs = {}; fk += 1 }
  function openDetail(o) {
    creating = false; msg = ''; actErr = ''; formErr = ''; carAsk = null; rec = null
    setDetail(o)
    if (o.can?.record && (o.missing || o.pending)) startRecord('')
  }
  function closePanel() { d = null; creating = false; rec = null; carAsk = null }
  $: editable = !!d?.can?.edit
  $: dirty = d && e && KEYS.some((k) => String(e[k] ?? '') !== String(d[k] ?? ''))
  async function saveDetail() {
    if (!(await validate(e))) return
    saving = true; formErr = ''
    const r = await api.kpiUpdate(d.id, d.version, payload(e))
    saving = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    setDetail(r.body.objective)
    msg = 'บันทึกการแก้ไขแล้ว'
    load()
  }

  // ---- บันทึกผลงวด ----
  const hasRes = (p) => d.results.some((r) => r.period === p)
  function startRecord(period) {
    const p = period || (d.expectedPeriod && !hasRes(d.expectedPeriod) ? d.expectedPeriod : recentPeriods(d.frequency)[0])
    rec = { period: p, actual: '', note: '', evidence: '' }
    fillRecord(); recErr = ''; carAsk = null
    if (period) tick().then(() => recEl?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }))
  }
  function fillRecord() {
    const old = d.results.find((r) => r.period === rec.period)
    rec = { ...rec, actual: old ? old.actual : '', note: old?.note || '', evidence: old?.evidence || '' }
    recMore = !!(rec.note || rec.evidence)
  }
  $: recOld = rec && d ? d.results.find((r) => r.period === rec.period) : null
  $: recPeriods = rec && d ? (recentPeriods(d.frequency).includes(rec.period) || !rec.period ? recentPeriods(d.frequency) : [rec.period, ...recentPeriods(d.frequency)]) : []
  $: recTarget = recOld ? recOld.target : d?.target
  $: recMet = rec && rec.actual !== '' && rec.actual !== null && !isNaN(Number(rec.actual)) ? (d.direction === 'lte' ? Number(rec.actual) <= recTarget : Number(rec.actual) >= recTarget) : null
  async function saveRecord() {
    if (rec.actual === '' || rec.actual === null || isNaN(Number(rec.actual))) { recErr = 'กรุณากรอกผลเป็นตัวเลข'; document.querySelector('.dpanel [data-f="actual"]')?.focus(); return }
    busy = true; recErr = ''
    const r = await api.kpiRecord(d.id, { period: rec.period, actual: Number(rec.actual), note: rec.note, evidence: rec.evidence })
    busy = false
    if (!r.ok) { recErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    const res = r.body.objective.results.find((x) => x.period === rec.period)
    msg = `บันทึกผล ${periodLabel(rec.period)} แล้ว — ${res?.met ? 'ถึงเป้า' : 'ไม่ถึงเป้า'}`
    rec = null
    setDetail(r.body.objective)
    load()
  }

  // ---- เปิด CAR / เลิกใช้ ----
  async function raiseCar(period) {
    busy = true; actErr = ''
    const r = await api.kpiCar(d.id, period)
    busy = false; carAsk = null
    if (!r.ok) { actErr = r.body.error || 'เปิด CAR ไม่สำเร็จ'; return }
    const car = r.body.objective.results.find((x) => x.period === period)?.carRef
    msg = `เปิด ${car} แล้ว — ติดตามต่อที่เมนู CAR / PAR`
    setDetail(r.body.objective)
    load()
  }
  const gotoCar = (ref) => dispatch('goto', { tab: 'act', ref })
  async function onRetire(ev) {
    const { comment, fail } = ev.detail
    const r = await api.kpiRetire(d.id, d.version, comment)
    if (!r.ok) { fail(r.body.error || 'ไม่สำเร็จ'); return }
    retiring = false
    setDetail(r.body.objective); msg = 'เลิกใช้แล้ว (ผลเดิมยังเก็บไว้)'
    load()
  }

  // ขั้นถัดไป: ข้อความเดียว + ปุ่มเดียว
  $: offPeriod = d?.offTargetNoCar?.length ? d.offTargetNoCar[d.offTargetNoCar.length - 1] : ''
  $: next = !d ? null
    : d.status === 'retired' ? { tone: 'mut', label: 'สถานะ', text: `เลิกใช้แล้ว: ${d.retireReason || '—'}` }
    : due(d) && d.can?.record ? { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: `บันทึกผล ${periodLabel(d.expectedPeriod)}${d.dueDate ? ` · ภายใน ${d.dueDate}` : ''}${d.missing ? ' (เลยกำหนดแล้ว)' : ''}`, record: true }
    : offPeriod && d.can?.car ? { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: `ผล ${periodLabel(offPeriod)} ไม่ถึงเป้า → เปิด CAR เพื่อหาสาเหตุและแก้ไข`, car: offPeriod }
    : due(d) ? { tone: 'wait', label: 'สถานะ', text: `รอ ${d.ownerName || 'ผู้รับผิดชอบ'} บันทึกผล ${periodLabel(d.expectedPeriod)}${d.missing ? ' (เลยกำหนดแล้ว)' : ''}` }
    : offPeriod ? { tone: 'wait', label: 'สถานะ', text: `ผล ${periodLabel(offPeriod)} ไม่ถึงเป้า · รอผู้รับผิดชอบเปิด CAR` }
    : offNow(d) ? { tone: 'wait', label: 'สถานะ', text: `ผล ${periodLabel(d.latest.period)} ไม่ถึงเป้า · กำลังแก้ไขตาม ${d.latest.carRef}`, carRef: d.latest.carRef }
    : d.latest ? { tone: 'ok', label: 'เป็นปัจจุบัน', text: `ผล ${periodLabel(d.latest.period)} ถึงเป้า${d.expectedPeriod && !hasRes(d.expectedPeriod) ? '' : ' · ยังไม่ถึงกำหนดงวดถัดไป'}` }
    : { tone: 'mut', label: 'สถานะ', text: 'ยังไม่ถึงกำหนดบันทึกผลงวดแรก' }

  function onKey(k) { if (k.key === 'Escape' && !retiring && (d || creating)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">วัตถุประสงค์คุณภาพ (KPI)</h1>
      <p class="pg-sub pg-flow">ตั้งเป้า → บันทึกผลทุกงวด → ไม่ถึงเป้าเปิด CAR · ผลเข้าการทบทวนฝ่ายบริหารอัตโนมัติ</p>
    </div>
    {#if canCreate}<div class="pg-act"><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> เพิ่มตัวชี้วัด</button></div>{/if}
  </div>

  <div class="kcards">
    <button class="kcard" class:on={tab === 'active'} on:click={() => (tab = 'active')}><span class="kc-ic k-ok"><Icon name="circle-check" size={19} /></span><b>{kMet}<small>/{act.length}</small></b><span>ถึงเป้าในงวดล่าสุด</span></button>
    <button class="kcard {kOff ? 'k-red' : ''}" class:on={tab === 'off'} on:click={() => (tab = 'off')}><span class="kc-ic"><Icon name="trending-down" size={19} /></span><b>{kOff}</b><span>ไม่ถึงเป้า</span></button>
    <button class="kcard {kMissing ? 'k-red' : kDue ? 'k-amber' : ''}" class:on={tab === 'due'} on:click={() => (tab = 'due')}><span class="kc-ic"><Icon name="clock" size={19} /></span><b>{kDue}</b><span>ยังไม่บันทึกงวดนี้{kMissing ? ` · เลยกำหนด ${kMissing}` : ''}</span></button>
    <button class="kcard {kNoCar ? 'k-amber' : ''}" class:on={tab === 'off'} on:click={() => (tab = 'off')}><span class="kc-ic"><Icon name="flag" size={19} /></span><b>{kNoCar}</b><span>ไม่ถึงเป้า ยังไม่เปิด CAR</span></button>
  </div>

  <div class="split kpi-split {d || creating ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัส ชื่อตัวชี้วัด ผู้รับผิดชอบ" aria-label="ค้นหาตัวชี้วัด" /></label>
        <select class="lsel" bind:value={dept} aria-label="แผนก">
          <option value="">ทุกแผนก</option>
          {#each deptsUsed as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}
        </select>
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading && !objectives.length}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="target" size={38} stroke={1.5} />
          <p>{needle || dept ? 'ไม่พบตัวชี้วัดที่ตรงกับคำค้น' : !objectives.length ? 'ยังไม่มีวัตถุประสงค์คุณภาพในระบบ' : tab === 'mine' ? 'ไม่มีตัวชี้วัดของคุณหรือแผนกคุณ' : 'ไม่มีตัวชี้วัดในแท็บนี้'}</p>
          {#if !objectives.length && canCreate}<button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> เพิ่มตัวชี้วัดแรก</button>{/if}
          {#if !objectives.length && !canCreate}<p class="fh">ผู้อนุมัติ (QMR) เป็นผู้กำหนดวัตถุประสงค์คุณภาพ</p>{/if}
        </div>
      {:else}
        <table class="dtable">
          <thead><tr><th>รหัส</th><th>ตัวชี้วัด</th><th class="c-who">ผู้รับผิดชอบ</th><th class="c-val">เป้า / ผลล่าสุด</th><th class="c-sp">แนวโน้ม</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as o (o.id)}
              {@const st = stOf(o)}
              <tr class:sel={d?.id === o.id} tabindex="0" on:click={() => openDetail(o)} on:keydown={(k) => k.key === 'Enter' && openDetail(o)}>
                <td class="c-ref"><span class="ref">{o.code}</span></td>
                <td class="c-title"><span class="t">{o.title}</span><span class="s">{o.dept ? DEPTNAME[o.dept] || o.dept : 'ไม่ระบุแผนก'} · {FREQ[o.frequency]}</span></td>
                <td class="c-who">{o.ownerName || '—'}</td>
                <td class="c-val">
                  <span class="tv"><span class="tgt">เป้า {cmp(o)} {fmtNum(o.target)}{o.unit ? ' ' + o.unit : ''}</span>
                    {#if o.latest}<b class={o.latest.met ? 'v-ok' : 'v-ng'}>{fmtNum(o.latest.actual)}{o.unit ? ' ' + o.unit : ''}</b>{#if o.trend === 'better'}<span class="v-ok" title="ดีขึ้นจากงวดก่อน"><Icon name="trending-up" size={14} /></span>{:else if o.trend === 'worse'}<span class="v-ng" title="แย่ลงจากงวดก่อน"><Icon name="trending-down" size={14} /></span>{/if}
                      <span class="pd">{periodLabel(o.latest.period)}</span>
                    {:else}<span class="pd">ยังไม่มีผล</span>{/if}
                  </span>
                </td>
                <td class="c-sp"><KpiSpark results={o.results} target={o.target} label={resLabel(o)} /></td>
                <td class="c-st"><span class="stp s-{st[0]}">{st[1]}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
        <p class="kpi-note">เส้นประ = เป้าหมาย · จุดเขียว = ถึงเป้า · จุดแดง = ไม่ถึงเป้า · ต้องบันทึกผลภายใน {graceDays} วันหลังสิ้นงวด</p>
      {/if}
    </section>

    {#if creating}
      <aside class="dpanel" aria-label="เพิ่มตัวชี้วัดใหม่">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>เพิ่มตัวชี้วัดใหม่</h2><p>ISO 9001 ข้อ 6.2: วัดได้ มีผู้รับผิดชอบ มีแผน · รหัสออกให้อัตโนมัติ</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <KpiFields bind:f part="core" {errs} />
          <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (แผนก วิธีคำนวณ ทรัพยากร)'}</button>
          {#if more}<KpiFields bind:f part="more" />{/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={saving} on:click={submitCreate}>{saving ? 'กำลังบันทึก…' : 'สร้างตัวชี้วัด'}</button>
        </footer>
      </aside>
    {:else if d && e}
      {@const st = stOf(d)}
      <aside class="dpanel" aria-label="รายละเอียด {d.code}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{d.code} <span class="stp s-{st[0]}">{st[1]}</span></div>
            <h2>{d.title}</h2>
            <p>{d.dept ? DEPTNAME[d.dept] || d.dept : 'ไม่ระบุแผนก'} · {FREQ[d.frequency]} · ผู้รับผิดชอบ {d.ownerName || '—'}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          <div class="kstat">
            <div><span>เป้าหมาย</span><b>{cmp(d)} {fmtNum(d.target)}<small> {d.unit}</small></b></div>
            <div><span>ผลล่าสุด{d.latest ? ' · ' + periodLabel(d.latest.period) : ''}</span>{#if d.latest}<b class={d.latest.met ? 'v-ok' : 'v-ng'}>{fmtNum(d.latest.actual)}<small> {d.unit}</small></b>{:else}<b class="v-mut">—</b>{/if}</div>
            <div><span>ถึงเป้า</span><b>{d.rate === null ? '—' : d.rate + '%'}<small> {d.achieved}/{d.measured} งวด</small></b></div>
          </div>
          {#if d.results.length > 1}<div class="kbig"><KpiSpark results={d.results} target={d.target} w={400} h={70} fluid label={resLabel(d)} /></div>{/if}

          {#if msg}<div class="save-ok">{msg}</div>{/if}

          <div class="nextbox t-{rec ? 'act' : next.tone}" bind:this={recEl}>
            {#if rec}
              <div class="nb-l">{next.record ? 'ขั้นถัดไปของคุณ' : 'บันทึก / แก้ผลงวด'}</div>
              <div class="kr fgrid">
                <label class="fld"><span class="fl">งวด</span>
                  <select bind:value={rec.period} on:change={fillRecord}>{#each recPeriods as p}<option value={p}>{periodLabel(p)}{hasRes(p) ? ' (มีผลแล้ว)' : ''}</option>{/each}</select></label>
                <label class="fld"><span class="fl">ผลที่วัดได้ ({d.unit || 'หน่วย'}) <em>*</em></span>
                  <input data-f="actual" type="number" step="any" bind:value={rec.actual} on:input={() => (recErr = '')} aria-invalid={!!recErr} on:keydown={(k) => k.key === 'Enter' && saveRecord()} /></label>
              </div>
              <div class="kr-cmp">เป้า {cmp(d)} {fmtNum(recTarget)} {d.unit}{#if recMet !== null}{' → '}<b class={recMet ? 'v-ok' : 'v-ng'}>{recMet ? 'ถึงเป้า' : 'ไม่ถึงเป้า'}</b>{/if}</div>
              {#if recErr}<span class="ferr">{recErr}</span>{/if}
              {#if recMore}
                <label class="fld kr"><span class="fl">หลักฐาน (รหัสเอกสาร/เลขที่บันทึก/ลิงก์)</span><input bind:value={rec.evidence} placeholder="เช่น FM-QC-005 ต.ค. 69" /></label>
                <label class="fld kr"><span class="fl">หมายเหตุ / วิเคราะห์ผล</span><textarea rows="2" bind:value={rec.note} placeholder="สาเหตุที่ผลเปลี่ยนแปลง ปัจจัยที่เกี่ยวข้อง"></textarea></label>
              {:else}
                <button class="more-tg" on:click={() => (recMore = true)}><Icon name="chevron-down" size={15} /> ใส่หลักฐาน / หมายเหตุ</button>
              {/if}
              {#if recOld}<span class="fh">งวดนี้บันทึกไว้แล้ว ({fmtNum(recOld.actual)} {d.unit} โดย {recOld.recordedName}) — บันทึกใหม่จะแทนค่าเดิม ค่าเดิมเก็บในบันทึกการใช้งาน</span>{/if}
              <div class="flex gap-2 flex-wrap">
                <button class="btn-pri" disabled={busy} on:click={saveRecord}><Icon name="save" size={15} /> {busy ? 'กำลังบันทึก…' : 'บันทึกผล'}</button>
                <button class="btn-sec" on:click={() => (rec = null)}>ยกเลิก</button>
              </div>
            {:else}
              <div class="nb-l">{next.label}</div>
              <div class="nb-t">{next.text}</div>
              {#if next.record}
                <button class="btn-pri" on:click={() => startRecord('')}><Icon name="pen-line" size={15} /> กรอกผล {periodLabel(d.expectedPeriod)}</button>
              {:else if next.car}
                {#if carAsk?.from === 'next'}
                  <div class="nb-ask">ยืนยันเปิด CAR สำหรับผล {periodLabel(next.car)}?</div>
                  <div class="flex gap-2 flex-wrap">
                    <button class="btn-pri" disabled={busy} on:click={() => raiseCar(next.car)}>{busy ? 'กำลังเปิด…' : 'ยืนยันเปิด CAR'}</button>
                    <button class="btn-sec" on:click={() => (carAsk = null)}>ยกเลิก</button>
                  </div>
                {:else}
                  <button class="btn-pri" on:click={() => (carAsk = { period: next.car, from: 'next' })}><Icon name="flag" size={15} /> เปิด CAR</button>
                {/if}
              {:else if next.carRef}
                <button class="btn-sec" on:click={() => gotoCar(next.carRef)}><Icon name="external-link" size={15} /> ดู {next.carRef}</button>
              {:else if d.can?.record}
                <button class="btn-sec" on:click={() => startRecord(recentPeriods(d.frequency)[0])}><Icon name="pen-line" size={15} /> บันทึก/แก้ผลงวดอื่น</button>
              {/if}
            {/if}
          </div>
          {#if actErr}<div class="merr">{actErr}</div>{/if}

          <details class="dsec" open>
            <summary>ผลรายงวด ({d.results.length})</summary>
            {#if d.results.length}
              <table class="khist">
                <thead><tr><th>งวด</th><th class="r">ผล</th><th class="r">เป้า</th><th></th></tr></thead>
                <tbody>
                  {#each [...d.results].reverse() as r (r.period)}
                    <tr>
                      <td>{periodLabel(r.period)}
                        {#if r.note || r.evidence}<span class="kh-s">{r.note}{r.note && r.evidence ? ' · ' : ''}{r.evidence ? 'หลักฐาน: ' + r.evidence : ''}</span>{/if}
                        <span class="kh-s">{r.recordedName} · {fmtWhen(r.recordedAt)}</span>
                      </td>
                      <td class="r"><b class={r.met ? 'v-ok' : 'v-ng'}>{fmtNum(r.actual)}</b></td>
                      <td class="r kh-t">{cmp(d)} {fmtNum(r.target)}</td>
                      <td class="kh-a">
                        {#if r.carRef}<button class="kh-car" on:click={() => gotoCar(r.carRef)}>{r.carRef}</button>
                        {:else if !r.met && d.can?.car}
                          {#if carAsk?.from === 'row' && carAsk.period === r.period}
                            <button class="kh-btn danger" disabled={busy} on:click={() => raiseCar(r.period)}>ยืนยัน</button><button class="kh-btn" on:click={() => (carAsk = null)}>ไม่</button>
                          {:else}<button class="kh-btn danger" on:click={() => (carAsk = { period: r.period, from: 'row' })}>เปิด CAR</button>{/if}
                        {:else if !r.met}<span class="stp s-off">ไม่ถึง</span>{/if}
                        {#if d.can?.record}<button class="ibtn kh-ed" title="แก้ผลงวดนี้" aria-label="แก้ผล {periodLabel(r.period)}" on:click={() => startRecord(r.period)}><Icon name="pencil" size={14} /></button>{/if}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {:else}<p class="dtext fh">ยังไม่มีผลที่บันทึก</p>{/if}
          </details>

          {#key fk}
            <details class="dsec" open={editable}>
              <summary>ตัวชี้วัดและแผนการบรรลุ</summary>
              <KpiFields bind:f={e} part="core" disabled={!editable} {errs} editing />
            </details>
            <details class="dsec">
              <summary>วิธีวัดและรายละเอียด</summary>
              <KpiFields bind:f={e} part="more" disabled={!editable} />
            </details>
          {/key}

          <p class="fh">สร้างโดย {d.createdName || '—'} · {fmtWhen(d.createdAt)} · แก้ไขล่าสุด {fmtWhen(d.updatedAt)}</p>
          {#if d.can?.retire}<button class="link-danger" on:click={() => (retiring = true)}>เลิกใช้ตัวชี้วัดนี้</button>{/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>

        {#if editable && dirty}
          <footer class="dp-f">
            <span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>
            <button class="btn-sec" disabled={saving} on:click={() => setDetail(d)}>ยกเลิกการแก้ไข</button>
            <button class="btn-pri" disabled={saving} on:click={saveDetail}>{saving ? 'กำลังบันทึก…' : 'บันทึกการแก้ไข'}</button>
          </footer>
        {/if}
      </aside>
    {/if}
  </div>
</div>
{#if d || creating}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if retiring && d}
  <DecisionDialog title="เลิกใช้ตัวชี้วัด" message="{d.code} · {d.title} — ผลเดิมยังเก็บไว้" {me} commentLabel="เหตุผลการเลิกใช้" commentRequired
    withPin={false} confirmLabel="เลิกใช้" danger on:confirm={onRetire} on:cancel={() => (retiring = false)} />
{/if}

<style>
  .kcard b small { font-size: 15px; font-weight: 500; color: var(--mut); }
  .kc-ic.k-ok { background: #E5F5EC; color: var(--ok); }
  .stp.s-off { background: #FDECEA; color: var(--danger); }
  .stp.s-retired { background: var(--canvas); color: var(--faint); }
  .v-ok { color: var(--ok); }
  .v-ng { color: var(--danger); }
  .v-mut { color: var(--faint); }
  .dtable .c-st { white-space: nowrap; }
  .dtable .c-val { white-space: nowrap; }
  .tv { display: flex; flex-wrap: wrap; align-items: center; column-gap: 4px; max-width: 170px; }
  .tv .tgt { flex-basis: 100%; font-size: 12.5px; color: var(--mut); }
  .tv b { font-weight: 600; }
  .tv .pd { flex-basis: 100%; font-size: 12px; color: var(--faint); }
  .dtable .c-sp { vertical-align: middle; }
  .kpi-note { margin: 0; padding: 10px 14px; font-size: 12.5px; color: var(--faint); border-top: 1px solid var(--line); }
  .split.has-panel .dtable .c-sp { display: none; }
  @media (max-width: 1199px) { .split.has-panel .dtable .c-sp { display: table-cell; } }
  @media (max-width: 760px) {
    .dtable .c-val { grid-column: 1; }
    .dtable .c-sp, .split.has-panel .dtable .c-sp { display: block; grid-column: 2; text-align: right; align-self: center; }
    .tv { max-width: none; }
    .kc-ic { display: none; }
  }

  .kstat { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
  .kstat > div { border: 1px solid var(--line); border-radius: 10px; padding: 8px 10px; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .kstat span { font-size: 12px; color: var(--mut); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .kstat b { font-size: 19px; font-weight: 600; line-height: 1.2; overflow-wrap: anywhere; }
  .kstat small { font-size: 12px; font-weight: 400; color: var(--mut); margin-left: 3px; }
  .kbig { padding: 6px 4px 0; }

  .nextbox .kr { width: 100%; }
  .kr-cmp { font-size: 13.5px; color: var(--mut); }
  .nb-ask { font-size: 14px; font-weight: 500; color: var(--ink); }

  .khist { width: 100%; border-collapse: collapse; font-size: 13.5px; }
  .khist th { text-align: left; font-size: 12px; font-weight: 500; color: var(--mut); padding: 6px 6px; border-bottom: 1px solid var(--line); }
  .khist td { padding: 8px 6px; border-bottom: 1px solid var(--line); vertical-align: top; color: var(--ink); }
  .khist tr:last-child td { border-bottom: 0; }
  .khist .r { text-align: right; white-space: nowrap; }
  .kh-t { color: var(--mut); }
  .kh-s { display: block; font-size: 12px; color: var(--mut); margin-top: 2px; overflow-wrap: anywhere; }
  .kh-a { text-align: right; white-space: nowrap; }
  .kh-btn, .kh-car { height: 28px; padding: 0 8px; border-radius: 8px; border: 1px solid var(--line); background: #fff; font: inherit; font-size: 12.5px; color: var(--ink); cursor: pointer; }
  .kh-btn + .kh-btn { margin-left: 4px; }
  .kh-btn.danger { color: var(--danger); border-color: #F5C2BC; }
  .kh-car { color: var(--brand); border-color: #C9DAF4; }
  .kh-ed { width: 28px; height: 28px; vertical-align: middle; }
</style>
