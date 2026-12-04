<script>
  // มติและงานติดตาม (9.3.3) ในแผงขวา — รายการงานแบบย่อ คลิกเพื่อกาง/แก้ในที่เดียว (ไม่มีหน้าต่างซ้อน)
  //   ร่าง: แก้ทุกช่อง · ติดตามงาน: เจ้าของงานอัปเดตความคืบหน้า/หลักฐาน, ผู้อนุมัติ (ไม่ใช่เจ้าของงาน) ทวนสอบประสิทธิผล/ยกเลิก
  import { onMount, tick, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { ACT_STATUS, EFFECT, APPROVAL, PRIORITY, isLate } from './lib/mreview.js'
  import { fmtDate, fmtWhen } from './lib/changeNote.js'
  import MrActStatus from './MrActStatus.svelte'
  import Icon from './Icon.svelte'

  export let m
  export let me = null
  export let focusAid = null
  const dispatch = createEventDispatcher()

  let openAid = null // งานที่กางดูอยู่
  let edit = null, err = '', busy = false, people = [], q = '', more = false, fErr = {}, titleEl, ownerEl, dueEl
  $: draftMode = m.status === 'draft' && me?.role !== 'viewer'
  $: monitoring = m.status === 'monitoring'
  const canUpdate = (a) => monitoring && (a.ownerCode === me?.empCode || ['approver', 'admin'].includes(me?.role))
  const canVerify = (a) => monitoring && m.can.verify && a.status === 'completed' && (a.ownerCode !== me?.empCode || me?.role === 'admin')
  const editable = (a) => draftMode || canUpdate(a) || canVerify(a)
  const topicTitle = (k) => m.topics.find((t) => t.key === k)?.title || ''

  onMount(() => { if (focusAid) openAct(focusAid) })

  function startEdit(a) {
    edit = a
      ? JSON.parse(JSON.stringify(a))
      : { id: null, title: '', topic: '', ownerCode: '', ownerName: '', dueDate: '', priority: 'medium', reason: '', expected: '', budget: 0, resources: '', approval: 'not_required', evidence: [], comment: '', status: 'not_started', effectiveness: 'pending' }
    if (!edit.evidence.length) edit.evidence = [{ code: '', title: '', url: '' }]
    err = ''; fErr = {}; more = false
    q = edit.ownerName || ''
    people = []
  }
  export async function openNew() {
    if (!draftMode) return
    openAid = 'new'
    startEdit(null)
    await tick()
    titleEl?.focus()
  }
  export async function openAct(aid) {
    const a = m.actions.find((x) => x.id === aid)
    if (!a) return
    openAid = a.id
    if (editable(a)) startEdit(a); else edit = null
    await tick()
    document.getElementById('mra-' + a.id)?.scrollIntoView({ behavior: 'smooth', block: 'nearest' })
  }
  function toggle(a) {
    if (openAid === a.id) { openAid = null; edit = null; return }
    openAct(a.id)
  }
  function cancel() { openAid = null; edit = null }

  async function findPeople() {
    if (!q.trim()) { people = []; return }
    try { people = (await api.employees(q.trim())).slice(0, 8) } catch (x) { people = [] }
  }
  function pick(p) { edit.ownerCode = p.empCode; edit.ownerName = p.nameTh; q = p.nameTh; people = []; fErr = {} }

  async function save() {
    fErr = {}
    if (draftMode) {
      if (!edit.title.trim()) { fErr = { title: 'กรุณาระบุงานที่ต้องทำ' }; titleEl?.focus(); return }
      if (!edit.ownerCode) { fErr = { owner: 'เลือกผู้รับผิดชอบจากรายชื่อพนักงาน' }; ownerEl?.focus(); return }
      if (!edit.dueDate) { fErr = { due: 'กรุณาระบุกำหนดเสร็จ' }; dueEl?.focus(); return }
    }
    busy = true; err = ''
    const ev = edit.evidence.filter((x) => x.code || x.title || x.url)
    let fields
    if (draftMode) {
      fields = { title: edit.title, topic: edit.topic, ownerCode: edit.ownerCode, dueDate: edit.dueDate, priority: edit.priority, reason: edit.reason, expected: edit.expected,
        budget: +edit.budget || 0, resources: edit.resources, comment: edit.comment, evidence: ev }
      if (m.can.approveBudget && edit.approval === 'approved') fields.approval = 'approved'
    } else {
      fields = { status: edit.status, comment: edit.comment, evidence: ev }
      if (canVerify(edit) || (m.can.verify && edit.status === 'completed')) fields.effectiveness = edit.effectiveness
    }
    const r = edit.id ? await api.mrActionUpdate(edit.id, edit.version, fields) : await api.mrActionCreate(m.id, m.version, fields)
    busy = false
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    edit = null; openAid = null
    dispatch('saved', r)
  }
  $: items = openAid === 'new' ? [...m.actions, { id: 'new' }] : m.actions
  const evLabel = (x) => x.code || x.title || x.url
</script>

{#if monitoring}<p class="fh !mt-0">รายละเอียดงานล็อกตามที่อนุมัติ — เจ้าของงานอัปเดตความคืบหน้าและหลักฐาน · ผู้อนุมัติ (ที่ไม่ใช่เจ้าของงาน) ทวนสอบประสิทธิผล</p>{/if}

{#if !m.actions.length && openAid !== 'new'}
  <p class="fh">ยังไม่มีงานติดตาม{draftMode ? ' — กด “เพิ่มงานติดตาม” เพื่อบันทึกมติ' : ''}</p>
{/if}

<ul class="acts">
  {#each items as a (a.id)}
    <li id="mra-{a.id}" class:on={openAid === a.id} class:isnew={a.id === 'new'}>
      {#if a.id !== 'new'}
        <button class="ar" on:click={() => toggle(a)} aria-expanded={openAid === a.id}>
          <span class="ar-main">
            <span class="ar-t">{a.title}{#if a.priority === 'high'} <span class="hi">สำคัญสูง</span>{/if}</span>
            <span class="ar-s">{a.refNo} · {a.ownerName || 'ยังไม่ระบุผู้รับผิดชอบ'} · <span class:late={isLate(a)}>{a.dueDate ? 'กำหนด ' + fmtDate(a.dueDate) : 'ยังไม่ระบุกำหนด'}</span></span>
          </span>
          <MrActStatus {a} />
        </button>
      {/if}
      {#if openAid === a.id && !(edit && (edit.id || 'new') === a.id)}
        <div class="ad">
          <dl class="kv">
            {#if a.topic}<dt>จากหัวข้อ</dt><dd>{topicTitle(a.topic)}</dd>{/if}
            {#if a.dept}<dt>แผนก</dt><dd>{a.dept}</dd>{/if}
            {#if a.reason}<dt>เหตุผล</dt><dd>{a.reason}</dd>{/if}
            {#if a.expected}<dt>ผลที่คาดหวัง</dt><dd>{a.expected}</dd>{/if}
            {#if a.budget || a.resources}<dt>งบ/ทรัพยากร</dt><dd>{a.budget ? a.budget.toLocaleString('th-TH') + ' บาท ' : ''}{a.resources}{#if a.approval !== 'not_required'} · {APPROVAL[a.approval]}{a.approvedBy ? ' (' + a.approvedBy + ')' : ''}{/if}</dd>{/if}
            {#if a.status === 'completed'}<dt>ประสิทธิผล</dt><dd>{EFFECT[a.effectiveness]}{#if a.verifiedBy} · {a.verifiedBy} {fmtWhen(a.verifiedAt)}{/if}</dd>{/if}
            {#if a.evidence?.length}<dt>หลักฐาน</dt><dd>{#each a.evidence as x}{#if x.url}<a href={x.url} target="_blank" rel="noopener" class="evl">{evLabel(x)}</a>{:else}<span class="evl">{evLabel(x)}</span>{/if}{/each}</dd>{/if}
            {#if a.comment}<dt>ความเห็น</dt><dd>{a.comment}</dd>{/if}
            {#if a.updatedAt}<dt>อัปเดต</dt><dd>{fmtWhen(a.updatedAt)}</dd>{/if}
          </dl>
          {#if m.status === 'approve'}<p class="fh">ระหว่างรออนุมัติแก้งานไม่ได้ — ตีกลับเป็นร่างก่อน</p>{/if}
        </div>
      {/if}
      {#if edit && (edit.id || 'new') === a.id}
        <div class="ed">
          <div class="ed-h">{edit.id ? (draftMode ? 'แก้ไขงาน ' : canVerify(edit) ? 'ทวนสอบงาน ' : 'อัปเดตงาน ') + edit.refNo : 'เพิ่มงานติดตาม'}</div>
          {#if draftMode}
            <label class="fld"><span class="fl">งานที่ต้องทำ (มติที่ประชุม) <em>*</em></span><input bind:this={titleEl} bind:value={edit.title} on:input={() => (fErr = {})} aria-invalid={!!fErr.title} placeholder="เช่น ลดของเสียสายแผงรั้วให้ต่ำกว่า 2%" />{#if fErr.title}<span class="ferr">{fErr.title}</span>{/if}</label>
            <div class="fgrid">
              <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบ <em>*</em></span>
                <input bind:this={ownerEl} bind:value={q} on:input={findPeople} aria-invalid={!!fErr.owner} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
                {#if edit.ownerCode}<span class="fh">เลือก: {edit.ownerName} ({edit.ownerCode})</span>{/if}
                {#if fErr.owner}<span class="ferr">{fErr.owner}</span>{/if}
                {#if people.length}<div class="mr-people">{#each people as p}<button on:click={() => pick(p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position} {p.dept || ''}</span></button>{/each}</div>{/if}
              </div>
              <label class="fld"><span class="fl">กำหนดเสร็จ <em>*</em></span><input bind:this={dueEl} type="date" bind:value={edit.dueDate} on:input={() => (fErr = {})} aria-invalid={!!fErr.due} />{#if fErr.due}<span class="ferr">{fErr.due}</span>{/if}</label>
            </div>
            <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (หัวข้อ ความสำคัญ เหตุผล งบประมาณ หลักฐาน)'}</button>
            {#if more}
              <div class="fgrid">
                <label class="fld"><span class="fl">จากหัวข้อ</span><select bind:value={edit.topic}><option value="">— ไม่ระบุ —</option>{#each m.topics as t}<option value={t.key}>{t.title}</option>{/each}</select></label>
                <label class="fld"><span class="fl">ความสำคัญ</span><select bind:value={edit.priority}>{#each Object.entries(PRIORITY) as [k, l]}<option value={k}>{l}</option>{/each}</select></label>
              </div>
              <label class="fld"><span class="fl">เหตุผล</span><textarea rows="2" bind:value={edit.reason}></textarea></label>
              <label class="fld"><span class="fl">ผลที่คาดหวัง</span><textarea rows="2" bind:value={edit.expected}></textarea></label>
              <div class="fgrid">
                <label class="fld"><span class="fl">งบประมาณ (บาท)</span><input type="number" min="0" bind:value={edit.budget} /></label>
                <label class="fld"><span class="fl">ทรัพยากรที่ต้องการ</span><input bind:value={edit.resources} /></label>
              </div>
              {#if (+edit.budget > 0 || edit.resources.trim()) && m.can.approveBudget}
                <label class="chk"><input type="checkbox" checked={edit.approval === 'approved'} on:change={(x) => (edit.approval = x.target.checked ? 'approved' : 'pending')} /><span>อนุมัติงบ/ทรัพยากรนี้ (ผู้อนุมัติ)</span></label>
              {:else if +edit.budget > 0 || edit.resources.trim()}
                <p class="fh">งบ/ทรัพยากรต้องให้ผู้อนุมัติอนุมัติ — แก้งบหลังอนุมัติจะกลับเป็น “รออนุมัติ”</p>
              {/if}
            {/if}
          {:else}
            <p class="fh !mt-0">{edit.title} · {edit.ownerName} · กำหนด {fmtDate(edit.dueDate)}</p>
            <label class="fld"><span class="fl">สถานะงาน</span>
              <select bind:value={edit.status}>
                <option value="not_started">ยังไม่เริ่ม</option><option value="in_progress">กำลังดำเนินการ</option><option value="completed">เสร็จแล้ว (ต้องมีหลักฐาน)</option>
                {#if m.can.verify}<option value="cancelled">ยกเลิก (ต้องระบุเหตุผลในความเห็น)</option>{/if}
              </select>
            </label>
            {#if edit.status === 'completed' && m.can.verify && (edit.ownerCode !== me?.empCode || me?.role === 'admin')}
              <label class="fld"><span class="fl">ทวนสอบประสิทธิผล</span>
                <select bind:value={edit.effectiveness}><option value="pending">รอทวนสอบ</option><option value="effective">มีประสิทธิผล</option><option value="not_effective">ไม่มีประสิทธิผล (กลับไปดำเนินการต่อ)</option></select>
              </label>
            {:else if edit.status === 'completed'}
              <p class="fh">ประสิทธิผล: {EFFECT[edit.effectiveness]} — ผู้อนุมัติที่ไม่ใช่เจ้าของงานเป็นผู้ทวนสอบ</p>
            {/if}
          {/if}
          {#if !draftMode || more}
            <div class="fld"><span class="fl">หลักฐาน (รหัสเอกสาร/เลขที่ ชื่อ หรือ ลิงก์)</span>
              {#each edit.evidence as x, j}
                <div class="evrow">
                  <input bind:value={x.code} placeholder="รหัส/เลขที่" aria-label="รหัสหลักฐาน" /><input bind:value={x.title} placeholder="ชื่อหลักฐาน" aria-label="ชื่อหลักฐาน" /><input bind:value={x.url} placeholder="https://…" aria-label="ลิงก์หลักฐาน" />
                  <button class="ibtn" aria-label="ลบหลักฐาน" on:click={() => (edit.evidence = edit.evidence.filter((_, k) => k !== j))}><Icon name="x" size={14} /></button>
                </div>
              {/each}
              <button class="more-tg" on:click={() => (edit.evidence = [...edit.evidence, { code: '', title: '', url: '' }])}><Icon name="plus" size={14} /> เพิ่มหลักฐาน</button>
            </div>
            <label class="fld"><span class="fl">ความเห็น / ความคืบหน้า</span><textarea rows="2" bind:value={edit.comment}></textarea></label>
          {/if}
          {#if err}<div class="merr">{err}</div>{/if}
          <div class="ed-f">
            <button class="btn-sec" on:click={cancel}>ยกเลิก</button>
            <button class="btn-pri" disabled={busy} on:click={save}>{busy ? 'กำลังบันทึก…' : edit.id ? 'บันทึกงาน' : 'เพิ่มงาน'}</button>
          </div>
        </div>
      {/if}
    </li>
  {/each}
</ul>

{#if draftMode && !edit}
  <button class="btn-sec add" on:click={openNew}><Icon name="plus" size={15} /> เพิ่มงานติดตาม</button>
{/if}

<style>
  .acts { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .acts li { border: 1px solid var(--line); border-radius: 10px; background: #fff; scroll-margin-top: 12px; }
  .acts li.on { border-color: #C9DAF4; box-shadow: 0 0 0 2px var(--brand-light); }
  .ar { display: flex; gap: 10px; align-items: flex-start; width: 100%; padding: 10px 12px; border: 0; background: none; font: inherit; text-align: left; cursor: pointer; }
  .ar-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .ar-t { font-size: 14px; font-weight: 500; color: var(--ink); overflow-wrap: anywhere; }
  .ar-s { font-size: 12.5px; color: var(--mut); }
  .ar-s .late { color: var(--danger); font-weight: 600; }
  .hi { display: inline-block; font-size: 11.5px; font-weight: 600; padding: 0 7px; border-radius: 999px; background: #FDECEA; color: var(--danger); }
  .ad { padding: 0 12px 12px; }
  .ad:empty { display: none; }
  .kv { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 5px 12px; margin: 0; font-size: 13.5px; }
  .kv dt { color: var(--mut); }
  .kv dd { margin: 0; color: var(--ink); min-width: 0; overflow-wrap: anywhere; white-space: pre-line; }
  .evl { display: inline-block; margin: 0 6px 4px 0; padding: 1px 8px; border-radius: 999px; background: var(--canvas); font-size: 12.5px; color: var(--brand); text-decoration: none; }
  .ed { margin: 0 10px 10px; border: 1px solid #C9DAF4; background: #F7FAFE; border-radius: 12px; padding: 12px; display: flex; flex-direction: column; gap: 10px; scroll-margin-top: 12px; }
  .ed-h { font-size: 14.5px; font-weight: 600; color: var(--brand); }
  .ed-f { display: flex; justify-content: flex-end; gap: 8px; flex-wrap: wrap; }
  .evrow { display: grid; grid-template-columns: 1fr 1.3fr 1.3fr auto; gap: 6px; align-items: center; }
  .evrow input { min-width: 0; height: 36px !important; }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 13.5px; color: var(--ink); }
  .acts li.isnew { border: 0; box-shadow: none; }
  .acts li.isnew .ed { margin: 4px 0 0; }
  .add { margin-top: 10px; }
  @media (max-width: 560px) { .evrow { grid-template-columns: 1fr auto; } .evrow input:nth-child(2), .evrow input:nth-child(3) { grid-column: 1; } }
</style>
