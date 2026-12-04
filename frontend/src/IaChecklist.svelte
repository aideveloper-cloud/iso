<script>
  // Checklist ของการตรวจหนึ่งครั้ง จัดกลุ่มตามข้อกำหนด · กดข้อเพื่อบันทึกผลด้วยปุ่มเลือก (สอดคล้อง / ข้อสังเกต / NC)
  //   บันทึกแล้วเปิดข้อถัดไปที่ยังไม่ตรวจให้ทันที
  import { createEventDispatcher, tick } from 'svelte'
  import { api } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import Icon from './Icon.svelte'

  export let a // การตรวจ (รวม items, can)
  export let docs = []
  export let filter = 'all'
  const dispatch = createEventDispatcher()

  const RESULT = { pending: 'ยังไม่ตรวจ', conform: 'สอดคล้อง', ofi: 'ข้อสังเกต', minor: 'NC เล็กน้อย', major: 'NC สำคัญ', na: 'ไม่เกี่ยวข้อง' }
  const SEG = ['conform', 'ofi', 'minor', 'major', 'na']
  const NEED_EV = ['conform', 'ofi', 'minor', 'major']
  const NEED_FIND = ['ofi', 'minor', 'major']
  const docName = (c) => docs.find((d) => d.code === c)?.name || ''

  $: can = a.can || {}
  $: items = a.items || []
  const isFinding = (i) => NEED_FIND.includes(i.result)
  $: FILTERS = [
    ['all', 'ทั้งหมด', () => true],
    ['pending', 'ยังไม่ตรวจ', (i) => i.result === 'pending'],
    ['finding', 'ข้อพบ', isFinding],
    ['conform', 'สอดคล้อง', (i) => i.result === 'conform'],
  ]
  $: fcount = Object.fromEntries(FILTERS.map(([k, , fn]) => [k, items.filter(fn).length]))
  $: shown = items.filter((FILTERS.find(([k]) => k === filter) || FILTERS[0])[2])
  $: groups = [...new Set(shown.map((i) => (i.clause || '—').split('.')[0]))].map((g) => [g, shown.filter((i) => (i.clause || '—').split('.')[0] === g)])

  // ---- แก้ไขข้อ ----
  let edit = null, errs = {}, saving = false, err = '', more = false, evEl, fdEl, qEl
  async function openItem(it) {
    if (edit && edit.id === it?.id && it) { edit = null; return }
    edit = it ? { ...it } : { id: null, clause: '', question: '', result: 'pending', evidence: '', finding: '', dept: '' }
    errs = {}; err = ''; more = !it
    await tick()
    if (!it) qEl?.focus()
    document.getElementById('ia-it-' + (it ? it.id : 'new'))?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  }
  function pick(k) { edit.result = k; errs = {} ; tick().then(() => (NEED_FIND.includes(k) && !edit.finding ? fdEl : NEED_EV.includes(k) && !edit.evidence ? evEl : null)?.focus()) }
  async function save(remove = false) {
    if (!remove) {
      errs = {}
      if (!edit.question.trim()) { errs.question = 'ระบุสิ่งที่ตรวจ'; more = true; await tick(); qEl?.focus(); return }
      if (NEED_EV.includes(edit.result) && !edit.evidence.trim()) { errs.evidence = 'บันทึกหลักฐานที่สุ่มตรวจ (เอกสาร/บันทึก/ผู้ที่สัมภาษณ์)'; evEl?.focus(); return }
      if (NEED_FIND.includes(edit.result) && !edit.finding.trim()) { errs.finding = 'บรรยายสิ่งที่พบ เทียบกับข้อกำหนด'; fdEl?.focus(); return }
    }
    saving = true; err = ''
    const wasId = edit.id
    const r = await api.iaItem(a.id, remove ? { id: edit.id, remove: true }
      : { id: edit.id || undefined, clause: edit.clause, question: edit.question, result: edit.result, evidence: edit.evidence, finding: edit.finding, dept: edit.dept })
    saving = false
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    dispatch('update', { audit: r.body, msg: remove ? 'ลบข้อแล้ว' : wasId ? 'บันทึกผลแล้ว' : 'เพิ่มข้อแล้ว' })
    edit = null
    // บันทึกผลแล้ว → เปิดข้อถัดไปที่ยังไม่ตรวจ
    if (!remove && wasId) {
      await tick()
      const its = r.body.items || []
      const idx = its.findIndex((i) => i.id === wasId)
      const nxt = [...its.slice(idx + 1), ...its.slice(0, idx)].find((i) => i.result === 'pending')
      if (nxt && shown.some((i) => i.id === nxt.id)) openItem(nxt)
    }
  }
  export function openFirstPending() {
    const it = items.find((i) => i.result === 'pending')
    if (!it) return
    if (!shown.some((i) => i.id === it.id)) filter = 'pending'
    tick().then(() => openItem(it))
  }
</script>

<div class="ck-tools">
  <div class="seg ck-seg" role="tablist" aria-label="กรองข้อ">
    {#each FILTERS as [k, l]}<button role="tab" aria-selected={filter === k} class:on={filter === k} on:click={() => (filter = k)}>{l} <span class="ck-n">{fcount[k]}</span></button>{/each}
  </div>
  {#if can.conduct}<button class="btn-sec ck-add" on:click={() => openItem(null)}><Icon name="plus" size={15} /> เพิ่มข้อ</button>{/if}
</div>

{#if !shown.length}
  <p class="ck-empty">{filter === 'pending' ? 'ตรวจครบทุกข้อแล้ว' : 'ไม่มีข้อในกลุ่มนี้'}</p>
{/if}

{#each groups as [g, its] (g)}
  <div class="ck-g">ข้อ {g}</div>
  <ul class="ck-list">
    {#each its as it (it.id)}
      <li id="ia-it-{it.id}" class="ck-it" class:ed={edit?.id === it.id}>
        <button class="ck-row" aria-expanded={edit?.id === it.id} on:click={() => openItem(it)}>
          <span class="ck-cl">{it.clause || '—'}</span>
          <span class="ck-main">
            <span class="ck-q">{it.question}</span>
            {#if it.finding && isFinding(it)}<span class="ck-f">ข้อพบ: {it.finding}</span>{:else if it.evidence}<span class="ck-e">หลักฐาน: {it.evidence}</span>{/if}
          </span>
          <span class="ck-side">
            <span class="rs r-{it.result}">{RESULT[it.result]}</span>
            {#if it.carRef}<span class="ck-car">{it.carRef}</span>{:else if ['minor', 'major'].includes(it.result)}<span class="ck-car need">ยังไม่เปิด CAR</span>{/if}
          </span>
        </button>

        {#if edit?.id === it.id}
          <div class="ck-ed">
            {#if it.docRefs?.length}<div class="ck-docs"><span class="fh">เอกสารอ้างอิง:</span>{#each it.docRefs as d}<span class="ck-doc" title={docName(d)}>{d}</span>{/each}</div>{/if}
            {#if can.conduct}
              <div class="fld"><span class="fl">ผลการตรวจ</span>
                <div class="seg ck-res">
                  {#each SEG as k}<button class="rb-{k}" class:on={edit.result === k} disabled={!!edit.carRef && !['minor', 'major'].includes(k)} on:click={() => pick(k)}>{RESULT[k]}</button>{/each}
                </div>
                {#if edit.carRef}<span class="fh">เปิด {edit.carRef} แล้ว — เปลี่ยนได้เฉพาะระดับ NC</span>{/if}
              </div>
              <label class="fld"><span class="fl">หลักฐานที่สุ่มตรวจ {#if NEED_EV.includes(edit.result)}<em>*</em>{/if}</span>
                <textarea rows="2" bind:this={evEl} bind:value={edit.evidence} aria-invalid={!!errs.evidence} on:input={() => (errs.evidence = '')} placeholder="เอกสาร/บันทึกที่ดู เลขที่ ผู้ที่สัมภาษณ์"></textarea>
                {#if errs.evidence}<span class="ferr">{errs.evidence}</span>{/if}</label>
              {#if NEED_FIND.includes(edit.result)}
                <label class="fld"><span class="fl">ข้อพบ <em>*</em></span>
                  <textarea rows="3" bind:this={fdEl} bind:value={edit.finding} aria-invalid={!!errs.finding} on:input={() => (errs.finding = '')} placeholder="สิ่งที่พบ เทียบกับข้อกำหนดที่ไม่เป็นไปตาม"></textarea>
                  {#if errs.finding}<span class="ferr">{errs.finding}</span>{/if}</label>
              {/if}
              <button type="button" class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> แก้ข้อกำหนด / สิ่งที่ตรวจ</button>
              {#if more}
                <div class="fgrid">
                  <label class="fld"><span class="fl">ข้อกำหนด</span><input bind:value={edit.clause} placeholder="เช่น 8.5" /></label>
                  <label class="fld"><span class="fl">แผนก (ถ้าเฉพาะ)</span><input bind:value={edit.dept} placeholder="เช่น PD" /></label>
                </div>
                <label class="fld"><span class="fl">สิ่งที่ตรวจ <em>*</em></span><textarea rows="2" bind:this={qEl} bind:value={edit.question} aria-invalid={!!errs.question}></textarea>
                  {#if errs.question}<span class="ferr">{errs.question}</span>{/if}</label>
              {/if}
              {#if err}<div class="merr">{err}</div>{/if}
              <div class="ck-act">
                {#if !edit.carRef}<button class="link-danger" disabled={saving} on:click={() => save(true)}>ลบข้อนี้</button>{/if}
                {#if edit.result !== 'pending' && !edit.carRef}<button class="ck-lnk" on:click={() => pick('pending')}>ล้างผล</button>{/if}
                <span class="flex-1"></span>
                <button class="btn-sec" on:click={() => (edit = null)}>ปิด</button>
                <button class="btn-pri" disabled={saving} on:click={() => save(false)}>{saving ? 'กำลังบันทึก…' : 'บันทึกผล'}</button>
              </div>
            {:else}
              {#if it.evidence}<p class="dtext"><b>หลักฐาน:</b> {it.evidence}</p>{/if}
              {#if it.finding}<p class="dtext"><b>ข้อพบ:</b> {it.finding}</p>{/if}
            {/if}
            {#if it.updatedBy}<span class="fh">บันทึกโดย {it.updatedBy} · {fmtWhen(it.updatedAt)}</span>{/if}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{/each}

{#if edit && !edit.id}
  <div class="ck-ed ck-new" id="ia-it-new">
    <b class="ck-nt">เพิ่มข้อที่ตรวจ</b>
    <div class="fgrid">
      <label class="fld"><span class="fl">ข้อกำหนด</span><input bind:value={edit.clause} placeholder="เช่น 8.5" /></label>
      <label class="fld"><span class="fl">แผนก (ถ้าเฉพาะ)</span><input bind:value={edit.dept} placeholder="เช่น PD" /></label>
    </div>
    <label class="fld"><span class="fl">สิ่งที่ตรวจ <em>*</em></span><textarea rows="2" bind:this={qEl} bind:value={edit.question} aria-invalid={!!errs.question} on:input={() => (errs.question = '')}></textarea>
      {#if errs.question}<span class="ferr">{errs.question}</span>{/if}</label>
    {#if err}<div class="merr">{err}</div>{/if}
    <div class="ck-act"><span class="flex-1"></span><button class="btn-sec" on:click={() => (edit = null)}>ยกเลิก</button><button class="btn-pri" disabled={saving} on:click={() => save(false)}>{saving ? 'กำลังบันทึก…' : 'เพิ่มข้อ'}</button></div>
  </div>
{/if}

<style>
  .ck-tools { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .ck-seg { flex: 1 1 auto; min-width: 0; flex-wrap: wrap; }
  .ck-n { font-size: 11.5px; color: var(--faint); margin-left: 2px; }
  .ck-add { margin-left: auto; }
  .ck-empty { margin: 8px 0 0; font-size: 13.5px; color: var(--mut); }
  .ck-g { margin: 12px 0 6px; font-size: 12.5px; font-weight: 600; color: var(--mut); }
  .ck-list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 12px; overflow: hidden; }
  .ck-it + .ck-it { border-top: 1px solid var(--line); }
  .ck-it.ed { background: #F8FAFC; }
  .ck-row { width: 100%; display: grid; grid-template-columns: 44px minmax(0, 1fr) auto; gap: 10px; align-items: start; padding: 10px 12px; border: 0; background: none; font: inherit; text-align: left; cursor: pointer; color: var(--ink); }
  .ck-row:hover { background: #F8FAFC; }
  .ck-cl { font-weight: 600; font-size: 13px; color: var(--brand); padding-top: 1px; }
  .ck-main { min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .ck-q { font-size: 13.5px; line-height: 1.45; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .ck-it.ed .ck-q { -webkit-line-clamp: unset; line-clamp: unset; }
  .ck-e, .ck-f { font-size: 12.5px; color: var(--mut); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ck-f { color: var(--danger); }
  .ck-side { display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .ck-car { font-size: 12px; font-weight: 600; color: var(--mut); white-space: nowrap; }
  .ck-car.need { color: var(--danger); font-weight: 500; }
  .rs { display: inline-block; padding: 1px 9px; border-radius: 999px; font-size: 12px; font-weight: 600; white-space: nowrap; background: var(--canvas); color: var(--mut); }
  .rs.r-conform { background: #E5F5EC; color: var(--ok); }
  .rs.r-ofi { background: #FDF3E1; color: var(--warn); }
  .rs.r-minor { background: #FDECEA; color: var(--danger); }
  .rs.r-major { background: var(--danger); color: #fff; }
  .rs.r-na { background: var(--canvas); color: var(--faint); }
  .ck-ed { padding: 4px 12px 14px 66px; display: flex; flex-direction: column; gap: 10px; }
  .ck-new { margin-top: 10px; padding: 12px; border: 1px dashed var(--brand-600); border-radius: 12px; }
  .ck-nt { font-size: 14px; }
  .ck-docs { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .ck-doc { font-size: 12px; font-weight: 600; padding: 1px 8px; border-radius: 6px; background: #E8EEF8; color: var(--brand); }
  .ck-res { display: flex; }
  .ck-res button { flex: 1 1 auto; }
  .ck-res button:disabled { opacity: .4; cursor: not-allowed; }
  .ck-res button.on.rb-conform { background: var(--ok); color: #fff; }
  .ck-res button.on.rb-ofi { background: var(--warn); color: #fff; }
  .ck-res button.on.rb-minor, .ck-res button.on.rb-major { background: var(--danger); color: #fff; }
  .ck-res button.on.rb-na { background: var(--mut); color: #fff; }
  .ck-act { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .ck-lnk { border: 0; background: none; padding: 0; font: inherit; font-size: 13.5px; color: var(--mut); cursor: pointer; text-decoration: underline; }
  @media (max-width: 760px) {
    .ck-row { grid-template-columns: 36px minmax(0, 1fr); }
    .ck-side { grid-column: 2; flex-direction: row; align-items: center; }
    .ck-ed { padding-left: 12px; }
    .ck-res button { padding: 0 8px; }
    .ck-seg button { padding: 0 8px; }
  }
</style>
