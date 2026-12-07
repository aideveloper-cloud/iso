<script>
  // ผู้ให้บริการภายนอก / ผู้ขาย (ISO 9001:2015 ข้อ 8.4)
  //   รายการแบบตาราง + แท็บสถานะ + แผงขวา: ข้อมูลผู้ขาย · "ประเมินรอบนี้" (ให้คะแนน → คะแนนรวม/เกรดทันที) · ผลประเมินย้อนหลัง · เปลี่ยนสถานะ
  //   เกณฑ์: คุณภาพ 40 · ส่งมอบ 30 · ราคา 15 · บริการ 15 → เกรด A–D → สถานะ + กำหนดประเมินซ้ำ · ผลต่ำ → เปิด CAR แหล่งที่มา "ผู้ขาย"
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import Icon from './Icon.svelte'
  import SuppliersEval from './SuppliersEval.svelte'
  export let me = null
  export let focus = '' // รหัสผู้ขาย (SUP-xxx) ที่ต้องเปิดทันที (จากงานของฉัน/เตรียม Audit)
  const dispatch = createEventDispatcher()

  const STATUS = { approved: 'อนุมัติ', conditional: 'มีเงื่อนไข', blocked: 'ระงับ' }
  const ST_CLS = { approved: 's-closed', conditional: 's-in_progress', blocked: 's-overdue' }
  const CATEGORY = { material: 'วัตถุดิบ / ชิ้นส่วน', outsource: 'จ้างผลิต / จ้างช่วงกระบวนการ', service: 'บริการ (ขนส่ง สอบเทียบ ซ่อม…)', other: 'อื่น ๆ' }
  const CRIT = [['quality', 'คุณภาพ'], ['delivery', 'ส่งมอบ'], ['price', 'ราคา'], ['service', 'บริการ']]
  const EVENT = { create: 'ขึ้นทะเบียน', edit: 'แก้ไขข้อมูล', evaluate: 'ประเมิน', status: 'เปลี่ยนสถานะ', car: 'เปิด CAR' }
  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  const dueText = (p) => p.daysLeft == null || !p.nextEval ? '' : p.daysLeft < 0 ? `เลย ${-p.daysLeft} วัน` : p.daysLeft === 0 ? 'วันนี้' : `อีก ${p.daysLeft} วัน`
  $: writer = !!me && me.role !== 'viewer'
  $: approver = ['approver', 'admin'].includes(me?.role)

  let list = [], loading = true, err = '', q = '', cat = '', only = ''
  let tab = 'due', tabPicked = false
  async function load() {
    loading = true; err = ''
    try {
      const r = await api.suppliers()
      if (r.error) throw new Error(r.error)
      list = r
      if (!tabPicked && !list.some(due)) tab = 'all'
      if (focus) { const x = list.find((y) => y.code === focus); focus = ''; if (x) { tab = 'all'; openDetail(x) } }
    } catch (x) { err = 'โหลดทะเบียนไม่สำเร็จ: ' + x.message }
    loading = false
  }
  onMount(load)

  const due = (p) => p.status !== 'blocked' && ['soon', 'overdue'].includes(p.dueState)
  const TABS = [
    ['due', 'ถึงรอบประเมิน', due],
    ['approved', 'อนุมัติ', (p) => p.status === 'approved'],
    ['conditional', 'มีเงื่อนไข', (p) => p.status === 'conditional'],
    ['blocked', 'ระงับ', (p) => p.status === 'blocked'],
    ['all', 'ทั้งหมด', () => true],
  ]
  const ONLY = { mine: 'ที่ฉันรับผิดชอบประเมิน', poor: 'ผลต่ำ ยังไม่มี CAR', never: 'ยังไม่เคยประเมิน' }
  const onlyFn = { mine: (p) => p.ownerCode === me?.empCode, poor: (p) => p.poorNoCar > 0, never: (p) => p.neverEvaluated }
  function pickTab(k) { tab = k; tabPicked = true }
  $: needle = q.trim().toLowerCase()
  $: base = list.filter((p) => (!cat || p.category === cat) && (!only || onlyFn[only](p))
    && (!needle || [p.code, p.name, p.vendorCode, p.products, p.contact, p.ownerName].some((x) => (x || '').toLowerCase().includes(needle))))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = base.filter(TABS.find(([k]) => k === tab)[2]).slice()
    .sort((a, b) => Number(!!b.evalOverdue) - Number(!!a.evalOverdue) || (a.nextEval || '9').localeCompare(b.nextEval || '9') || a.code.localeCompare(b.code))
  $: k = {
    approved: list.filter((p) => p.status === 'approved').length,
    conditional: list.filter((p) => p.status === 'conditional').length,
    due: list.filter(due).length,
    overdue: list.filter((p) => p.evalOverdue && p.status !== 'blocked').length,
    blocked: list.filter((p) => p.status === 'blocked').length,
    poor: list.filter((p) => p.poorNoCar > 0).length,
  }

  // ---- เลือกพนักงาน (ผู้รับผิดชอบประเมิน) ----
  let people = [], pq = ''
  async function findPeople() {
    if (!pq.trim()) { people = []; return }
    try { people = (await api.employees(pq.trim())).slice(0, 8) } catch (x) { people = [] }
  }
  function pickPerson(target, p) { target.ownerCode = p.empCode; target.ownerName = p.nameTh; pq = p.nameTh; people = []; if (target === f) { f = f; ownerErr = '' } else e = e }

  // ---- ขึ้นทะเบียนผู้ขายใหม่ (ในแผงขวา) ----
  const blank = () => ({ name: '', vendorCode: '', category: 'material', products: '', contact: '', phone: '', email: '', ownerCode: '', ownerName: '', evalMonths: 12, nextEval: '', status: 'conditional', reason: '' })
  let creating = false, f = blank(), more = false, saving = false, formErr = ''
  let nameErr = '', prodErr = '', ownerErr = '', reasonErr = '', nameEl, prodEl, ownerEl, reasonEl
  function openCreate() { d = null; ev = false; f = blank(); more = false; formErr = nameErr = prodErr = ownerErr = reasonErr = ''; pq = ''; people = []; creating = true }
  async function submitCreate() {
    nameErr = prodErr = ownerErr = reasonErr = formErr = ''
    if (!f.name.trim()) { nameErr = 'กรุณาระบุชื่อผู้ขาย'; nameEl?.focus(); return }
    if (!f.products.trim()) { prodErr = 'กรุณาระบุสินค้า/บริการที่ซื้อ'; prodEl?.focus(); return }
    if (!f.ownerCode) { ownerErr = 'เลือกผู้รับผิดชอบประเมินจากรายชื่อ'; ownerEl?.focus(); return }
    if (f.status !== 'conditional' && !f.reason.trim()) { more = true; reasonErr = 'กรุณาระบุเหตุผล/หลักฐาน'; setTimeout(() => reasonEl?.focus(), 0); return }
    saving = true
    const fields = { name: f.name, vendorCode: f.vendorCode, category: f.category, products: f.products, contact: f.contact, phone: f.phone, email: f.email,
      ownerCode: f.ownerCode, evalMonths: Number(f.evalMonths), nextEval: f.status === 'blocked' ? '' : f.nextEval }
    const r = await api.supplierCreate({ ...fields, status: approver ? f.status : 'conditional', reason: f.reason })
    saving = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    creating = false
    setDetail(r.body.supplier)
    msg = `ขึ้นทะเบียน ${d.code} แล้ว`
    load()
  }

  // ---- รายละเอียด ----
  let d = null, e = null, msg = '', dErr = '', ev = false
  async function openDetail(x) {
    msg = ''; dErr = ''; creating = false
    const r = await api.supplier(x.id)
    if (r.error || !r.supplier) { err = 'เปิดข้อมูลไม่สำเร็จ: ' + (r.error || ''); return }
    setDetail(r.supplier)
    // ถึงรอบ/ยังไม่เคยประเมิน → เปิดฟอร์มประเมินให้เลย
    ev = !!d.can?.evaluate && d.status !== 'blocked' && (due(d) || d.neverEvaluated)
  }
  function setDetail(s) { d = s; e = JSON.parse(JSON.stringify(s)); pq = s.ownerName || ''; people = []; stTo = ''; stReason = ''; stErr = ''; carAsk = null }
  function closePanel() { d = null; creating = false; ev = false }
  const EDIT_KEYS = ['name', 'vendorCode', 'category', 'products', 'contact', 'phone', 'email', 'ownerCode', 'evalMonths', 'nextEval']
  $: editable = !!d?.can?.edit
  $: dirty = d && e && EDIT_KEYS.some((x) => String(e[x] ?? '') !== String(d[x] ?? ''))
  async function saveDetail() {
    saving = true; dErr = ''
    const fields = Object.fromEntries(EDIT_KEYS.filter((x) => String(e[x] ?? '') !== String(d[x] ?? '')).map((x) => [x, x === 'evalMonths' ? Number(e[x]) : e[x]]))
    const r = await api.supplierUpdate(d.id, d.version, fields)
    saving = false
    if (!r.ok) { dErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    setDetail(r.body.supplier); msg = 'บันทึกการแก้ไขแล้ว'; load()
  }
  function onEvalSaved(x) {
    setDetail(x.detail); ev = false
    const v = d.evaluations[0]
    msg = `บันทึก ${v?.refNo || 'ผลประเมิน'} แล้ว · เกรด ${v?.grade} (${v?.score}%)` + (v?.poor ? ' — ผลต่ำ ควรเปิด CAR' : '')
    load()
  }

  // ---- เปิด CAR จากผลประเมินต่ำ ----
  let carAsk = null, busy = false
  async function raiseCar(v) {
    busy = true; dErr = ''
    const r = await api.supplierCar(d.id, v.id)
    busy = false
    if (!r.ok) { dErr = r.body.error || 'เปิด CAR ไม่สำเร็จ'; return }
    setDetail(r.body.supplier); msg = `เปิด ${d.evaluations.find((x) => x.id === v.id)?.carRef || 'CAR'} แล้ว`; load()
  }
  const gotoCar = (ref) => dispatch('goto', { tab: 'act', ref })

  // ---- เปลี่ยนสถานะ (ผู้อนุมัติขึ้นไป) ----
  let stTo = '', stReason = '', stErr = '', stEl
  async function setStatus() {
    if (!stReason.trim()) { stErr = 'กรุณาระบุเหตุผล'; stEl?.focus(); return }
    busy = true; stErr = ''
    const r = await api.supplierStatus(d.id, d.version, stTo, stReason)
    busy = false
    if (!r.ok) { stErr = r.body.error || 'ไม่สำเร็จ'; return }
    const to = stTo
    setDetail(r.body.supplier); msg = `เปลี่ยนสถานะเป็น ${STATUS[to]} แล้ว`; load()
  }

  // กรอบ "ประเมินรอบนี้"
  $: poorEval = d?.evaluations?.find((v) => v.can?.car)
  $: next = !d ? null
    : d.status === 'blocked' ? { tone: 'mut', text: `ระงับการซื้อ${d.statusReason ? ': ' + d.statusReason : ''}`, btn: d.can?.evaluate && 'ประเมินใหม่ (หลังผู้ขายแก้ไขแล้ว)', sec: true }
    : d.neverEvaluated ? { tone: d.can?.evaluate ? 'act' : 'wait', text: `ผู้ขายใหม่ ยังไม่เคยประเมิน — ประเมินครั้งแรกเพื่ออนุมัติ${d.nextEval ? ' (กำหนด ' + d.nextEval + ')' : ''}`, btn: d.can?.evaluate && 'เริ่มประเมิน' }
    : d.evalOverdue ? { tone: d.can?.evaluate ? 'act' : 'wait', text: `เลยกำหนดประเมิน ${-d.daysLeft} วัน (กำหนด ${d.nextEval})`, btn: d.can?.evaluate && 'เริ่มประเมิน' }
    : d.dueState === 'soon' ? { tone: d.can?.evaluate ? 'act' : 'wait', text: `ถึงรอบประเมิน ${d.nextEval} (${dueText(d)})`, btn: d.can?.evaluate && 'เริ่มประเมิน' }
    : { tone: 'ok', text: `ผลล่าสุด เกรด ${d.lastGrade} (${d.lastScore}%) · ประเมินครั้งถัดไป ${d.nextEval || '—'}${d.nextEval ? ' (' + dueText(d) + ')' : ''}`, btn: d.can?.evaluate && 'ประเมินก่อนรอบ', sec: true }

  function onKey(x) { if (x.key === 'Escape' && (d || creating)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ผู้ขายและการประเมิน</h1>
      <p class="pg-sub pg-flow">ขึ้นทะเบียน → ประเมินตามรอบ (ให้คะแนน 4 หัวข้อ → เกรด A–D) → อนุมัติ / มีเงื่อนไข / ระงับ</p>
    </div>
    {#if writer}<div class="pg-act"><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> ขึ้นทะเบียนผู้ขาย</button></div>{/if}
  </div>

  <div class="kcards">
    <button class="kcard" class:on={tab === 'approved'} on:click={() => pickTab('approved')}><span class="kc-ic"><Icon name="badge-check" size={19} /></span><b>{k.approved}</b><span>อนุมัติ</span></button>
    <button class="kcard {k.conditional ? 'k-amber' : ''}" class:on={tab === 'conditional'} on:click={() => pickTab('conditional')}><span class="kc-ic"><Icon name="alert-triangle" size={19} /></span><b>{k.conditional}</b><span>มีเงื่อนไข</span></button>
    <button class="kcard {k.overdue ? 'k-red' : k.due ? 'k-amber' : ''}" class:on={tab === 'due'} on:click={() => pickTab('due')}><span class="kc-ic"><Icon name="clock" size={19} /></span><b>{k.due}</b><span>ถึงรอบประเมิน{k.overdue ? ` · เลย ${k.overdue}` : ''}</span></button>
    <button class="kcard" class:on={tab === 'blocked'} on:click={() => pickTab('blocked')}><span class="kc-ic"><Icon name="shield-alert" size={19} /></span><b>{k.blocked}</b><span>ระงับการซื้อ</span></button>
  </div>

  <div class="split sup-split {d || creating ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [t, label]}
          <button role="tab" aria-selected={tab === t} class:on={tab === t} on:click={() => pickTab(t)}>{label} <span class="lt-n">{counts[t]}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัส ชื่อ สินค้า ผู้ติดต่อ" aria-label="ค้นหาผู้ขาย" /></label>
        <select class="lsel" bind:value={cat} aria-label="ประเภท">
          <option value="">ทุกประเภท</option>
          {#each Object.entries(CATEGORY) as [c, l]}<option value={c}>{l}</option>{/each}
        </select>
        <select class="lsel" bind:value={only} aria-label="เฉพาะ">
          <option value="">ทุกผู้ขาย</option>
          {#each Object.entries(ONLY) as [o, l]}<option value={o}>{l}{o === 'poor' && k.poor ? ` (${k.poor})` : ''}</option>{/each}
        </select>
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="truck" size={38} stroke={1.5} />
          <p>{!list.length ? 'ยังไม่มีทะเบียนผู้ขาย — เริ่มจากผู้ขายวัตถุดิบ/ชิ้นส่วน และผู้รับจ้างช่วงที่มีผลต่อคุณภาพสินค้า' : needle || cat || only ? 'ไม่พบผู้ขายที่ตรงกับคำค้น/ตัวกรอง' : tab === 'due' ? 'ไม่มีผู้ขายที่ถึงรอบประเมิน' : 'ไม่มีผู้ขายในแท็บนี้'}</p></div>
      {:else}
        <table class="dtable">
          <thead><tr><th>รหัส</th><th>ผู้ขาย</th><th class="c-cat">ประเภท</th><th>ผลล่าสุด</th><th class="c-due">ประเมินครั้งถัดไป</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as p (p.id)}
              <tr class:sel={d?.id === p.id} tabindex="0" on:click={() => openDetail(p)} on:keydown={(x) => x.key === 'Enter' && openDetail(p)}>
                <td class="c-ref"><span class="ref">{p.code}</span></td>
                <td class="c-title"><span class="t">{p.name}</span><span class="s">{p.products || '—'}</span></td>
                <td class="c-cat">{CATEGORY[p.category] || '—'}</td>
                <td class="c-score">
                  {#if p.lastGrade}<span class="gp g-{p.lastGrade}">{p.lastGrade}</span> <span class="sc">{p.lastScore}%</span>{:else}<span class="mutx">ยังไม่ประเมิน</span>{/if}
                  {#if p.poorNoCar}<span class="nocar">ยังไม่มี CAR</span>{/if}
                </td>
                <td class="c-due">{#if p.status === 'blocked' || !p.nextEval}<span class="mutx">—</span>{:else}<span class="due-pill {p.evalOverdue ? 'd-overdue' : p.dueState === 'soon' ? 'd-soon' : ''}" title={p.nextEval}>{p.nextEval} · {dueText(p)}</span>{/if}</td>
                <td class="c-st"><span class="stp {ST_CLS[p.status]}" title={p.statusReason}>{STATUS[p.status]}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    {#if creating}
      <aside class="dpanel" aria-label="ขึ้นทะเบียนผู้ขาย">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>ขึ้นทะเบียนผู้ขาย</h2><p>รหัส SUP ออกให้อัตโนมัติ · ผู้ขายใหม่เริ่มที่ "มีเงื่อนไข" จนกว่าจะประเมินครั้งแรก</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <label class="fld"><span class="fl">ชื่อผู้ขาย / บริษัท <em>*</em></span><input bind:this={nameEl} bind:value={f.name} on:input={() => (nameErr = '')} aria-invalid={!!nameErr} placeholder="เช่น บจก. ลวดไทย" />{#if nameErr}<span class="ferr">{nameErr}</span>{/if}</label>
          <label class="fld"><span class="fl">สินค้า / บริการที่ซื้อ <em>*</em></span><input bind:this={prodEl} bind:value={f.products} on:input={() => (prodErr = '')} aria-invalid={!!prodErr} placeholder="เช่น ลวดเหล็กชุบสังกะสี, เสารั้ว, บริการขนส่ง" />{#if prodErr}<span class="ferr">{prodErr}</span>{/if}</label>
          <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบประเมิน <em>*</em></span>
            <input bind:this={ownerEl} bind:value={pq} on:input={findPeople} aria-invalid={!!ownerErr} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน (มักเป็นฝ่ายจัดซื้อ)" />
            {#if f.ownerCode}<span class="fh">เลือก: {f.ownerName} ({f.ownerCode})</span>{/if}
            {#if ownerErr}<span class="ferr">{ownerErr}</span>{/if}
            {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(f, p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
          </div>
          <label class="fld"><span class="fl">ประเภท</span><select bind:value={f.category}>{#each Object.entries(CATEGORY) as [c, l]}<option value={c}>{l}</option>{/each}</select></label>
          <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (ผู้ติดต่อ รหัสบัญชี รอบประเมิน สถานะเริ่มต้น)'}</button>
          {#if more}
            <div class="fgrid">
              <label class="fld"><span class="fl">รหัสในระบบบัญชี</span><input bind:value={f.vendorCode} /></label>
              <label class="fld"><span class="fl">รอบประเมิน (เดือน)</span><input type="number" min="1" max="36" bind:value={f.evalMonths} /></label>
              <label class="fld"><span class="fl">ผู้ติดต่อ</span><input bind:value={f.contact} /></label>
              <label class="fld"><span class="fl">โทรศัพท์</span><input bind:value={f.phone} /></label>
            </div>
            <label class="fld"><span class="fl">อีเมล</span><input type="email" bind:value={f.email} /></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">สถานะเริ่มต้น</span>
                {#if approver}<select bind:value={f.status}>{#each Object.entries(STATUS) as [s, l]}<option value={s}>{l}{s === 'conditional' ? ' (ผู้ขายใหม่)' : s === 'approved' ? ' (ผู้ขายเดิมที่อนุมัติแล้ว)' : ''}</option>{/each}</select>
                {:else}<input value="มีเงื่อนไข (จนกว่าจะประเมิน)" disabled />{/if}
              </label>
              {#if f.status !== 'blocked'}<label class="fld"><span class="fl">กำหนดประเมิน</span><input type="date" min={today()} bind:value={f.nextEval} /><span class="fh">ว่าง = {f.status === 'approved' ? `อีก ${f.evalMonths} เดือน` : 'ภายใน 30 วัน'}</span></label>{/if}
            </div>
            {#if f.status !== 'conditional'}
              <label class="fld"><span class="fl">เหตุผล / หลักฐานการ{STATUS[f.status]} <em>*</em></span><input bind:this={reasonEl} bind:value={f.reason} on:input={() => (reasonErr = '')} aria-invalid={!!reasonErr} placeholder="เช่น อยู่ในรายชื่อผู้ขายที่อนุมัติ (FM-PU-xxx) ก่อนใช้ระบบ" />{#if reasonErr}<span class="ferr">{reasonErr}</span>{/if}</label>
            {/if}
          {/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={saving} on:click={submitCreate}>{saving ? 'กำลังบันทึก…' : 'ขึ้นทะเบียน'}</button>
        </footer>
      </aside>
    {:else if d && e}
      <aside class="dpanel" aria-label="ผู้ขาย {d.code}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{d.code} <span class="stp {ST_CLS[d.status]}">{STATUS[d.status]}</span>{#if d.lastGrade}<span class="gp g-{d.lastGrade}">เกรด {d.lastGrade}</span>{/if}</div>
            <h2>{d.name}</h2>
            <p>{CATEGORY[d.category]} · ผู้ประเมิน {d.ownerName || '—'}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          {#if msg}<div class="save-ok">{msg}</div>{/if}

          <div class="nextbox t-{ev ? 'act' : next.tone}">
            <div class="nb-l">ประเมินรอบนี้</div>
            <div class="nb-t">{next.text}</div>
            {#if d.gaps?.length}<div class="nb-warn">ข้อมูลยังไม่ครบ: {d.gaps.join(', ')}</div>{/if}
            {#if poorEval}
              <div class="nb-warn">ผลประเมิน {poorEval.refNo} ต่ำ (เกรด {poorEval.grade}) ยังไม่เปิด CAR
                {#if carAsk === poorEval.id}
                  <div class="car-ask">เปิด CAR แหล่งที่มา "ผู้ขาย" ให้ {d.ownerName || 'ผู้รับผิดชอบประเมิน'} เป็นผู้รับผิดชอบใบ?
                    <span><button class="btn-pri" disabled={busy} on:click={() => raiseCar(poorEval)}>ยืนยันเปิด CAR</button> <button class="btn-sec" on:click={() => (carAsk = null)}>ยกเลิก</button></span></div>
                {:else}<button class="btn-sec danger mt-2" on:click={() => (carAsk = poorEval.id)}><Icon name="flag" size={15} /> เปิด CAR</button>{/if}
              </div>
            {/if}
            {#if ev}
              <SuppliersEval {d} {STATUS} override={!!d.can?.override} on:saved={onEvalSaved} on:cancel={() => (ev = false)} />
            {:else if next.btn}
              <button class={next.sec ? 'btn-sec' : 'btn-pri'} on:click={() => (ev = true)}><Icon name="list-checks" size={15} /> {next.btn}</button>
            {:else if !d.can?.evaluate && d.status !== 'blocked'}
              <div class="fh">ประเมินได้เฉพาะ {d.ownerName || 'ผู้รับผิดชอบประเมิน'} หรือผู้อนุมัติขึ้นไป</div>
            {/if}
          </div>

          <details class="dsec" open>
            <summary>ผลการประเมิน <span class="gap-n g-plain">{d.evaluations.length}</span></summary>
            {#if d.evaluations.length}
              <ul class="evl">
                {#each d.evaluations as v (v.id)}
                  <li>
                    <div class="ev-top"><span class="gp g-{v.grade}">{v.grade}</span><b>{v.score}%</b><span class="ev-p">{v.period}</span><span class="ev-ref">{v.refNo}</span></div>
                    <div class="ev-sub">{v.evalDate} · {v.evaluatorName}</div>
                    <div class="ev-crit">{#each CRIT as [c, l]}<span class="cdot c-{v[c]}">{l} <b>{v[c]}</b></span>{/each}</div>
                    <div class="ev-sub">สถานะ {#if v.statusBefore !== v.statusAfter}{STATUS[v.statusBefore]} → {/if}<span class="stp {ST_CLS[v.statusAfter]}">{STATUS[v.statusAfter]}</span>{#if v.nextEval} · ถัดไป {v.nextEval}{/if}</div>
                    {#if v.note}<p class="ev-note">{v.note}</p>{/if}
                    {#if v.carRef}<button class="lnk" on:click={() => gotoCar(v.carRef)}>{v.carRef} →</button>
                    {:else if v.poor && !v.can?.car}<span class="nocar">ผลต่ำ</span>{/if}
                  </li>
                {/each}
              </ul>
            {:else}<p class="dtext mutx">ยังไม่มีผลประเมิน{d.status === 'conditional' ? ' — ผู้ขายใหม่ต้องประเมินก่อนอนุมัติ' : ''}</p>{/if}
          </details>

          <details class="dsec" open={!d.evaluations.length || !!d.gaps?.length}>
            <summary>ข้อมูลผู้ขาย</summary>
            <label class="fld"><span class="fl">ชื่อผู้ขาย / บริษัท</span><input bind:value={e.name} disabled={!editable} /></label>
            <label class="fld"><span class="fl">สินค้า / บริการที่ซื้อ</span><input bind:value={e.products} disabled={!editable} /></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">ประเภท</span><select bind:value={e.category} disabled={!editable}>{#each Object.entries(CATEGORY) as [c, l]}<option value={c}>{l}</option>{/each}</select></label>
              <label class="fld"><span class="fl">รหัสในระบบบัญชี</span><input bind:value={e.vendorCode} disabled={!editable} /></label>
              <label class="fld"><span class="fl">ผู้ติดต่อ</span><input bind:value={e.contact} disabled={!editable} /></label>
              <label class="fld"><span class="fl">โทรศัพท์</span><input bind:value={e.phone} disabled={!editable} /></label>
            </div>
            <label class="fld"><span class="fl">อีเมล</span><input type="email" bind:value={e.email} disabled={!editable} /></label>
            <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบประเมิน</span>
              <input bind:value={pq} on:input={findPeople} disabled={!editable} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
              {#if e.ownerCode}<span class="fh">{e.ownerName} ({e.ownerCode})</span>{/if}
              {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(e, p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
            </div>
            <div class="fgrid">
              <label class="fld"><span class="fl">รอบประเมิน (เดือน)</span><input type="number" min="1" max="36" bind:value={e.evalMonths} disabled={!editable} /><span class="fh">มีเงื่อนไข = ทุก 3 เดือน</span></label>
              {#if d.status !== 'blocked'}<label class="fld"><span class="fl">ประเมินครั้งถัดไป</span><input type="date" bind:value={e.nextEval} disabled={!editable} /></label>{/if}
            </div>
            <p class="fh mt-2">ขึ้นทะเบียนโดย {d.createdName} · {fmtWhen(d.createdAt)}</p>
          </details>

          {#if d.can?.setStatus}
            <details class="dsec" open={!!stTo}>
              <summary>เปลี่ยนสถานะ</summary>
              <p class="dtext">ตอนนี้ <span class="stp {ST_CLS[d.status]}">{STATUS[d.status]}</span>{#if d.statusReason} · {d.statusReason}{/if}</p>
              <div class="st-btns">
                {#each Object.keys(STATUS).filter((s) => s !== d.status) as s}
                  <button class="btn-sec {s === 'blocked' ? 'danger' : ''}" class:on={stTo === s} on:click={() => { stTo = s; stErr = ''; setTimeout(() => stEl?.focus(), 0) }}>{s === 'blocked' ? 'ระงับการซื้อ' : 'เปลี่ยนเป็น' + STATUS[s]}</button>
                {/each}
              </div>
              {#if stTo}
                <label class="fld mt-2"><span class="fl">เหตุผลการเปลี่ยนเป็น "{STATUS[stTo]}" <em>*</em></span><input bind:this={stEl} bind:value={stReason} on:input={() => (stErr = '')} aria-invalid={!!stErr} placeholder="เช่น ผลตรวจสถานที่ ปัญหาคุณภาพร้ายแรง" />{#if stErr}<span class="ferr">{stErr}</span>{/if}</label>
                <div class="st-btns mt-2"><button class="btn-pri" disabled={busy} on:click={setStatus}>ยืนยัน</button><button class="btn-sec" on:click={() => { stTo = ''; stReason = '' }}>ยกเลิก</button></div>
              {/if}
            </details>
          {/if}

          {#if d.history?.length}
            <details class="dsec">
              <summary>ประวัติ ({d.history.length})</summary>
              <ul class="hist">
                {#each [...d.history].reverse() as h}<li><span class="h-when">{fmtWhen(h.at)}</span><span><b>{h.actorName}</b> {EVENT[h.event] || h.event}{#if h.note} · {h.note}{/if}</span></li>{/each}
              </ul>
            </details>
          {/if}
          {#if dErr}<div class="merr">{dErr}</div>{/if}
        </div>

        {#if editable && dirty}
          <footer class="dp-f">
            <span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>
            <button class="btn-sec" disabled={saving} on:click={() => setDetail(d)}>ยกเลิกการแก้ไข</button>
            <button class="btn-pri" disabled={saving} on:click={saveDetail}>{saving ? 'กำลังบันทึก…' : 'บันทึก'}</button>
          </footer>
        {/if}
      </aside>
    {/if}
  </div>
</div>
{#if d || creating}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  @media (min-width: 1200px) { .split.sup-split.has-panel { grid-template-columns: minmax(0, 1fr) 500px; } }
  @media (max-width: 1199px) { .sup-split .dpanel { width: min(560px, 100%); } }
  .gp { display: inline-flex; align-items: center; justify-content: center; min-width: 24px; height: 22px; padding: 0 7px; border-radius: 999px; font-size: 12.5px; font-weight: 600; color: #fff; vertical-align: middle; white-space: nowrap; }
  .gp.g-A { background: var(--ok); }
  .gp.g-B { background: #4f9d69; }
  .gp.g-C { background: var(--warn); }
  .gp.g-D { background: var(--danger); }
  .g-plain { background: var(--canvas); color: var(--mut); }
  .mutx { font-size: 12.5px; color: var(--faint); white-space: nowrap; }
  .dtable .c-score { white-space: nowrap; }
  .dtable .sc { font-weight: 600; font-size: 13.5px; }
  .nocar { display: block; font-size: 12px; font-weight: 600; color: var(--danger); margin-top: 3px; }
  .dtable .c-st { white-space: nowrap; }
  .split.has-panel .dtable .c-cat { display: none; }
  @media (max-width: 1199px) { .split.has-panel .dtable .c-cat { display: table-cell; } }
  @media (max-width: 1000px) { .dtable .c-cat, .split.has-panel .dtable .c-cat { display: none; } }
  @media (max-width: 760px) {
    .dtable .c-score { grid-column: 1; }
    .dtable .c-due { grid-column: 2; text-align: right; }
    .nocar { display: inline; margin-left: 6px; }
  }
  .car-ask { display: flex; flex-direction: column; gap: 8px; margin-top: 8px; color: var(--ink); }
  .car-ask span { display: flex; gap: 8px; flex-wrap: wrap; }
  .evl { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px; }
  .evl li { display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; align-items: flex-start; }
  .ev-top { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 14px; color: var(--ink); width: 100%; }
  .ev-p { font-weight: 500; }
  .ev-ref { margin-left: auto; font-size: 12.5px; color: var(--mut); }
  .ev-sub { font-size: 12.5px; color: var(--mut); display: flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .ev-crit { display: flex; gap: 6px; flex-wrap: wrap; }
  .cdot { font-size: 12px; padding: 1px 8px; border-radius: 999px; background: var(--canvas); color: var(--mut); }
  .cdot b { color: var(--ink); }
  .cdot.c-1 { background: #FDECEA; } .cdot.c-1 b { color: var(--danger); }
  .cdot.c-2 { background: #fbe9d7; } .cdot.c-2 b { color: #b25f14; }
  .cdot.c-4, .cdot.c-5 { background: #E5F5EC; } .cdot.c-4 b, .cdot.c-5 b { color: var(--ok); }
  .ev-note { margin: 2px 0 0; font-size: 13px; color: var(--ink); white-space: pre-wrap; }
  .lnk { color: var(--brand); text-decoration: underline; background: none; border: 0; padding: 0; font: inherit; font-size: 13px; cursor: pointer; }
  .st-btns { display: flex; gap: 8px; flex-wrap: wrap; }
  .st-btns .btn-sec.on { border-color: var(--brand); box-shadow: 0 0 0 2px var(--brand-light); }
  @media (max-width: 760px) { .kc-ic { display: none; } }
</style>
