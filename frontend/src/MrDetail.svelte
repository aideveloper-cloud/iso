<script>
  // แผงขวาของการประชุมทบทวนฝ่ายบริหาร — ขั้นตอน · ขั้นถัดไปเพียงอย่างเดียว · งานติดตาม · ข้อมูลนำเข้า 13 หัวข้อ (เช็กลิสต์พับไว้)
  //   ลงนามด้วย PIN: ส่งอนุมัติ (ผู้จัดทำ) → อนุมัติ/ตีกลับ (ผู้อนุมัติคนละคน) → ปิดการประชุม · ฉบับแก้ไขหลังอนุมัติ
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { MR_STATUS, SIG_STAGE, SIG_ACTION, HEALTH } from './lib/mreview.js'
  import { fmtDate, fmtWhen } from './lib/changeNote.js'
  import MrInputs from './MrInputs.svelte'
  import MrActions from './MrActions.svelte'
  import DecisionDialog from './DecisionDialog.svelte'
  import Icon from './Icon.svelte'

  export let id
  export let me = null
  export let focusAid = null // งานที่ต้องกางไว้ (จากแท็บงานติดตาม/กระดิ่ง)
  export let modal = false // มีกล่องลงนามเปิดอยู่ (ไม่ให้ Esc ปิดแผง)
  const dispatch = createEventDispatcher()

  let m = null, err = '', msg = ''
  let deciding = null // submit | approve | return | close | revise
  let topic = null, inputsOpen = false, inputsEl, actionsEl, actionsComp
  let e = null // ฟอร์มรายละเอียดการประชุม (แก้ได้เฉพาะร่าง)

  async function load() {
    err = ''
    try { const r = await api.mrGet(id); if (r.error) throw new Error(r.error); setM(r) } catch (x) { err = 'โหลดไม่สำเร็จ: ' + x.message }
  }
  onMount(load)
  const FIELDS = ['period', 'meetDate', 'meetTime', 'location', 'chair', 'secretary', 'attendees', 'nextDue']
  function setM(x) { m = x; e = Object.fromEntries(FIELDS.map((k) => [k, x[k] ?? ''])) }
  /** ผลจาก API ที่บันทึกสำเร็จ → ใช้แทนข้อมูลเดิม; error → แสดง */
  function apply(r, okMsg = '') {
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; if (r.status === 409) load(); return false }
    const keep = dirty ? { ...e } : null
    setM(r.body)
    if (keep) e = keep
    err = ''
    msg = okMsg
    if (okMsg) setTimeout(() => { if (msg === okMsg) msg = '' }, 5000)
    dispatch('changed')
    return true
  }

  $: modal = !!deciding
  $: can = m?.can || {}
  $: comp = m?.completeness
  $: missing = (comp?.checks || []).filter((c) => c.required && !c.pass)
  $: live = (m?.actions || []).filter((a) => a.status !== 'cancelled')
  $: writer = me && me.role !== 'viewer'
  $: dirty = !!(m && e && can.edit && FIELDS.some((k) => String(e[k] ?? '') !== String(m[k] ?? '')))
  $: approver = ['approver', 'admin'].includes(me?.role)

  // ขั้นตอน: เตรียมวาระ → ประชุม·มอบหมายงาน → ลงนามอนุมัติ → ติดตามงาน → ปิด
  const STEPS = ['เตรียมวาระ', 'ประชุม · มอบงาน', 'ลงนามอนุมัติ', 'ติดตามงาน', 'ปิด']
  $: stepIdx = !m ? -1 : m.status === 'draft' ? (live.length ? 1 : 0) : m.status === 'approve' ? 2 : m.status === 'monitoring' ? 3 : m.status === 'closed' ? 5 : -1

  $: myTodo = m?.status === 'monitoring' ? m.actions.filter((a) => a.ownerCode === me?.empCode && ['not_started', 'in_progress'].includes(a.status)) : []
  $: toVerify = m?.status === 'monitoring' && can.verify ? m.actions.filter((a) => a.status === 'completed' && a.effectiveness !== 'effective' && (a.ownerCode !== me?.empCode || me?.role === 'admin')) : []
  $: lastSig = m?.signatures?.length ? m.signatures[m.signatures.length - 1] : null
  $: newer = m?.status === 'superseded' ? (m.revisions || []).filter((r) => r.revision > m.revision).pop() : null

  // ขั้นถัดไป: ข้อความเดียว + ปุ่มที่ต้องกด
  $: next = !m ? null
    : m.status === 'closed' ? { tone: 'ok', text: `ปิดการประชุมแล้ว${lastSig?.stage === 'closed' ? ` · ${lastSig.name} · ${fmtWhen(lastSig.at)}` : ''}` }
    : m.status === 'superseded' ? { tone: 'mut', text: `ฉบับนี้ถูกแทนที่ด้วยฉบับแก้ไข${newer ? ' ' + newer.revision : ''} แล้ว`, go: newer }
    : m.status === 'draft' && !can.edit ? { tone: 'wait', text: 'เลขานุการกำลังเตรียมวาระและบันทึกมติการประชุม' }
    : m.status === 'draft' && !live.length ? { tone: 'act', text: 'หลังประชุม บันทึกมติเป็นงานติดตามอย่างน้อย 1 งาน พร้อมผู้รับผิดชอบและกำหนดเสร็จ', add: true }
    : m.status === 'draft' && missing.length ? { tone: 'act', text: `ก่อนส่งอนุมัติ: ${missing.map((c) => c.reason).join(' · ')}`, fix: true }
    : m.status === 'draft' ? { tone: 'act', text: 'มติและงานติดตามครบแล้ว ลงนามด้วย PIN เพื่อส่งให้ฝ่ายบริหารอนุมัติ (ระบบบันทึกว่าพิจารณาข้อมูลนำเข้าครบ 13 หัวข้อให้อัตโนมัติ)', submit: true }
    : m.status === 'approve' && can.approve ? { tone: 'act', text: 'ตรวจมติและงานติดตาม แล้วลงนามอนุมัติ หรือตีกลับให้แก้', approve: true }
    : m.status === 'approve' ? { tone: 'wait', text: `รอผู้อนุมัติลงนาม${can.preparer === me?.empCode ? ' — คุณเป็นผู้จัดทำ ผู้อนุมัติต้องเป็นคนอื่น' : ''}` }
    : can.close ? { tone: 'act', text: 'ทุกงานเสร็จและทวนสอบแล้ว ปิดการประชุมได้', close: true }
    : toVerify.length ? { tone: 'act', text: `มีงานรอคุณทวนสอบประสิทธิผล ${toVerify.length} งาน`, verify: toVerify[0] }
    : myTodo.length ? { tone: 'act', text: `คุณมีงานต้องทำ ${myTodo.length} งาน — อัปเดตความคืบหน้าและแนบหลักฐานเมื่อเสร็จ`, todo: myTodo[0] }
    : { tone: 'wait', text: `ติดตามงาน: ค้าง ${can.openActions || 0} งาน · รอทวนสอบ ${can.unverified || 0} งาน${approver ? ' — ปิดได้เมื่อทุกงานเสร็จและทวนสอบแล้ว' : ''}` }

  const DECIDE = {
    submit: { title: 'ลงนามผู้จัดทำ — ส่งอนุมัติ', label: 'ส่งอนุมัติ', comment: 'หมายเหตุ' },
    return: { title: 'ตีกลับเป็นร่าง', label: 'ตีกลับ', comment: 'เหตุผลที่ตีกลับ', required: true, danger: true },
    approve: { title: 'ลงนามผู้อนุมัติ — อนุมัติมติและงานติดตาม', label: 'อนุมัติ', comment: 'ความเห็นฝ่ายบริหาร' },
    close: { title: 'ปิดการประชุมทบทวน', label: 'ปิดการประชุม', comment: 'สรุปผลการติดตาม' },
    revise: { title: 'สร้างฉบับแก้ไข (revision)', label: 'สร้างฉบับแก้ไข', comment: 'เหตุผลการแก้ไข', required: true, noPin: true },
  }
  $: dd = deciding ? DECIDE[deciding] : null
  async function onDecide(ev) {
    const { comment, pin, fail } = ev.detail
    if (dirty && !(await saveFields())) { fail(err || 'บันทึกรายละเอียดการประชุมก่อนไม่สำเร็จ'); return }
    const r = deciding === 'revise' ? await api.mrRevise(m.id, m.version, comment) : await api.mrAct(m.id, m.version, deciding, comment, pin)
    if (!r.ok) { fail(r.body.error || 'บันทึกไม่สำเร็จ'); return }
    const was = deciding
    deciding = null
    if (was === 'revise') { dispatch('changed'); dispatch('open', r.body.id); return }
    apply(r, { submit: 'ลงนามส่งอนุมัติแล้ว', return: 'ตีกลับเป็นร่างแล้ว', approve: 'อนุมัติแล้ว — เริ่มติดตามงาน', close: 'ปิดการประชุมแล้ว' }[was])
  }

  async function saveFields() {
    const fields = Object.fromEntries(FIELDS.filter((k) => String(e[k] ?? '') !== String(m[k] ?? '')).map((k) => [k, e[k]]))
    const r = await api.mrUpdate(m.id, m.version, fields)
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; if (r.status === 409) load(); return false }
    setM(r.body)
    msg = 'บันทึกรายละเอียดการประชุมแล้ว'
    dispatch('changed')
    return true
  }
  async function sync() { apply(await api.mrSync(m.id, m.version), 'ดึงข้อมูลจากระบบล่าสุดแล้ว') }

  function goActions(a = null) {
    actionsEl.open = true
    setTimeout(() => { if (a) actionsComp?.openAct(a.id); else actionsComp?.openNew(); actionsEl?.scrollIntoView({ behavior: 'smooth', block: 'start' }) }, 30)
  }
  function goInsight(x) {
    if (x.topic === 'actions') { actionsEl.open = true; actionsEl.scrollIntoView({ behavior: 'smooth' }); return }
    topic = x.topic; inputsOpen = true
    setTimeout(() => inputsEl?.scrollIntoView({ behavior: 'smooth', block: 'start' }), 50)
  }
  const topicTitle = (k) => m?.topics.find((t) => t.key === k)?.title || k
  const MST = { draft: 'draft', approve: 'verify', monitoring: 'in_progress', closed: 'closed', superseded: 'super' }
  let showAllInsights = false
</script>

<header class="dp-h">
  <div class="min-w-0 flex-1">
    {#if m}
      <div class="dp-ref">{m.refNo}{#if m.revision} · ฉบับแก้ไข {m.revision}{/if} <span class="stp s-{MST[m.status]}">{MR_STATUS[m.status]}</span></div>
      <h2>ทบทวนฝ่ายบริหาร {m.period}</h2>
      <p>ประชุม {fmtDate(m.meetDate)} {m.meetTime}{#if m.chair} · ประธาน {m.chair}{/if}</p>
      {#if (m.revisions || []).length > 1}
        <div class="revs">{#each m.revisions as r}{#if r.id !== m.id}<button class="rv" on:click={() => dispatch('open', r.id)}>ฉบับ {r.revision} · {MR_STATUS[r.status]}</button>{/if}{/each}</div>
      {/if}
    {:else}
      <h2>การประชุมทบทวน</h2>
    {/if}
  </div>
  <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('close')}><Icon name="x" size={18} /></button>
</header>

<div class="dp-body">
  {#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={load}>โหลดใหม่</button></div>{/if}
  {#if !m}
    {#if !err}<div class="loadwrap !py-10"><span class="spin"></span></div>{/if}
  {:else}
    {#if stepIdx >= 0}
      <ol class="flow f5">
        {#each STEPS as l, i}
          <li class:done={stepIdx > i} class:cur={stepIdx === i}><span class="fn">{#if stepIdx > i}<Icon name="check" size={13} />{:else}{i + 1}{/if}</span>{l}</li>
        {/each}
      </ol>
    {/if}

    {#if msg}<div class="save-ok">{msg}</div>{/if}

    <div class="nextbox t-{next.tone}">
      <div class="nb-l">{next.tone === 'ok' ? 'เสร็จสิ้น' : next.tone === 'act' ? 'ขั้นถัดไปของคุณ' : 'สถานะ'}</div>
      <div class="nb-t">{next.text}</div>
      {#if m.status === 'draft' && lastSig?.action === 'return'}<div class="nb-warn">ถูกตีกลับโดย {lastSig.name}: {lastSig.comment}</div>{/if}
      {#if next.add}
        <button class="btn-pri" on:click={() => goActions()}><Icon name="plus" size={15} /> เพิ่มงานติดตาม</button>
      {:else if next.fix}
        <button class="btn-pri" on:click={() => goActions(live.find((a) => !a.ownerCode || !a.dueDate) || null)}><Icon name="pen-line" size={15} /> แก้งานที่ยังไม่ครบ</button>
      {:else if next.submit}
        <button class="btn-pri" on:click={() => (deciding = 'submit')}><Icon name="pen-line" size={15} /> ลงนาม · ส่งอนุมัติ</button>
      {:else if next.approve}
        <div class="flex gap-2 flex-wrap">
          <button class="btn-pri" on:click={() => (deciding = 'approve')}><Icon name="check" size={15} /> ลงนามอนุมัติ</button>
          <button class="btn-sec danger" on:click={() => (deciding = 'return')}>ตีกลับให้แก้</button>
        </div>
      {:else if next.close}
        <button class="btn-pri" on:click={() => (deciding = 'close')}><Icon name="circle-check" size={15} /> ปิดการประชุม</button>
      {:else if next.verify}
        <button class="btn-pri" on:click={() => goActions(next.verify)}><Icon name="badge-check" size={15} /> ทวนสอบ {next.verify.refNo}</button>
      {:else if next.todo}
        <button class="btn-pri" on:click={() => goActions(next.todo)}><Icon name="pen-line" size={15} /> อัปเดต {next.todo.refNo}</button>
      {:else if next.go}
        <button class="btn-sec" on:click={() => dispatch('open', next.go.id)}>เปิดฉบับแก้ไข {next.go.revision}</button>
      {/if}
    </div>

    <details class="dsec" open bind:this={actionsEl}>
      <summary>มติและงานติดตาม <span class="cnt">{live.length}</span>{#if m.status === 'draft' && missing.length && can.edit}<span class="gap-n">ยังไม่ครบ</span>{/if}</summary>
      <MrActions bind:this={actionsComp} {m} {me} focusAid={focusAid} on:saved={(ev) => apply(ev.detail, 'บันทึกงานแล้ว')} />
    </details>

    {#if m.insights.length && ['draft', 'approve'].includes(m.status)}
      <details class="dsec">
        <summary>ประเด็นที่ควรหยิบยกในที่ประชุม <span class="cnt">{m.insights.length}</span></summary>
        <p class="fh !mt-0">สรุปจากข้อมูลในระบบ (ดึงล่าสุด {m.syncedAt ? fmtWhen(m.syncedAt) : '—'}) — ใช้ตั้งมติและงานติดตาม</p>
        <ul class="ins">
          {#each m.insights.slice(0, showAllInsights ? 80 : 6) as x}
            <li><button on:click={() => goInsight(x)}>
              <span class="lv lv-{x.level}">{HEALTH[x.level] || x.level}</span>
              <span class="it"><b>{x.topic === 'actions' ? 'งานติดตาม' : topicTitle(x.topic)}</b> {x.text}</span>
            </button></li>
          {/each}
        </ul>
        {#if m.insights.length > 6}<button class="more-tg" on:click={() => (showAllInsights = !showAllInsights)}>{showAllInsights ? 'แสดงน้อยลง' : `ดูทั้งหมด ${m.insights.length} ประเด็น`}</button>{/if}
      </details>
    {/if}

    <details class="dsec" bind:open={inputsOpen} bind:this={inputsEl}>
      <summary>ข้อมูลนำเข้า 13 หัวข้อ (9.3.2) <span class="cnt">มีข้อมูล {comp.reviewed}/13</span></summary>
      <p class="fh !mt-0">ระบบดึงข้อมูลให้แล้ว ใช้ประกอบการประชุม ไม่ต้องกรอก · เมื่อลงนามส่งอนุมัติ ระบบบันทึกว่าที่ประชุมพิจารณาครบทุกหัวข้อให้อัตโนมัติ</p>
      {#if can.edit}<button class="btn-sec sm" on:click={sync}><Icon name="refresh-cw" size={14} /> ดึงข้อมูลจากระบบล่าสุด</button>{/if}
      <MrInputs {m} {me} bind:topic on:saved={(ev) => apply(ev.detail, 'บันทึกหัวข้อแล้ว')} on:doc />
    </details>

    <details class="dsec" open={dirty}>
      <summary>รายละเอียดการประชุม</summary>
      <div class="fgrid">
        <label class="fld"><span class="fl">รอบการทบทวน</span><input bind:value={e.period} disabled={!can.edit} /></label>
        <label class="fld"><span class="fl">วันที่ประชุม</span><input type="date" bind:value={e.meetDate} disabled={!can.edit} /></label>
        <label class="fld"><span class="fl">เวลา</span><input bind:value={e.meetTime} disabled={!can.edit} /></label>
        <label class="fld"><span class="fl">สถานที่</span><input bind:value={e.location} disabled={!can.edit} /></label>
        <label class="fld"><span class="fl">ประธาน</span><input bind:value={e.chair} disabled={!can.edit} /></label>
        <label class="fld"><span class="fl">เลขานุการ</span><input bind:value={e.secretary} disabled={!can.edit} /></label>
      </div>
      <label class="fld"><span class="fl">ผู้เข้าประชุม</span><textarea rows="3" bind:value={e.attendees} disabled={!can.edit} placeholder="หนึ่งคนต่อบรรทัด: ชื่อ – ตำแหน่ง"></textarea></label>
      <label class="fld"><span class="fl">กำหนดทบทวนครั้งถัดไป</span><input type="date" bind:value={e.nextDue} disabled={!can.edit} /></label>
      {#if !can.edit && m.status !== 'draft'}<p class="fh">แก้ไขได้เฉพาะตอนเป็นร่าง{can.revise ? ' — ถ้าต้องแก้หลังอนุมัติ ให้สร้างฉบับแก้ไข' : ''}</p>{/if}
    </details>

    {#if m.signatures.length}
      <details class="dsec">
        <summary>การลงนาม <span class="cnt">{m.signatures.length}</span></summary>
        <ul class="hist">
          {#each m.signatures as g}<li><span class="h-when">{fmtWhen(g.at)} · {SIG_STAGE[g.stage] || g.stage}</span><span><b>{g.name}</b>{#if g.position} <span class="fh">({g.position})</span>{/if} {SIG_ACTION[g.action] || g.action}{#if g.comment} · {g.comment}{/if}</span></li>{/each}
        </ul>
      </details>
    {/if}

    {#if can.revise && writer}<button class="link-sec" on:click={() => (deciding = 'revise')}>ต้องแก้หลังอนุมัติ? สร้างฉบับแก้ไข</button>{/if}
  {/if}
</div>

{#if m}
  <footer class="dp-f">
    {#if dirty}<span class="dp-dirty">มีการแก้ไขที่ยังไม่บันทึก</span>{/if}
    <button class="btn-sec mr-print" on:click={() => dispatch('print', m)}><Icon name="printer" size={15} /> รายงานการประชุม</button>
    {#if can.edit}
      <button class="btn-sec" disabled={!dirty} on:click={() => setM(m)}>ยกเลิกการแก้ไข</button>
      <button class="btn-pri" disabled={!dirty} on:click={saveFields}>บันทึก</button>
    {/if}
  </footer>
{/if}

{#if dd}
  <DecisionDialog title={dd.title} message="{m.refNo} · ทบทวนฝ่ายบริหาร {m.period}" {me} commentLabel={dd.comment} commentRequired={!!dd.required}
    withPin={!dd.noPin} confirmLabel={dd.label} danger={!!dd.danger} on:confirm={onDecide} on:cancel={() => (deciding = null)} />
{/if}

<style>
  .flow.f5 { grid-template-columns: repeat(5, 1fr); }
  .stp.s-draft { background: #E8EEF8; color: var(--brand); }
  .stp.s-super { background: var(--canvas); color: var(--faint); }
  .revs { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 6px; }
  .rv { padding: 2px 10px; border-radius: 999px; border: 1px solid var(--line); background: #fff; font: inherit; font-size: 12.5px; color: var(--brand); cursor: pointer; }
  .cnt { font-size: 12px; font-weight: 500; padding: 1px 8px; border-radius: 999px; background: var(--canvas); color: var(--mut); }
  .sm { height: 34px; font-size: 13px; align-self: flex-start; margin-bottom: 10px; }
  .ins { list-style: none; margin: 8px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .ins button { display: flex; gap: 8px; align-items: flex-start; width: 100%; text-align: left; padding: 8px 10px; border: 1px solid var(--line); border-radius: 10px; background: #fff; font: inherit; font-size: 13px; color: var(--ink); cursor: pointer; line-height: 1.45; }
  .ins button:hover { background: #F8FAFC; }
  .ins .it { min-width: 0; overflow-wrap: anywhere; }
  .ins .it b { font-weight: 600; }
  .lv { flex: none; font-size: 11.5px; font-weight: 600; padding: 1px 8px; border-radius: 999px; background: #FDF3E1; color: var(--warn); white-space: nowrap; }
  .lv.lv-critical { background: #FDECEA; color: var(--danger); }
  .lv.lv-good { background: #E5F5EC; color: var(--ok); }
  .link-sec { align-self: flex-start; border: 0; background: none; padding: 0; font: inherit; font-size: 13.5px; color: var(--brand); cursor: pointer; text-decoration: underline; }
  .mr-print { margin-right: auto; }
  @media (max-width: 520px) {
    .flow.f5 li { font-size: 11px; }
  }
</style>
