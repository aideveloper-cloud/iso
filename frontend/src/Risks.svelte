<script>
  // ทะเบียนความเสี่ยงและโอกาส (ISO 9001:2015 ข้อ 6.1 · บริบท 4.1 · ผู้มีส่วนได้ส่วนเสีย 4.2)
  //   รายการแบบตาราง + แผงขวา: ประเมิน (แตะตาราง 5×5) → แผนจัดการ + ผู้รับผิดชอบ → ทบทวนผลตามกำหนด (ประเมินซ้ำ + ประสิทธิผล)
  //   ต้องมีมาตรการเชิงระบบ → เปิด PAR จากแผงเดียวกัน แล้วติดตามสถานะใบ PAR ได้ที่นี่
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DecisionDialog from './DecisionDialog.svelte'
  import Icon from './Icon.svelte'
  import RisksScore, { lvl, LEVEL } from './RisksScore.svelte'
  export let me = null
  export let focus = '' // เลขที่รายการที่ต้องเปิดทันที (จากงานของฉัน/กระดิ่ง)
  const dispatch = createEventDispatcher()

  const KIND = { risk: 'ความเสี่ยง', opportunity: 'โอกาส' }
  const CONTEXT = { internal: 'ประเด็นภายใน (4.1)', external: 'ประเด็นภายนอก (4.1)', party: 'ผู้มีส่วนได้ส่วนเสีย (4.2)', process: 'กระบวนการ', other: 'อื่น ๆ' }
  const TREAT = {
    risk: { avoid: 'หลีกเลี่ยง', reduce: 'ลดความเสี่ยง', transfer: 'ถ่ายโอน', accept: 'ยอมรับ' },
    opportunity: { exploit: 'คว้าโอกาส', enhance: 'เพิ่มโอกาส', accept: 'เฝ้าติดตาม' },
  }
  const TREAT_HINT = {
    avoid: 'เลิก/เปลี่ยนวิธีทำงานเพื่อไม่ให้เกิดเลย', reduce: 'มีมาตรการลดโอกาสเกิดหรือผลกระทบ', transfer: 'โอนให้ประกันหรือผู้รับจ้างรับผิดชอบ',
    accept: 'ยอมรับไว้ตามเดิมและเฝ้าติดตาม — ใส่เหตุผลในช่องแผน', exploit: 'ลงมือทำเพื่อให้ได้ประโยชน์นี้', enhance: 'เพิ่มโอกาสที่จะเกิดหรือขยายประโยชน์',
  }
  const EFF = { effective: 'ได้ผล', not_effective: 'ยังไม่ได้ผล', pending: 'ยังประเมินไม่ได้' }
  const EVENT = { create: 'บันทึกรายการ', edit: 'แก้ไข', review: 'ทบทวน', close: 'ปิดรายการ', reopen: 'เปิดใหม่', par: 'เปิด PAR' }
  const ACT_ST = { open: 'แจ้งแล้ว', in_progress: 'กำลังแก้ไข', verify: 'รอทวนสอบ', closed: 'ปิดแล้ว', cancelled: 'ยกเลิก' }
  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  const plusDays = (n) => new Date(Date.now() + 7 * 3600e3 + n * 864e5).toISOString().slice(0, 10)
  $: writer = me && me.role !== 'viewer'

  let list = [], acts = {}, loading = true, err = ''
  let tab = 'active', lv = '', q = '', cell = null, heatOpen = false
  async function load() {
    loading = true; err = ''
    try {
      const [r, a] = await Promise.all([api.risks(), api.actions().catch(() => [])])
      if (r.error) throw new Error(r.error)
      list = r
      acts = Object.fromEntries((Array.isArray(a) ? a : []).map((x) => [x.refNo, x]))
    } catch (x) { err = 'โหลดทะเบียนไม่สำเร็จ: ' + x.message }
    loading = false
    if (focus) { const x = list.find((y) => y.refNo === focus); focus = ''; if (x) openDetail(x) }
  }
  onMount(load)

  // ใบ PAR ที่ผูกไว้: เลยกำหนดเมื่อยังไม่เสร็จและเลยวันกำหนดแก้
  const parOf = (r) => (r.actionRef ? acts[r.actionRef] : null)
  const parLate = (r) => { const a = parOf(r); return !!a && ['open', 'in_progress'].includes(a.status) && a.dueDate && a.dueDate < today() }
  const dueSoon = (r) => r.status !== 'closed' && r.reviewDue && r.reviewDue <= plusDays(30)
  const live = (r) => r.status !== 'closed'

  const TABS = [
    ['active', 'ยังติดตาม', live],
    ['review', 'ต้องทบทวน', (r) => live(r) && (r.reviewOverdue || dueSoon(r) || r.gaps.length > 0 || parLate(r))],
    ['mine', 'ของฉัน', (r) => live(r) && r.ownerCode === me?.empCode],
    ['closed', 'ปิดแล้ว', (r) => r.status === 'closed'],
    ['all', 'ทั้งหมด', () => true],
  ]
  // ตัวกรองระดับ (การ์ดด้านบน = ตัวกรองเดียวกัน)
  const LV = {
    high: ['ความเสี่ยงสูง', (r) => r.kind === 'risk' && r.level === 'high'],
    medium: ['ความเสี่ยงกลาง', (r) => r.kind === 'risk' && r.level === 'medium'],
    low: ['ความเสี่ยงต่ำ', (r) => r.kind === 'risk' && r.level === 'low'],
    opp: ['โอกาส', (r) => r.kind === 'opportunity'],
    par: ['มาตรการ (PAR) เลยกำหนด', parLate],
  }
  $: needle = q.trim().toLowerCase()
  $: searched = list.filter((r) => !needle || [r.refNo, r.title, r.ownerName, r.process, r.party, r.actionRef, DEPTNAME[r.dept]].some((s) => (s || '').toLowerCase().includes(needle)))
  $: base = searched.filter((r) => !lv || LV[lv][1](r))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: kc = Object.fromEntries(Object.entries(LV).map(([k, [, fn]]) => [k, list.filter((r) => live(r) && fn(r)).length]))
  $: heat = (() => { const m = {}; for (const r of base) if (live(r)) { const k = r.likelihood + ':' + r.impact; m[k] = (m[k] || 0) + 1 } return m })()
  $: rows = base.filter(TABS.find(([k]) => k === tab)[2]).filter((r) => !cell || (r.likelihood === cell[0] && r.impact === cell[1]))
    .slice().sort((a, b) => Number(!!b.reviewOverdue) - Number(!!a.reviewOverdue) || b.score - a.score || (a.reviewDue || '9').localeCompare(b.reviewDue || '9') || a.refNo.localeCompare(b.refNo))
  const stOf = (r) => (r.status === 'closed' ? ['closed', 'ปิดแล้ว'] : r.reviewOverdue ? ['overdue', 'เลยกำหนดทบทวน'] : r.gaps.length ? ['gaps', 'ข้อมูลไม่ครบ']
    : r.status === 'open' ? ['open', 'รอทบทวนผล'] : ['monitor', 'ติดตามอยู่'])
  function pickLv(k) { lv = lv === k ? '' : k; cell = null }

  // ---- เลือกพนักงาน ----
  let people = [], pq = ''
  async function findPeople() {
    if (!pq.trim()) { people = []; return }
    try { people = (await api.employees(pq.trim())).slice(0, 8) } catch (x) { people = [] }
  }
  function pickPerson(t, p) { t.ownerCode = p.empCode; t.ownerName = p.nameTh; pq = p.nameTh; people = []; if (t === f) { f = f; ferr.owner = '' } else e = e }

  // ---- บันทึกรายการใหม่ (แผงขวา) ----
  const KEYS = ['title', 'detail', 'context', 'party', 'process', 'dept', 'ownerCode', 'likelihood', 'impact', 'existingControls', 'treatment', 'plan', 'residualLikelihood', 'residualImpact', 'reviewDue']
  const NUMS = ['likelihood', 'impact', 'residualLikelihood', 'residualImpact']
  const blank = (k = 'risk') => ({ kind: k, title: '', detail: '', context: '', party: '', process: '', dept: me?.dept || '', ownerCode: me?.empCode || '', ownerName: me?.name || '', likelihood: 3, impact: 3, existingControls: '', treatment: '', plan: '', residualLikelihood: 0, residualImpact: 0, reviewDue: '' })
  const needPlan = (x) => ['high', 'medium'].includes(lvl(x.likelihood * x.impact)) && x.treatment !== 'accept'
  let f = null, more = false, saving = false, formErr = '', ferr = {}, titleEl, planEl, ownerEl, treatEl
  function openCreate() { d = null; e = null; rv = null; f = blank(); more = false; formErr = ''; ferr = {}; pq = f.ownerName; people = [] }
  function setKind(k) { if (f.kind !== k) { f.kind = k; f.treatment = '' } }
  async function submitCreate() {
    ferr = {}
    if (!f.title.trim()) ferr.title = f.kind === 'risk' ? 'กรุณาระบุความเสี่ยง' : 'กรุณาระบุโอกาส'
    if (!f.treatment) ferr.treat = 'เลือกแนวทางจัดการ'
    if (!f.ownerCode) ferr.owner = 'เลือกผู้รับผิดชอบจากรายชื่อ'
    if (needPlan(f) && !f.plan.trim()) ferr.plan = 'ระดับกลางขึ้นไปต้องมีแผน/มาตรการ'
    const first = ferr.title ? titleEl : ferr.treat ? treatEl : ferr.owner ? ownerEl : ferr.plan ? planEl : null
    if (first) { first.focus?.(); first.scrollIntoView?.({ block: 'center' }); return }
    saving = true; formErr = ''
    const fields = Object.fromEntries(KEYS.map((k) => [k, NUMS.includes(k) ? Number(f[k]) : f[k]]))
    const r = await api.riskCreate({ ...fields, kind: f.kind })
    saving = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    f = null
    setDetail(r.body.risk)
    msg = `บันทึก ${r.body.risk.refNo} แล้ว`
    load()
  }

  // ---- รายละเอียด / แก้ไขในแผง ----
  let d = null, e = null, msg = '', busy = false
  async function openDetail(x) {
    msg = ''; formErr = ''; f = null; rv = null; parAsk = false
    const r = await api.risk(x.id)
    if (r.error) { err = 'เปิดรายการไม่สำเร็จ: ' + r.error; return }
    setDetail(r.risk)
  }
  function setDetail(x) { d = x; e = JSON.parse(JSON.stringify(x)); pq = x.ownerName || ''; people = [] }
  function closePanel() { d = null; e = null; f = null; rv = null; parAsk = false }
  $: dirty = d && e && KEYS.some((k) => String(e[k] ?? '') !== String(d[k] ?? ''))
  $: editable = !!d?.can?.edit
  $: eLv = e ? lvl(e.likelihood * e.impact) : ''
  async function saveDetail() {
    saving = true; formErr = ''
    const fields = Object.fromEntries(KEYS.filter((k) => String(e[k] ?? '') !== String(d[k] ?? '')).map((k) => [k, NUMS.includes(k) ? Number(e[k]) : e[k]]))
    const r = await api.riskUpdate(d.id, d.version, fields)
    saving = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return false }
    setDetail(r.body.risk); msg = 'บันทึกการแก้ไขแล้ว'; load()
    return true
  }

  // ---- ทบทวนผล (ประเมินซ้ำ + ประสิทธิผล + กำหนดครั้งถัดไป) ----
  let rv = null, rvErr = '', rvNote
  async function startReview() {
    if (dirty && !(await saveDetail())) return
    rv = { likelihood: d.likelihood, impact: d.impact, effectiveness: d.effectiveness === 'pending' ? 'effective' : d.effectiveness, note: '', nextReview: plusDays(d.level === 'high' ? 90 : 365) }
    rvErr = ''; msg = ''
  }
  $: rvLv = rv ? lvl(rv.likelihood * rv.impact) : ''
  async function saveReview() {
    if (!rv.note.trim()) { rvErr = 'กรุณาบันทึกผลการทบทวน/หลักฐาน'; rvNote?.focus(); return }
    if (!rv.nextReview || rv.nextReview <= today()) { rvErr = 'กำหนดวันทบทวนครั้งถัดไป (หลังวันนี้)'; return }
    busy = true; rvErr = ''
    const r = await api.riskReview(d.id, { version: d.version, likelihood: Number(rv.likelihood), impact: Number(rv.impact), effectiveness: rv.effectiveness, note: rv.note, nextReview: rv.nextReview })
    busy = false
    if (!r.ok) { rvErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    rv = null; setDetail(r.body.risk); msg = 'บันทึกการทบทวนแล้ว'; load()
  }

  // ---- ปิด / เปิดใหม่ (ผู้อนุมัติ พร้อมเหตุผล) ----
  let deciding = null // close | reopen
  const DECIDE = {
    close: { title: 'ปิดรายการ', label: 'ปิดรายการ', comment: 'เหตุผลการปิด (เช่น ความเสี่ยงหมดไป/กระบวนการยกเลิก)', danger: true },
    reopen: { title: 'เปิดรายการใหม่', label: 'เปิดใหม่', comment: 'เหตุผลการเปิดใหม่' },
  }
  $: dd = deciding ? DECIDE[deciding] : null
  async function onDecide(ev) {
    const { comment, fail } = ev.detail
    const r = await api.riskAct(d.id, d.version, deciding, comment)
    if (!r.ok) { fail(r.body.error || 'ไม่สำเร็จ'); return }
    msg = deciding === 'close' ? 'ปิดรายการแล้ว' : 'เปิดใหม่แล้ว'
    deciding = null; setDetail(r.body.risk); load()
  }

  // ---- เปิด PAR ----
  let parAsk = false
  async function raisePar() {
    if (dirty && !(await saveDetail())) return
    busy = true; formErr = ''
    const r = await api.riskPar(d.id)
    busy = false; parAsk = false
    if (!r.ok) { formErr = r.body.error || 'เปิด PAR ไม่สำเร็จ'; return }
    setDetail(r.body.risk); msg = `เปิด ${r.body.risk.actionRef} แล้ว — ติดตามต่อที่เมนู CAR / PAR`; load()
  }
  const gotoPar = (ref) => dispatch('goto', { tab: 'act', ref })

  // ---- ขั้นถัดไป: ข้อความเดียว + ปุ่มเดียว ----
  $: par = d && acts ? parOf(d) : null
  $: next = !d ? null
    : d.status === 'closed' ? { tone: 'ok', label: 'ปิดแล้ว', text: `เหตุผล: ${d.closeReason || '—'}`, reopen: d.can?.reopen }
    : d.gaps?.length && d.can?.edit ? { tone: 'act', text: `กรอกให้ครบ: ${d.gaps.join(', ')} แล้วกด “บันทึก”` }
    : d.gaps?.length ? { tone: 'wait', text: `ยังขาด ${d.gaps.join(', ')} — รอ ${d.ownerName || 'ผู้รับผิดชอบ'} กรอก` }
    : d.reviewOverdue && d.can?.review ? { tone: 'act', text: `เลยกำหนดทบทวน (${d.reviewDue}) — ทบทวนผลหลังดำเนินการ ประเมินระดับใหม่`, review: true }
    : d.reviewOverdue ? { tone: 'wait', text: `เลยกำหนดทบทวน (${d.reviewDue}) — รอ ${d.ownerName || 'ผู้รับผิดชอบ'} ทบทวน` }
    : par && parLate(d) ? { tone: 'act', text: `${par.refNo} เลยกำหนดแก้ (${par.dueDate}) — ติดตามผู้รับผิดชอบ PAR`, par: true }
    : d.status === 'open' && d.can?.review ? { tone: 'act', text: `ดำเนินการตามแผน แล้วทบทวนผลหลังดำเนินการภายใน ${d.reviewDue}`, review: true }
    : d.can?.review ? { tone: 'wait', label: 'ติดตามอยู่', text: `ทบทวนครั้งถัดไป ${d.reviewDue}${d.lastReviewAt ? ` · ล่าสุด ${fmtWhen(d.lastReviewAt)} (${EFF[d.effectiveness] || '—'})` : ''}`, review: true, soft: true }
    : { tone: 'wait', text: `รอ ${d.ownerName || 'ผู้รับผิดชอบ'} ทบทวนภายใน ${d.reviewDue || '—'}` }
  // ขั้นตอน: ประเมิน/วางแผน → ดำเนินการ → ทบทวนผล
  const STEPS = ['ประเมินและวางแผน', 'ดำเนินการตามแผน', 'ทบทวนผล']
  $: stepIdx = !d ? -1 : d.status === 'closed' ? 3 : d.gaps?.length ? 0 : d.status === 'open' ? 1 : 2

  function onKey(k) { if (k.key === 'Escape' && !dd && (d || f)) { if (rv) rv = null; else closePanel() } }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ความเสี่ยงและโอกาส</h1>
      <p class="pg-sub pg-flow">ประเมิน (โอกาสเกิด × ผลกระทบ) → วางแผนจัดการ → ทบทวนผลตามกำหนด · ISO 9001 ข้อ 6.1</p>
    </div>
    {#if writer}<div class="pg-act"><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> บันทึกความเสี่ยง/โอกาส</button></div>{/if}
  </div>

  <div class="kcards rk-cards">
    <button class="kcard {kc.high ? 'k-red' : ''}" class:on={lv === 'high'} on:click={() => pickLv('high')}><span class="kc-ic"><Icon name="alert-triangle" size={19} /></span><b>{kc.high ?? 0}</b><span>ความเสี่ยงสูง</span></button>
    <button class="kcard {kc.medium ? 'k-amber' : ''}" class:on={lv === 'medium'} on:click={() => pickLv('medium')}><span class="kc-ic"><Icon name="shield-alert" size={19} /></span><b>{kc.medium ?? 0}</b><span>ความเสี่ยงกลาง</span></button>
    <button class="kcard k-green" class:on={lv === 'low'} on:click={() => pickLv('low')}><span class="kc-ic"><Icon name="shield-check" size={19} /></span><b>{kc.low ?? 0}</b><span>ความเสี่ยงต่ำ</span></button>
    <button class="kcard" class:on={lv === 'opp'} on:click={() => pickLv('opp')}><span class="kc-ic"><Icon name="lightbulb" size={19} /></span><b>{kc.opp ?? 0}</b><span>โอกาส</span></button>
    <button class="kcard {kc.par ? 'k-red' : ''}" class:on={lv === 'par'} on:click={() => pickLv('par')}><span class="kc-ic"><Icon name="clock" size={19} /></span><b>{kc.par ?? 0}</b><span>PAR เลยกำหนด</span></button>
  </div>

  <div class="split rk-split {d || f ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาเลขที่ เรื่อง ผู้รับผิดชอบ กระบวนการ" aria-label="ค้นหาความเสี่ยงและโอกาส" /></label>
        <select class="lsel" bind:value={lv} on:change={() => (cell = null)} aria-label="ระดับ/ประเภท">
          <option value="">ทุกระดับและประเภท</option>
          {#each Object.entries(LV) as [k, [l]]}<option value={k}>{l}</option>{/each}
        </select>
        <button class="hm-tg" class:on={heatOpen || cell} aria-expanded={heatOpen} on:click={() => (heatOpen = !heatOpen)}><Icon name="layout-grid" size={16} /> ผัง 5×5{#if cell} · {cell[0]}×{cell[1]}{/if}</button>
      </div>
      {#if heatOpen}
        <div class="hm-wrap">
          <div class="hm" role="group" aria-label="ผังระดับ: แตะช่องเพื่อกรอง">
            <span class="hm-y">โอกาสเกิด</span>
            {#each [5, 4, 3, 2, 1] as a}
              <span class="hm-lab">{a}</span>
              {#each [1, 2, 3, 4, 5] as b}
                {@const n = heat[a + ':' + b] || 0}
                <button class="hm-c c-{lvl(a * b)}" class:on={cell && cell[0] === a && cell[1] === b} title="{a} × {b} = {a * b} · {n} รายการ"
                  on:click={() => (cell = cell && cell[0] === a && cell[1] === b ? null : [a, b])}>{n || ''}</button>
              {/each}
            {/each}
            <span></span><span></span>{#each [1, 2, 3, 4, 5] as b}<span class="hm-lab">{b}</span>{/each}
            <span></span><span class="hm-x">ผลกระทบ →</span>
          </div>
          <div class="hm-note">
            <p>ตัวเลข = จำนวนรายการที่ยังติดตามในแต่ละช่อง · แตะช่องเพื่อกรองตาราง</p>
            <p><i class="dot c-high"></i> สูง ≥ 15 &nbsp; <i class="dot c-medium"></i> กลาง 8–14 &nbsp; <i class="dot c-low"></i> ต่ำ ≤ 7</p>
            {#if cell}<button class="lnk" on:click={() => (cell = null)}>ล้างตัวกรองช่อง {cell[0]}×{cell[1]}</button>{/if}
          </div>
        </div>
      {/if}

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="shield-alert" size={38} stroke={1.5} />
          <p>{!list.length ? 'ยังไม่มีรายการ — เริ่มจากประเด็นภายใน/ภายนอก และความต้องการของผู้มีส่วนได้ส่วนเสีย' : needle || lv || cell ? 'ไม่พบรายการที่ตรงกับตัวกรอง' : 'ไม่มีรายการในแท็บนี้'}</p></div>
      {:else}
        <table class="dtable">
          <thead><tr><th>เลขที่</th><th>รายการ</th><th>ระดับ</th><th class="c-who">ผู้รับผิดชอบ</th><th class="c-due">ทบทวนครั้งถัดไป</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as r (r.id)}
              {@const st = stOf(r)}
              <tr class:sel={d?.id === r.id} tabindex="0" on:click={() => openDetail(r)} on:keydown={(k) => k.key === 'Enter' && openDetail(r)}>
                <td class="c-ref"><span class="ref">{r.refNo}</span></td>
                <td class="c-title"><span class="t">{r.title}</span>
                  <span class="s">{KIND[r.kind]}{r.treatment ? ' · ' + (TREAT[r.kind][r.treatment] || '') : ''}{r.dept ? ' · ' + (DEPTNAME[r.dept] || r.dept) : ''}{#if r.actionRef} · <span class:late={parLate(r)}>{r.actionRef}{parLate(r) ? ' เลยกำหนด' : ''}</span>{/if}</span></td>
                <td class="c-score"><span class="scp l-{r.level}" class:o={r.kind === 'opportunity'} title="โอกาสเกิด {r.likelihood} × {r.kind === 'risk' ? 'ผลกระทบ' : 'ประโยชน์'} {r.impact}">{LEVEL[r.level] || '—'} {r.score}</span></td>
                <td class="c-who">{r.ownerName || '—'}</td>
                <td class="c-due {r.reviewOverdue ? 'late' : ''}">{r.reviewDue || '—'}</td>
                <td class="c-st"><span class="stp s-{st[0]}" title={r.gaps.length ? 'ยังขาด: ' + r.gaps.join(', ') : ''}>{st[1]}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    {#if f}
      <aside class="dpanel" aria-label="บันทึกความเสี่ยงหรือโอกาสใหม่">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>บันทึก{KIND[f.kind]}ใหม่</h2><p>ผู้บันทึก: {me?.name} · เลขที่ออกให้อัตโนมัติ</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="seg w-full" role="group" aria-label="ประเภท">
            <button class:on={f.kind === 'risk'} on:click={() => setKind('risk')}>ความเสี่ยง</button>
            <button class:on={f.kind === 'opportunity'} on:click={() => setKind('opportunity')}>โอกาส</button>
          </div>
          <label class="fld"><span class="fl">{f.kind === 'risk' ? 'อาจเกิดปัญหาอะไร' : 'โอกาสอะไร'} <em>*</em></span>
            <input bind:this={titleEl} bind:value={f.title} on:input={() => (ferr.title = '')} aria-invalid={!!ferr.title} placeholder={f.kind === 'risk' ? 'เช่น วัตถุดิบเหล็กขาดตลาด ส่งมอบล่าช้า' : 'เช่น ลูกค้ากลุ่มโครงการหมู่บ้านขยายตัว'} />
            {#if ferr.title}<span class="ferr">{ferr.title}</span>{/if}</label>
          <div class="fld"><span class="fl">ระดับ — แตะช่องในตาราง</span>
            <RisksScore bind:l={f.likelihood} bind:i={f.impact} opp={f.kind === 'opportunity'} />
          </div>
          <div class="fld"><span class="fl">แนวทางจัดการ <em>*</em></span>
            <div class="seg w-full" role="group" aria-label="แนวทางจัดการ" tabindex="-1" bind:this={treatEl}>
              {#each Object.entries(TREAT[f.kind]) as [k, l]}<button class:on={f.treatment === k} on:click={() => { f.treatment = k; ferr.treat = '' }}>{l}</button>{/each}
            </div>
            {#if f.treatment}<span class="fh">{TREAT_HINT[f.treatment]}</span>{/if}
            {#if ferr.treat}<span class="ferr">{ferr.treat}</span>{/if}
          </div>
          <label class="fld"><span class="fl">{f.treatment === 'accept' ? 'เหตุผลที่ยอมรับ' : 'แผนจัดการ / มาตรการ'}{#if needPlan(f)} <em>*</em>{/if}</span>
            <textarea bind:this={planEl} rows="3" bind:value={f.plan} on:input={() => (ferr.plan = '')} aria-invalid={!!ferr.plan} placeholder="ทำอะไร ใคร เมื่อไร"></textarea>
            {#if ferr.plan}<span class="ferr">{ferr.plan}</span>{/if}</label>
          <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบ <em>*</em></span>
            <input bind:this={ownerEl} bind:value={pq} on:input={() => { f.ownerCode = ''; ferr.owner = ''; findPeople() }} aria-invalid={!!ferr.owner} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
            {#if f.ownerCode}<span class="fh">เลือก: {f.ownerName} ({f.ownerCode})</span>{/if}
            {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(f, p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
            {#if ferr.owner}<span class="ferr">{ferr.owner}</span>{/if}
          </div>
          <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (ที่มา แผนก มาตรการเดิม เป้าหมาย กำหนดทบทวน)'}</button>
          {#if more}
            <label class="fld"><span class="fl">รายละเอียด / สาเหตุ / ผลที่อาจเกิด</span><textarea rows="2" bind:value={f.detail}></textarea></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">ที่มา</span><select bind:value={f.context}><option value="">— ไม่ระบุ —</option>{#each Object.entries(CONTEXT) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
              <label class="fld"><span class="fl">แผนก</span><select bind:value={f.dept}><option value="">— ไม่ระบุ —</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
              <label class="fld"><span class="fl">ผู้มีส่วนได้ส่วนเสีย</span><input bind:value={f.party} placeholder="ลูกค้า, ผู้ขาย, ชุมชน…" /></label>
              <label class="fld"><span class="fl">กระบวนการ</span><input bind:value={f.process} /></label>
            </div>
            <label class="fld"><span class="fl">มาตรการที่มีอยู่แล้ว</span><input bind:value={f.existingControls} placeholder="เช่น มีผู้ขายสำรอง 2 ราย, ตรวจรับ 100%" /></label>
            <div class="fld"><span class="fl">ระดับเป้าหมายหลังจัดการ (ไม่บังคับ)</span>
              <RisksScore bind:l={f.residualLikelihood} bind:i={f.residualImpact} opp={f.kind === 'opportunity'} allowNone />
            </div>
            <label class="fld"><span class="fl">กำหนดทบทวน</span><input type="date" min={today()} bind:value={f.reviewDue} />
              {#if !f.reviewDue}<span class="fh">ว่างไว้ = อัตโนมัติ ({lvl(f.likelihood * f.impact) === 'high' ? '3 เดือน' : '12 เดือน'})</span>{/if}</label>
          {/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={saving} on:click={submitCreate}>{saving ? 'กำลังบันทึก…' : 'บันทึก'}</button>
        </footer>
      </aside>
    {:else if d && e}
      <aside class="dpanel" aria-label="รายละเอียด {d.refNo}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref"><span class="kb" class:o={d.kind === 'opportunity'}>{KIND[d.kind]}</span> {d.refNo} <span class="stp s-{stOf(d)[0]}">{stOf(d)[1]}</span></div>
            <h2>{d.title}</h2>
            <p>บันทึกโดย {d.createdName} · {fmtWhen(d.createdAt)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          <ol class="flow rk-flow">
            {#each STEPS as l, ix}
              <li class:done={stepIdx > ix} class:cur={stepIdx === ix}><span class="fn">{#if stepIdx > ix}<Icon name="check" size={13} />{:else}{ix + 1}{/if}</span>{l}</li>
            {/each}
          </ol>

          {#if msg}<div class="save-ok">{msg}</div>{/if}

          {#if rv}
            <div class="nextbox t-act rvbox">
              <div class="nb-l">ทบทวนผลและประเมินระดับใหม่ (6.1.2 b)</div>
              <RisksScore bind:l={rv.likelihood} bind:i={rv.impact} prev={[d.likelihood, d.impact]} opp={d.kind === 'opportunity'} />
              <div class="fld w-full"><span class="fl">การจัดการได้ผลหรือไม่</span>
                <div class="seg w-full">{#each Object.entries(EFF) as [k, l]}<button class:on={rv.effectiveness === k} on:click={() => (rv.effectiveness = k)}>{l}</button>{/each}</div>
              </div>
              <label class="fld w-full"><span class="fl">ผลการทบทวน / หลักฐาน <em>*</em></span>
                <textarea bind:this={rvNote} rows="3" bind:value={rv.note} on:input={() => (rvErr = '')} placeholder="ดำเนินการตามแผนแล้วหรือยัง เกิดเหตุการณ์หรือไม่ ใช้ข้อมูลอะไรประเมิน"></textarea></label>
              <label class="fld w-full"><span class="fl">ทบทวนครั้งถัดไป</span><input type="date" min={plusDays(1)} bind:value={rv.nextReview} />
                <span class="fh">แนะนำ: ระดับสูงทุก 3 เดือน ระดับอื่นปีละครั้ง</span></label>
              {#if rvErr}<span class="ferr">{rvErr}</span>{/if}
              <div class="flex gap-2 flex-wrap">
                <button class="btn-pri" disabled={busy} on:click={saveReview}><Icon name="check" size={15} /> {busy ? 'กำลังบันทึก…' : 'บันทึกการทบทวน'}</button>
                <button class="btn-sec" on:click={() => (rv = null)}>ยกเลิก</button>
              </div>
            </div>
          {:else}
            <div class="nextbox t-{next.tone}">
              <div class="nb-l">{next.label || (next.tone === 'act' ? 'ขั้นถัดไปของคุณ' : 'สถานะ')}</div>
              <div class="nb-t">{next.text}</div>
              {#if d.effectiveness === 'not_effective' && d.status !== 'closed'}<div class="nb-warn">ทบทวนครั้งล่าสุด: การจัดการยังไม่ได้ผล — ควรปรับแผนหรือเปิด PAR</div>{/if}
              {#if next.review}
                <button class={next.soft ? 'btn-sec' : 'btn-pri'} on:click={startReview}><Icon name="refresh-cw" size={15} /> {next.soft ? 'ทบทวนตอนนี้' : 'ทบทวนผล'}</button>
              {:else if next.par}
                <button class="btn-pri" on:click={() => gotoPar(par.refNo)}><Icon name="external-link" size={15} /> เปิดดู {par.refNo}</button>
              {:else if next.reopen}
                <button class="btn-sec" on:click={() => (deciding = 'reopen')}><Icon name="rotate-ccw" size={15} /> เปิดใหม่</button>
              {/if}
            </div>
          {/if}

          <details class="dsec" open>
            <summary>การประเมิน <span class="scp l-{eLv}" class:o={d.kind === 'opportunity'}>{LEVEL[eLv] || '—'} {e.likelihood * e.impact}</span></summary>
            <RisksScore bind:l={e.likelihood} bind:i={e.impact} disabled={!editable} opp={d.kind === 'opportunity'} prev={dirty && (e.likelihood !== d.likelihood || e.impact !== d.impact) ? [d.likelihood, d.impact] : null} />
            <label class="fld mt-3"><span class="fl">มาตรการที่มีอยู่แล้ว</span><input bind:value={e.existingControls} disabled={!editable} placeholder="เช่น มีผู้ขายสำรอง 2 ราย" /></label>
          </details>

          <details class="dsec" open>
            <summary>แผนจัดการ (6.1.2 a){#if d.gaps?.length && editable}<span class="gap-n">ขาด {d.gaps.length}</span>{/if}</summary>
            <div class="fld"><span class="fl">แนวทาง</span>
              <div class="seg w-full">{#each Object.entries(TREAT[d.kind]) as [k, l]}<button class:on={e.treatment === k} disabled={!editable} on:click={() => (e.treatment = k)}>{l}</button>{/each}</div>
              {#if e.treatment}<span class="fh">{TREAT_HINT[e.treatment]}</span>{/if}
            </div>
            <label class="fld"><span class="fl">{e.treatment === 'accept' ? 'เหตุผลที่ยอมรับ' : 'แผน / มาตรการ'}{#if needPlan(e)} <em>*</em>{/if}</span>
              <textarea rows="3" bind:value={e.plan} disabled={!editable} placeholder="ทำอะไร ใคร เมื่อไร"></textarea></label>
            <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบ</span>
              <input bind:value={pq} on:input={findPeople} disabled={!editable} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
              {#if e.ownerCode}<span class="fh">{e.ownerName} ({e.ownerCode})</span>{/if}
              {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(e, p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
            </div>
            <label class="fld"><span class="fl">กำหนดทบทวน</span><input type="date" bind:value={e.reviewDue} disabled={!editable} />
              {#if d.reviewOverdue}<span class="ferr">เลยกำหนดแล้ว</span>{/if}</label>
            <div class="fld"><span class="fl">ระดับเป้าหมายหลังจัดการ</span>
              <RisksScore bind:l={e.residualLikelihood} bind:i={e.residualImpact} disabled={!editable} opp={d.kind === 'opportunity'} allowNone />
            </div>
            <div class="parln">
              {#if d.actionRef}
                <span>มาตรการเชิงระบบ: <button class="lnk" on:click={() => gotoPar(d.actionRef)}>{d.actionRef}</button>
                  {#if par}<span class="stp s-{parLate(d) ? 'overdue' : par.status}">{parLate(d) ? 'เลยกำหนด' : ACT_ST[par.status] || par.status}</span>{#if par.dueDate}<span class="fh"> กำหนด {par.dueDate}</span>{/if}{/if}</span>
              {:else if d.can?.par}
                {#if parAsk}
                  <span class="fh">เปิด PAR ให้ {d.ownerName || 'ผู้รับผิดชอบ'} ทำมาตรการนี้? ติดตามต่อที่เมนู CAR / PAR</span>
                  <span class="flex gap-2"><button class="btn-pri" disabled={busy} on:click={raisePar}>{busy ? 'กำลังเปิด…' : 'ยืนยันเปิด PAR'}</button><button class="btn-sec" on:click={() => (parAsk = false)}>ไม่</button></span>
                {:else}
                  <span class="fh">ต้องมีมาตรการเชิงระบบ (แก้ WI, อบรม, เปลี่ยนวิธีทำงาน)?</span>
                  <button class="btn-sec" on:click={() => (parAsk = true)}><Icon name="flag" size={15} /> เปิด PAR</button>
                {/if}
              {:else}
                <span class="fh">ยังไม่มีใบ PAR ผูกไว้</span>
              {/if}
            </div>
          </details>

          <details class="dsec">
            <summary>ที่มา</summary>
            <label class="fld"><span class="fl">รายละเอียด / สาเหตุ / ผลที่อาจเกิด</span><textarea rows="3" bind:value={e.detail} disabled={!editable}></textarea></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">ที่มา</span><select bind:value={e.context} disabled={!editable}><option value="">—</option>{#each Object.entries(CONTEXT) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
              <label class="fld"><span class="fl">แผนก</span><select bind:value={e.dept} disabled={!editable}><option value="">—</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
              <label class="fld"><span class="fl">ผู้มีส่วนได้ส่วนเสีย</span><input bind:value={e.party} disabled={!editable} /></label>
              <label class="fld"><span class="fl">กระบวนการ</span><input bind:value={e.process} disabled={!editable} /></label>
            </div>
            {#if editable}<label class="fld"><span class="fl">ชื่อรายการ</span><input bind:value={e.title} /></label>{/if}
          </details>

          <details class="dsec" open={!!d.lastReviewAt}>
            <summary>ประวัติการทบทวน ({d.history?.length || 0})</summary>
            {#if d.lastReviewAt}<p class="dtext">ล่าสุด {fmtWhen(d.lastReviewAt)} โดย {d.lastReviewBy} · ประสิทธิผล: <b>{EFF[d.effectiveness] || '—'}</b></p>{/if}
            {#if d.history?.length}
              <ul class="hist">
                {#each [...d.history].reverse() as h}
                  <li><span class="h-when">{fmtWhen(h.at)}</span>
                    <span><b>{h.actorName}</b> {EVENT[h.event] || h.event}{#if h.likelihood} · <span class="scp sm l-{lvl(h.likelihood * h.impact)}" class:o={d.kind === 'opportunity'}>{h.likelihood}×{h.impact}={h.likelihood * h.impact}</span>{/if}{#if h.effectiveness} · {EFF[h.effectiveness] || h.effectiveness}{/if}</span>
                    {#if h.note}<span class="h-note">{h.note}</span>{/if}</li>
                {/each}
              </ul>
            {:else}<p class="dtext">ยังไม่มีประวัติ</p>{/if}
          </details>

          {#if d.can?.close}<button class="link-danger" on:click={() => (deciding = 'close')}>ปิดรายการนี้ (ความเสี่ยงหมดไป/ไม่เกี่ยวข้องแล้ว)</button>{/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>

        {#if editable}
          <footer class="dp-f">
            {#if dirty}<span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>{/if}
            <button class="btn-sec" disabled={!dirty || saving} on:click={() => setDetail(d)}>ยกเลิกการแก้ไข</button>
            <button class="btn-pri" disabled={(!dirty && !d.gaps?.length) || saving} on:click={saveDetail}>{saving ? 'กำลังบันทึก…' : 'บันทึก'}</button>
          </footer>
        {/if}
      </aside>
    {/if}
  </div>
</div>
{#if d || f}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if dd}
  <DecisionDialog title={dd.title} message="{d.refNo} · {d.title}" {me} commentLabel={dd.comment} commentRequired withPin={false}
    confirmLabel={dd.label} danger={!!dd.danger} on:confirm={onDecide} on:cancel={() => (deciding = null)} />
{/if}

<style>
  .rk-cards { grid-template-columns: repeat(5, minmax(0, 1fr)); }
  .kcard.k-green .kc-ic { background: #E5F5EC; color: var(--ok); }
  @media (max-width: 1100px) { .rk-cards { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  @media (max-width: 640px) { .rk-cards { grid-template-columns: repeat(2, minmax(0, 1fr)); } .rk-cards .kcard:last-child { grid-column: 1 / 3; } .kc-ic { display: none; } }
  @media (min-width: 1200px) { .split.rk-split.has-panel { grid-template-columns: minmax(0, 1fr) 500px; } }
  @media (max-width: 1199px) { .rk-split .dpanel { width: min(560px, 100%); } }

  .stp.s-monitor { background: #E5F5EC; color: var(--ok); }
  .stp.s-gaps { background: #FDF3E1; color: var(--warn); }
  .stp.s-verify { background: #EEE9FB; color: #5B3FB0; }
  .stp.s-cancelled { background: var(--canvas); color: var(--faint); }
  .scp { display: inline-block; padding: 2px 10px; border-radius: 999px; font-size: 12.5px; font-weight: 700; white-space: nowrap; background: var(--canvas); color: var(--mut); }
  .scp.l-high { background: #FDECEA; color: var(--danger); }
  .scp.l-medium { background: #FDF3E1; color: var(--warn); }
  .scp.l-low { background: #E5F5EC; color: var(--ok); }
  .scp.o { background: #E8EEF8; color: var(--brand); }
  .scp.sm { padding: 0 7px; font-size: 11.5px; }
  .dsec > summary .scp { font-size: 12px; }
  .kb { font-size: 11.5px; font-weight: 700; padding: 1px 8px; border-radius: 6px; background: #FDECEA; color: var(--danger); }
  .kb.o { background: #E8EEF8; color: var(--brand); }
  .dtable .c-score { white-space: nowrap; }
  .dtable .late { color: var(--danger); font-weight: 600; }
  .split.has-panel .dtable .c-due { display: none; }
  @media (max-width: 1199px) { .split.has-panel .dtable .c-due { display: table-cell; } }
  @media (max-width: 760px) {
    .dtable .c-score { grid-column: 1; grid-row: 3; }
    .dtable .c-due, .split.has-panel .dtable .c-due { display: block; grid-column: 2; grid-row: 3; align-self: center; }
    .dtable .c-who, .split.has-panel .dtable .c-who { grid-column: 1 / 3; grid-row: 4; }
    .lsel { flex: 1 1 0; min-width: 0; }
    .hm-tg { flex: 0 0 auto; }
  }
  .rk-flow { grid-template-columns: repeat(3, 1fr); }
  .rvbox { gap: 12px; }
  .rvbox .fld { width: 100%; }
  .parln { margin-top: 12px; padding-top: 12px; border-top: 1px dashed var(--line); display: flex; flex-direction: column; gap: 8px; align-items: flex-start; font-size: 14px; }
  .lnk { color: var(--brand); text-decoration: underline; background: none; border: 0; padding: 0; font: inherit; cursor: pointer; font-weight: 600; }
  .h-note { color: var(--mut); white-space: pre-wrap; overflow-wrap: anywhere; }
  .seg button:disabled { cursor: default; }

  .hm-tg { display: inline-flex; align-items: center; gap: 6px; height: 38px; padding: 0 12px; border: 1px solid var(--line); border-radius: 10px; background: #fff; font: inherit; font-size: 14px; color: var(--mut); cursor: pointer; white-space: nowrap; }
  .hm-tg.on { border-color: var(--brand-600); color: var(--brand); background: var(--brand-light); }
  .hm-wrap { display: flex; gap: 20px; align-items: center; flex-wrap: wrap; padding: 14px 16px; border-bottom: 1px solid var(--line); background: #FBFCFE; }
  .hm { display: grid; grid-template-columns: 14px 14px repeat(5, 38px); gap: 3px; align-items: center; }
  .hm-y { grid-row: 1 / 6; grid-column: 1; writing-mode: vertical-rl; transform: rotate(180deg); font-size: 11px; color: var(--mut); text-align: center; }
  .hm-x { grid-column: 3 / 8; font-size: 11px; color: var(--mut); text-align: center; }
  .hm-lab { font-size: 11px; color: var(--faint); text-align: center; }
  .hm-c { height: 32px; border: 0; border-radius: 6px; font: inherit; font-size: 13px; font-weight: 700; color: var(--ink); cursor: pointer; padding: 0; }
  .hm-c.c-low, .dot.c-low { background: #D6EFE0; }
  .hm-c.c-medium, .dot.c-medium { background: #FBE7BE; }
  .hm-c.c-high, .dot.c-high { background: #F8CFCB; }
  .hm-c.on { box-shadow: 0 0 0 2px #fff, 0 0 0 4px var(--brand); }
  .hm-note { font-size: 12.5px; color: var(--mut); display: flex; flex-direction: column; gap: 6px; min-width: 0; flex: 1 1 200px; }
  .hm-note p { margin: 0; }
  .dot { display: inline-block; width: 10px; height: 10px; border-radius: 3px; vertical-align: middle; }
</style>
