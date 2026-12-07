<script>
  // CAR / DAR / PAR (ISO 9001:2015 ข้อ 10.2): รายการแบบตาราง + แท็บสถานะ + แผงรายละเอียดด้านขวา
  //   ขั้นตอน: แจ้ง → แก้ไข → ทวนสอบ → ปิด · แผงขวาบอก "ขั้นถัดไป" เพียงอย่างเดียวพร้อมปุ่มที่ต้องกด
  import { onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import { fmtWhen } from './lib/changeNote.js'
  import DecisionDialog from './DecisionDialog.svelte'
  import Icon from './Icon.svelte'
  export let docs = []
  export let me = null
  export let focus = '' // เลขที่ใบที่ต้องเปิดทันที (จากงานของฉัน/กระดิ่ง)
  export let newAct = 0 // มาจากปุ่ม "สร้างใหม่" → เปิดฟอร์มแจ้งปัญหาทันที

  const KINDS = ['CAR', 'PAR', 'DAR']
  const KIND_LABEL = { CAR: 'แก้ไขปัญหาที่เกิดขึ้นแล้ว', PAR: 'ป้องกันปัญหาที่อาจเกิด', DAR: 'แก้ไขเอกสาร' }
  const STATUS_LABEL = { open: 'แจ้งแล้ว', in_progress: 'กำลังแก้ไข', verify: 'รอทวนสอบ', closed: 'ปิดแล้ว', cancelled: 'ยกเลิก', overdue: 'เลยกำหนด' }
  const PRIO_LABEL = { high: 'สูง', medium: 'ปานกลาง', low: 'ต่ำ' }
  const SOURCE_LABEL = { internal_audit: 'ตรวจติดตามภายใน', external_audit: 'ตรวจประเมินภายนอก', customer: 'ข้อร้องเรียนลูกค้า', process: 'กระบวนการ/การผลิต', product: 'ผลิตภัณฑ์ไม่เป็นไปตามข้อกำหนด', supplier: 'ผู้ให้บริการภายนอก', mr: 'ทบทวนฝ่ายบริหาร', other: 'อื่น ๆ' }
  const RCA = { '5why': '5 Why', fishbone: 'ผังก้างปลา (4M/6M)', pareto: 'Pareto', other: 'อื่น ๆ' }
  const EVENT = { open: 'เปิดใบ', edit: 'แก้ไข', start: 'เริ่มดำเนินการ', submit: 'ส่งทวนสอบ (ลงนาม)', verify_effective: 'ทวนสอบ: มีประสิทธิผล → ปิด', verify_not_effective: 'ทวนสอบ: ไม่มีประสิทธิผล → กลับไปแก้ไข', cancel: 'ยกเลิก' }
  const STEPS = [['open', 'แจ้ง'], ['in_progress', 'แก้ไข'], ['verify', 'ทวนสอบ'], ['closed', 'ปิด']]

  let list = [], loading = true, err = ''
  let kind = '', tabF = 'active', q = ''
  let saving = false, formErr = '', msg = ''
  let d = null // ใบที่เปิดดู
  let creating = false
  let deciding = null // submit | verify_ok | verify_ng | cancel

  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  const isOverdue = (a) => ['open', 'in_progress'].includes(a.status) && a.dueDate && a.dueDate < today()
  $: writer = me && me.role !== 'viewer'

  async function load() {
    loading = true; err = ''
    try { list = await api.actions() } catch (x) { err = 'โหลดรายการไม่สำเร็จ: ' + x.message }
    loading = false
    if (focus) { const a = list.find((x) => x.refNo === focus); focus = ''; if (a) openDetail(a) }
  }
  onMount(() => { load(); if (newAct && writer) openCreate() })

  const TABS = [
    ['active', 'ยังไม่ปิด', (a) => ['open', 'in_progress', 'verify'].includes(a.status)],
    ['mine', 'ของฉัน', (a) => a.can?.start || a.can?.submit || a.can?.verify || (a.assigneeCode === me?.empCode && ['open', 'in_progress'].includes(a.status))],
    ['overdue', 'เลยกำหนด', isOverdue],
    ['verify', 'รอทวนสอบ', (a) => a.status === 'verify'],
    ['closed', 'ปิดแล้ว', (a) => a.status === 'closed'],
    ['all', 'ทั้งหมด', () => true],
  ]
  $: needle = q.trim().toLowerCase()
  $: base = list.filter((a) => (!kind || a.kind === kind) && (!needle || [a.refNo, a.title, a.assignee, a.docCode].some((s) => (s || '').toLowerCase().includes(needle))))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: rows = base.filter(TABS.find(([k]) => k === tabF)[2])
    .slice().sort((a, b) => Number(isOverdue(b)) - Number(isOverdue(a)) || (a.dueDate || '9').localeCompare(b.dueDate || '9') || (b.refNo || '').localeCompare(a.refNo || ''))
  const stOf = (a) => (isOverdue(a) ? 'overdue' : a.status)

  // ---- เลือกพนักงาน ----
  let people = [], pq = ''
  async function findPeople() {
    if (!pq.trim()) { people = []; return }
    try { people = (await api.employees(pq.trim())).slice(0, 8) } catch (x) { people = [] }
  }
  function pickPerson(target, p) { target.assigneeCode = p.empCode; target.assignee = p.nameTh; pq = p.nameTh; people = []; if (target === f) f = f; else e = e }

  // ---- แจ้งปัญหาใหม่ ----
  const blankForm = () => ({ kind: 'CAR', title: '', detail: '', source: '', dept: me?.dept || '', docCode: '', assigneeCode: '', assignee: '', priority: 'medium', dueDate: '' })
  let f = blankForm(), more = false, titleEl, titleErr = ''
  function openCreate() { d = null; f = blankForm(); formErr = ''; titleErr = ''; pq = ''; people = []; more = false; creating = true }
  async function submitForm() {
    if (!f.title.trim()) { titleErr = 'กรุณาระบุว่าเกิดปัญหาอะไร'; titleEl?.focus(); return }
    titleErr = ''
    saving = true; formErr = ''
    const { assignee, ...payload } = f
    const { ok, body } = await api.actionCreate(payload)
    saving = false
    if (!ok) { formErr = body.error || 'เปิดใบไม่สำเร็จ'; return }
    creating = false
    await load()
    await openDetail(body.action)
    msg = `เปิดใบ ${body.action.refNo} แล้ว`
  }

  // ---- รายละเอียด ----
  let e = null
  async function openDetail(a) {
    formErr = ''; msg = ''; creating = false
    try {
      const r = await api.action(a.id)
      if (r.error) throw new Error(r.error)
      setDetail(r.action)
    } catch (x) { err = 'เปิดใบไม่สำเร็จ: ' + x.message }
  }
  function setDetail(a) { d = a; e = JSON.parse(JSON.stringify(a)); pq = a.assignee || ''; people = [] }
  function closePanel() { d = null; creating = false }
  const EDIT_KEYS = ['title', 'detail', 'source', 'dept', 'docCode', 'assigneeCode', 'priority', 'dueDate', 'containment', 'rcaMethod', 'rootCause', 'actionTaken', 'progress', 'verifyDue', 'riskReview', 'linkedRef']
  $: dirty = d && e && EDIT_KEYS.some((k) => String(e[k] ?? '') !== String(d[k] ?? ''))
  async function saveDetail() {
    saving = true; formErr = ''
    const fields = Object.fromEntries(EDIT_KEYS.filter((k) => String(e[k] ?? '') !== String(d[k] ?? '')).map((k) => [k, k === 'progress' ? Number(e[k]) : e[k]]))
    const { ok, body } = await api.actionUpdate(d.id, d.version, fields)
    saving = false
    if (!ok) { formErr = body.error || 'บันทึกไม่สำเร็จ'; return false }
    setDetail(body.action)
    msg = 'บันทึกแล้ว'
    load()
    return true
  }
  const DECIDE = {
    submit: { title: 'ส่งทวนสอบ (ลงนามผู้รับผิดชอบ)', label: 'ส่งทวนสอบ', comment: 'สรุปผลการแก้ไข' },
    verify_ok: { title: 'ทวนสอบ: แก้ได้ผล → ปิดใบ', label: 'ยืนยัน แก้ได้ผล', comment: 'หลักฐาน/ผลการทวนสอบ (เช่น ติดตาม 3 เดือนไม่เกิดซ้ำ)', required: true },
    verify_ng: { title: 'ทวนสอบ: ยังไม่ได้ผล → ส่งกลับไปแก้', label: 'ส่งกลับไปแก้', comment: 'ผลการทวนสอบและสิ่งที่ต้องแก้เพิ่ม', required: true, danger: true },
    cancel: { title: 'ยกเลิกใบ', label: 'ยกเลิกใบ', comment: 'เหตุผลการยกเลิก', required: true, danger: true, noPin: true },
  }
  $: dd = deciding ? DECIDE[deciding] : null
  async function onDecide(ev) {
    const { comment, pin, fail } = ev.detail
    if (dirty && !(await saveDetail())) { fail(formErr || 'บันทึกการแก้ไขก่อนไม่สำเร็จ'); return }
    const action = deciding.startsWith('verify') ? 'verify' : deciding
    const r = await api.actionAct(d.id, d.version, action, comment, pin, deciding === 'verify_ok' ? true : deciding === 'verify_ng' ? false : undefined)
    if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); return }
    const was = deciding
    deciding = null
    setDetail(r.body.action)
    msg = { submit: 'ส่งทวนสอบแล้ว', verify_ok: 'ทวนสอบแล้ว ปิดใบเรียบร้อย', verify_ng: 'ส่งกลับไปแก้แล้ว', cancel: 'ยกเลิกใบแล้ว' }[was] || 'บันทึกแล้ว'
    load()
  }
  $: stepIdx = d ? (d.status === 'closed' ? 4 : STEPS.findIndex(([k]) => k === d.status)) : -1
  $: editable = !!d?.can?.edit
  // ขั้นถัดไป: ข้อความเดียว + ปุ่มที่ต้องกด
  $: next = !d ? null
    : d.status === 'closed' ? { tone: 'ok', text: `ปิดแล้ว · ทวนสอบโดย ${d.verifiedBy || '—'}${d.verifiedAt ? ' เมื่อ ' + fmtWhen(d.verifiedAt) : ''}` }
    : d.status === 'cancelled' ? { tone: 'mut', text: `ยกเลิกแล้ว: ${d.cancelReason || ''}` }
    : d.can?.verify ? { tone: 'act', text: 'ผู้รับผิดชอบแก้ไขเสร็จแล้ว ตรวจว่าได้ผลจริงหรือไม่', verify: true }
    : d.status === 'verify' ? { tone: 'wait', text: 'รอผู้อนุมัติ (ที่ไม่ใช่ผู้รับผิดชอบ) ทวนสอบ' }
    : d.can?.submit && d.gaps?.length ? { tone: 'act', text: `กรอกให้ครบ: ${d.gaps.join(', ')} แล้วกด “ส่งทวนสอบ”`, submit: true }
    : d.can?.submit ? { tone: 'act', text: 'ข้อมูลครบแล้ว ส่งให้ผู้อนุมัติทวนสอบได้เลย', submit: true }
    : { tone: 'wait', text: `รอ ${d.assignee || 'ผู้รับผิดชอบ'} แก้ไขปัญหา` }

  function onKey(k) { if (k.key === 'Escape' && !dd && (d || creating)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">CAR / PAR</h1>
      <p class="pg-sub pg-flow">แจ้ง → แก้ไขและหาสาเหตุ → ทวนสอบ → ปิด</p>
    </div>
    {#if writer}<div class="pg-act"><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> แจ้งปัญหา</button></div>{/if}
  </div>

  <div class="split {d || creating ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tabF === k} class:on={tabF === k} on:click={() => (tabF = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาเลขที่ เรื่อง ผู้รับผิดชอบ" aria-label="ค้นหา CAR/PAR" /></label>
        <select class="lsel" bind:value={kind} aria-label="ประเภท">
          <option value="">ทุกประเภท</option>
          {#each KINDS as k}<option value={k}>{k} · {KIND_LABEL[k]}</option>{/each}
        </select>
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="flag" size={38} stroke={1.5} /><p>{needle ? 'ไม่พบใบที่ตรงกับคำค้น' : 'ไม่มีใบในแท็บนี้'}</p></div>
      {:else}
        <table class="dtable">
          <thead><tr><th>เลขที่</th><th>เรื่อง</th><th class="c-who">ผู้รับผิดชอบ</th><th class="c-due">กำหนด</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as a (a.id)}
              {@const st = stOf(a)}
              <tr class:sel={d?.id === a.id} tabindex="0" on:click={() => openDetail(a)} on:keydown={(k) => k.key === 'Enter' && openDetail(a)}>
                <td class="c-ref"><span class="ref">{a.refNo}</span></td>
                <td class="c-title"><span class="t">{a.title}</span>{#if a.source}<span class="s">{SOURCE_LABEL[a.source] || ''}</span>{/if}</td>
                <td class="c-who">{a.assignee || '—'}</td>
                <td class="c-due {st === 'overdue' ? 'late' : ''}">{a.dueDate || '—'}</td>
                <td class="c-st"><span class="stp s-{st}">{STATUS_LABEL[st]}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    {#if creating}
      <aside class="dpanel" aria-label="แจ้งปัญหาใหม่">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>แจ้งปัญหาใหม่</h2><p>ผู้แจ้ง: {me?.name} · เลขที่ใบออกให้อัตโนมัติ</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="fld"><span class="fl">ประเภท</span>
            <div class="seg w-full">
              {#each KINDS as k}<button class:on={f.kind === k} on:click={() => (f.kind = k)}>{k}</button>{/each}
            </div>
            <span class="fh">{KIND_LABEL[f.kind]}</span>
          </div>
          <label class="fld"><span class="fl">เกิดปัญหาอะไร <em>*</em></span><input bind:this={titleEl} bind:value={f.title} on:input={() => (titleErr = '')} aria-invalid={!!titleErr} placeholder="เช่น ลวดหักระหว่างดึง Lot 2569-118" />{#if titleErr}<span class="ferr">{titleErr}</span>{/if}</label>
          <label class="fld"><span class="fl">รายละเอียด</span><textarea rows="3" bind:value={f.detail} placeholder="พบที่ไหน เมื่อไร จำนวนเท่าไร"></textarea></label>
          <div class="fld mr-person"><span class="fl">มอบให้ใครแก้</span>
            <input bind:value={pq} on:input={findPeople} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
            {#if f.assigneeCode}<span class="fh">เลือก: {f.assignee} ({f.assigneeCode})</span>{/if}
            {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(f, p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
          </div>
          <label class="fld"><span class="fl">กำหนดแก้เสร็จ</span><input type="date" bind:value={f.dueDate} /></label>
          <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (แหล่งที่มา แผนก เอกสาร ความสำคัญ)'}</button>
          {#if more}
            <div class="fgrid">
              <label class="fld"><span class="fl">แหล่งที่มา</span><select bind:value={f.source}><option value="">— ไม่ระบุ —</option>{#each Object.entries(SOURCE_LABEL) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
              <label class="fld"><span class="fl">แผนก</span><select bind:value={f.dept}><option value="">— ไม่ระบุ —</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
              <label class="fld"><span class="fl">ความสำคัญ</span><select bind:value={f.priority}><option value="high">สูง</option><option value="medium">ปานกลาง</option><option value="low">ต่ำ</option></select></label>
              <label class="fld"><span class="fl">เอกสารที่เกี่ยวข้อง</span><select bind:value={f.docCode}><option value="">— ไม่ระบุ —</option>{#each docs as doc}<option value={doc.code}>{doc.code} · {doc.name}</option>{/each}</select></label>
            </div>
          {/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={saving} on:click={submitForm}>{saving ? 'กำลังบันทึก…' : 'แจ้งปัญหา'}</button>
        </footer>
      </aside>
    {:else if d && e}
      <aside class="dpanel" aria-label="รายละเอียด {d.refNo}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref"><span class="kind-badge k-{d.kind}">{d.kind}</span> {d.refNo} <span class="stp s-{stOf(d)}">{STATUS_LABEL[stOf(d)]}</span></div>
            <h2>{d.title}</h2>
            <p>แจ้งโดย {d.raisedBy} · {fmtWhen(d.createdAt)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          {#if d.status !== 'cancelled'}
            <ol class="flow">
              {#each STEPS as [k, l], i}
                <li class:done={stepIdx > i} class:cur={stepIdx === i}><span class="fn">{#if stepIdx > i}<Icon name="check" size={13} />{:else}{i + 1}{/if}</span>{l}</li>
              {/each}
            </ol>
          {/if}

          {#if msg}<div class="save-ok">{msg}</div>{/if}

          <div class="nextbox t-{next.tone}">
            <div class="nb-l">{next.tone === 'ok' ? 'เสร็จสิ้น' : next.tone === 'act' ? 'ขั้นถัดไปของคุณ' : 'สถานะ'}</div>
            <div class="nb-t">{next.text}</div>
            {#if d.effectiveness === 'not_effective' && d.status === 'in_progress'}<div class="nb-warn">ทวนสอบครั้งก่อนยังไม่ได้ผล ({d.verifiedBy}): {d.verifyNote}</div>{/if}
            {#if next.submit}
              <button class="btn-pri" disabled={d.gaps.length && !dirty} on:click={() => (deciding = 'submit')}><Icon name="pen-line" size={15} /> ส่งทวนสอบ</button>
            {:else if next.verify}
              <div class="flex gap-2 flex-wrap">
                <button class="btn-pri" on:click={() => (deciding = 'verify_ok')}><Icon name="check" size={15} /> แก้ได้ผล · ปิดใบ</button>
                <button class="btn-sec danger" on:click={() => (deciding = 'verify_ng')}>ยังไม่ได้ผล</button>
              </div>
            {/if}
          </div>

          <details class="dsec" open>
            <summary>ปัญหา</summary>
            <label class="fld"><span class="fl">เรื่อง</span><input bind:value={e.title} disabled={!editable} /></label>
            <label class="fld"><span class="fl">รายละเอียด</span><textarea rows="3" bind:value={e.detail} disabled={!editable}></textarea></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">แหล่งที่มา</span><select bind:value={e.source} disabled={!editable}><option value="">—</option>{#each Object.entries(SOURCE_LABEL) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
              <label class="fld"><span class="fl">แผนก</span><select bind:value={e.dept} disabled={!editable}><option value="">—</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
              <label class="fld"><span class="fl">เอกสารอ้างอิง</span><select bind:value={e.docCode} disabled={!editable}><option value="">—</option>{#each docs as doc}<option value={doc.code}>{doc.code}</option>{/each}</select></label>
              <label class="fld"><span class="fl">อ้างอิงอื่น (DCR/MR)</span><input bind:value={e.linkedRef} disabled={!editable} placeholder="เช่น DCR-2569-0003" /></label>
            </div>
          </details>

          <details class="dsec" open>
            <summary>ผู้รับผิดชอบและกำหนดเวลา</summary>
            <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบ</span>
              <input bind:value={pq} on:input={findPeople} disabled={!editable} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
              {#if e.assigneeCode}<span class="fh">{e.assignee} ({e.assigneeCode})</span>{/if}
              {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pickPerson(e, p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
            </div>
            <div class="fgrid">
              <label class="fld"><span class="fl">กำหนดแก้เสร็จ</span><input type="date" bind:value={e.dueDate} disabled={!editable} /></label>
              <label class="fld"><span class="fl">กำหนดทวนสอบ</span><input type="date" bind:value={e.verifyDue} disabled={!editable} /></label>
              <label class="fld"><span class="fl">ความสำคัญ</span><select bind:value={e.priority} disabled={!editable}><option value="high">สูง</option><option value="medium">ปานกลาง</option><option value="low">ต่ำ</option></select></label>
              <label class="fld"><span class="fl">ความคืบหน้า {d.status === 'closed' ? 100 : e.progress}%</span><input type="range" min="0" max="99" step="5" bind:value={e.progress} disabled={!editable} /></label>
            </div>
          </details>

          <details class="dsec" open={d.status !== 'open' || editable}>
            <summary>การแก้ไข{#if d.gaps?.length && editable}<span class="gap-n">ขาด {d.gaps.length}</span>{/if}</summary>
            <label class="fld"><span class="fl">1. แก้เฉพาะหน้า (หยุดผลกระทบทันที){#if d.kind === 'CAR'} <em>*</em>{/if}</span>
              <textarea rows="2" bind:value={e.containment} disabled={!editable} placeholder="กักกัน/คัดแยกของเสีย แจ้งลูกค้า"></textarea></label>
            <div class="fgrid">
              <label class="fld"><span class="fl">2. วิธีหาสาเหตุ</span><select bind:value={e.rcaMethod} disabled={!editable}><option value="">—</option>{#each Object.entries(RCA) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
            </div>
            <label class="fld"><span class="fl">สาเหตุที่แท้จริง{#if d.kind !== 'DAR'} <em>*</em>{/if}</span>
              <textarea rows="3" bind:value={e.rootCause} disabled={!editable} placeholder={d.kind === 'PAR' ? 'สาเหตุที่อาจทำให้เกิดปัญหา' : 'ถาม “ทำไม” ซ้ำจนถึงต้นเหตุ'}></textarea></label>
            <label class="fld"><span class="fl">3. แก้ไขไม่ให้เกิดซ้ำ <em>*</em></span>
              <textarea rows="3" bind:value={e.actionTaken} disabled={!editable} placeholder="เช่น แก้ WI อบรมพนักงาน เปลี่ยนวิธีตรวจ (ถ้าต้องแก้เอกสาร ให้ส่งคำขอแก้ไขและใส่เลขที่ในช่องอ้างอิง)"></textarea></label>
            <label class="fld"><span class="fl">ทบทวนความเสี่ยง/ระบบ (ถ้ามี)</span><input bind:value={e.riskReview} disabled={!editable} placeholder="ปรับทะเบียนความเสี่ยงหรือระบบที่เกี่ยวข้อง" /></label>
          </details>

          {#if d.verifiedAt}
            <details class="dsec" open>
              <summary>ผลทวนสอบ</summary>
              <p class="dtext"><b>{d.effectiveness === 'effective' ? 'แก้ได้ผล' : 'ยังไม่ได้ผล'}</b> · {d.verifiedBy} · {fmtWhen(d.verifiedAt)}</p>
              <p class="dtext">{d.verifyNote}</p>
            </details>
          {/if}

          {#if d.steps?.length}
            <details class="dsec">
              <summary>ประวัติ ({d.steps.length})</summary>
              <ul class="hist">
                {#each d.steps as s}<li><span class="h-when">{fmtWhen(s.at)}</span><span><b>{s.actorName}</b> {EVENT[s.event] || s.event}{#if s.detail} · {s.detail}{/if}</span></li>{/each}
              </ul>
            </details>
          {/if}

          {#if d.can?.cancel}<button class="link-danger" on:click={() => (deciding = 'cancel')}>ยกเลิกใบนี้</button>{/if}
          {#if formErr}<div class="merr">{formErr}</div>{/if}
        </div>

        {#if editable}
          <footer class="dp-f">
            {#if dirty}<span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>{/if}
            <button class="btn-sec" disabled={!dirty || saving} on:click={() => setDetail(d)}>ยกเลิกการแก้ไข</button>
            <button class="btn-pri" disabled={!dirty || saving} on:click={saveDetail}>{saving ? 'กำลังบันทึก…' : 'บันทึก'}</button>
          </footer>
        {/if}
      </aside>
    {/if}
  </div>
</div>
{#if d || creating}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if dd}
  <DecisionDialog title={dd.title} message="{d.refNo} · {d.title}" {me} commentLabel={dd.comment} commentRequired={!!dd.required}
    withPin={!dd.noPin} confirmLabel={dd.label} danger={!!dd.danger} on:confirm={onDecide} on:cancel={() => (deciding = null)} />
{/if}
