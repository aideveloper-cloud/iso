<script>
  // การอบรมตามข้อกำหนด — ความสามารถของบุคลากร (ISO 9001:2015 ข้อ 7.2)
  //   ผู้อนุมัติขึ้นไป: ตัวเลขสรุป → "ตามพนักงาน" / "ตามหลักสูตร/เอกสาร" / "ตาราง Matrix" · แผงขวาบอกขั้นถัดไป + บันทึกการอบรม
  //   พนักงานทั่วไป (มาจากงาน "อบรมตามข้อกำหนด"): เปิดแผงของตนเองทันที พร้อมสิ่งที่ต้องทำต่อ
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import Icon from './Icon.svelte'
  import TrainingPerson from './TrainingPerson.svelte'
  import TrainingReq from './TrainingReq.svelte'
  import TrainingGrid from './TrainingGrid.svelte'
  import TrainingRecordFields from './TrainingRecordFields.svelte'

  export let me = null
  export let docs = []
  const dispatch = createEventDispatcher()

  const STATUS = { met: 'ผ่าน', expired: 'หมดอายุ', pending: 'รอรับทราบ', outdated: 'ต้องรับทราบฉบับใหม่', missing: 'ยังขาด' }
  const TARGET = { all: 'ทุกคน', dept: 'แผนก', position: 'ตำแหน่ง', emp: 'พนักงาน' }
  let data = null, loading = true, err = '', msg = ''
  let view = 'people', dept = '', stF = '', q = ''
  let panel = null // { kind: 'person', code } | { kind: 'req', id } | { kind: 'newreq' } | { kind: 'record', preset, back }
  let first = true, personEl, recEl, recBusy = false

  async function load() {
    loading = !data; err = ''
    try { const d = await api.trainingMatrix(dept); if (d.error) throw new Error(d.error); data = d } catch (e) { err = 'โหลดไม่สำเร็จ: ' + e.message }
    loading = false
    // รายการที่เปิดอยู่หายไป (เปลี่ยนแผนก/ยกเลิกข้อกำหนด) → ปิดแผง
    if (panel?.kind === 'person' && !data?.employees.some((e) => e.code === panel.code)) panel = null
    if (panel?.kind === 'req' && !data?.requirements.some((r) => r.id === panel.id)) panel = null
    if (first && data) {
      first = false
      // พนักงานทั่วไปเห็นเฉพาะของตนเอง → เปิดแผงของตนเองพร้อมขั้นถัดไปทันที
      if (!data.canManage && data.employees.length) panel = { kind: 'person', code: data.employees[0].code }
    }
  }
  onMount(load)

  $: manage = !!data?.canManage
  $: reqs = data?.requirements || []
  $: emps = data?.employees || []
  $: person = panel?.kind === 'person' ? emps.find((e) => e.code === panel.code) : null
  $: selReq = panel?.kind === 'req' ? reqs.find((r) => r.id === panel.id) : null

  // ---- ตัวเลขสรุป (ตามแผนกที่เลือก) ----
  const gapsOf = (e) => Object.values(e.cells).filter((c) => c.status !== 'met').length
  const expiredOf = (e) => Object.values(e.cells).filter((c) => c.status === 'expired').length
  $: k = emps.reduce((a, e) => ({ cells: a.cells + e.required, met: a.met + e.met, gapPeople: a.gapPeople + (e.met < e.required ? 1 : 0), expired: a.expired + expiredOf(e) }), { cells: 0, met: 0, gapPeople: 0, expired: 0 })
  $: rate = k.cells ? Math.round((k.met / k.cells) * 100) : null

  // ---- ตามพนักงาน ----
  $: needle = q.trim().toLowerCase()
  $: hit = (...xs) => !needle || xs.some((s) => (s || '').toLowerCase().includes(needle))
  const PEOPLE_F = [['', 'ทุกคน'], ['gap', 'ยังขาด'], ['expired', 'มีหมดอายุ'], ['ok', 'ครบแล้ว']]
  $: peopleRows = emps
    .filter((e) => hit(e.name, e.code, e.position, DEPTNAME[e.dept]))
    .filter((e) => stF === 'gap' ? e.met < e.required : stF === 'expired' ? expiredOf(e) > 0 : stF === 'ok' ? e.met >= e.required : true)
    .slice().sort((a, b) => expiredOf(b) - expiredOf(a) || gapsOf(b) - gapsOf(a) || a.name.localeCompare(b.name, 'th'))
  const pillOf = (e) => !e.required ? ['ไม่มีข้อกำหนด', ''] : e.met >= e.required ? ['ครบ', 's-closed'] : expiredOf(e) ? ['หมดอายุ', 's-overdue'] : [`ขาด ${e.required - e.met}`, 's-open']

  // ---- ตามหลักสูตร/เอกสาร ----
  const COURSE_F = [['', 'ทุกข้อกำหนด'], ['gap', 'มีคนยังขาด'], ['ok', 'ครบแล้ว']]
  $: courseStats = reqs.map((r) => {
    const need = emps.filter((e) => e.cells[r.id])
    const miss = need.filter((e) => e.cells[r.id].status !== 'met')
    return { r, need: need.length, miss: miss.length, expired: miss.filter((e) => e.cells[r.id].status === 'expired').length }
  })
  $: courseRows = courseStats
    .filter((x) => hit(x.r.title, x.r.docCode, x.r.keywords))
    .filter((x) => stF === 'gap' ? x.miss > 0 : stF === 'ok' ? x.miss === 0 : true)
    .slice().sort((a, b) => b.miss - a.miss || a.r.title.localeCompare(b.r.title, 'th'))
  const tgt = (r) => (r.targetType === 'all' ? 'ทุกคน' : `${TARGET[r.targetType]} ${r.targetType === 'dept' ? DEPTNAME[r.target] || r.target : r.target}`)

  $: TABS = [['people', 'ตามพนักงาน', k.gapPeople], ['courses', 'ตามหลักสูตร/เอกสาร', courseStats.filter((x) => x.miss).length], ['grid', 'ตาราง Matrix', null]]
  function setView(v) { if (v !== view) { view = v; stF = '' } }
  $: filters = view === 'courses' ? COURSE_F : PEOPLE_F
  $: mine = manage && me?.empCode ? emps.find((e) => e.code === me.empCode) : null

  // ---- แผงขวา ----
  function openPerson(e) { msg = ''; panel = { kind: 'person', code: e.code } }
  function openReq(r) { msg = ''; panel = { kind: 'req', id: r.id } }
  function openRecord(preset = {}, back = null) { msg = ''; panel = { kind: 'record', preset, back, k: Date.now() } }
  function closePanel() { panel = null }
  async function onRecordSaved(ev) {
    msg = `บันทึกการอบรม ${ev.detail.count} คนแล้ว`
    const back = panel?.back
    await load()
    panel = back || null
  }
  async function onPersonSaved(ev) { msg = `บันทึกการอบรมให้ ${person?.name || ev.detail.code} แล้ว`; await load() }
  async function onReqSaved(ev) {
    msg = ev.detail.msg
    await load()
    panel = ev.detail.off ? null : { kind: 'req', id: ev.detail.id }
    if (!ev.detail.off) view = 'courses'
  }
  function openDoc(ev) { dispatch('open', ev.detail) }
  function kcardFilter(v, f) { view = v; stF = f; q = '' }

  function exportCsv() {
    const cell = (v) => { let x = String(v ?? ''); if (/^[\s]*[=+\-@\t\r]/.test(x)) x = "'" + x; return '"' + x.replace(/"/g, '""') + '"' }
    const head = ['รหัส', 'ชื่อ', 'แผนก', 'ตำแหน่ง', 'ผ่าน/ที่ต้องมี', ...reqs.map((r) => r.title)]
    const lines = [head, ...emps.map((e) => [e.code, e.name, e.dept, e.position, `${e.met}/${e.required}`,
      ...reqs.map((r) => { const c = e.cells[r.id]; return c ? `${STATUS[c.status]}${c.date ? ' ' + c.date : ''}${c.expires ? ' (หมดอายุ ' + c.expires + ')' : ''}` : '—' })])]
    const url = URL.createObjectURL(new Blob(['﻿' + lines.map((l) => l.map(cell).join(',')).join('\r\n')], { type: 'text/csv;charset=utf-8' }))
    const a = document.createElement('a'); a.href = url; a.download = 'training-matrix.csv'; a.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }

  function onKey(ev) { if (ev.key === 'Escape' && panel && !document.querySelector('.sgbg, [role=dialog]')) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">{data && !manage ? 'การอบรมของฉัน' : 'การอบรมตามข้อกำหนด'}</h1>
      <p class="pg-sub">{data && !manage ? 'หลักสูตรและเอกสารที่ตำแหน่งของคุณต้องผ่าน (ISO 9001 ข้อ 7.2)' : 'ใครต้องอบรมหรือรับทราบอะไร ใครยังขาด แล้วบันทึกผลการอบรม (ISO 9001 ข้อ 7.2)'}</p>
    </div>
    {#if manage}
      <div class="pg-act">
        <button class="btn-sec" on:click={exportCsv} title="ส่งออก Matrix เป็น CSV"><Icon name="download" size={15} /> CSV</button>
        <button class="btn-pri" on:click={() => openRecord()}><Icon name="plus" size={16} /> บันทึกการอบรม</button>
      </div>
    {/if}
  </div>

  {#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}

  {#if loading}
    <div class="loadwrap !py-10"><span class="spin"></span></div>
  {:else if data}
    {#if manage}
      <div class="kcards">
        <button class="kcard" disabled><span class="kc-ic"><Icon name="circle-check" size={20} /></span><b>{rate ?? '—'}{rate != null ? '%' : ''}</b><span>ผ่านตามข้อกำหนด ({k.met}/{k.cells})</span></button>
        <button class="kcard {k.gapPeople ? 'k-amber' : ''}" class:on={view === 'people' && stF === 'gap'} on:click={() => kcardFilter('people', 'gap')}><span class="kc-ic"><Icon name="user" size={20} /></span><b>{k.gapPeople}</b><span>พนักงานที่ยังขาด (จาก {emps.length})</span></button>
        <button class="kcard {k.expired ? 'k-red' : ''}" class:on={view === 'people' && stF === 'expired'} on:click={() => kcardFilter('people', 'expired')}><span class="kc-ic"><Icon name="alert-triangle" size={20} /></span><b>{k.expired}</b><span>หมดอายุ ต้องอบรมทบทวน</span></button>
        <button class="kcard" class:on={view === 'courses' && !stF} on:click={() => kcardFilter('courses', '')}><span class="kc-ic"><Icon name="list-checks" size={20} /></span><b>{reqs.length}</b><span>ข้อกำหนด (หลักสูตร + เอกสาร)</span></button>
      </div>
      {#if mine && mine.met < mine.required && panel?.code !== mine.code}
        <button class="tm-mine" on:click={() => openPerson(mine)}><Icon name="bell" size={16} /> คุณเองยังขาดการอบรม {mine.required - mine.met} รายการ <span>ดูของฉัน <Icon name="chevron-right" size={14} /></span></button>
      {/if}
    {/if}
    {#if msg}<div class="save-ok">{msg}</div>{/if}

    <div class="split {panel ? 'has-panel' : ''}">
      <section class="bx list-bx">
        {#if manage}
          <div class="ltabs" role="tablist">
            {#each TABS as [key, label, n]}
              <button role="tab" aria-selected={view === key} class:on={view === key} on:click={() => setView(key)}>{label}{#if n != null} <span class="lt-n">{n}</span>{/if}</button>
            {/each}
          </div>
          <div class="ltools">
            <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder={view === 'courses' ? 'ค้นหาหลักสูตร รหัสเอกสาร' : 'ค้นหาชื่อ รหัส ตำแหน่ง'} aria-label="ค้นหา" /></label>
            <select class="lsel" bind:value={dept} on:change={load} aria-label="แผนก"><option value="">ทุกแผนก</option>{#each DEPTS as d}<option value={d}>{DEPTNAME[d]}</option>{/each}</select>
            {#if view !== 'grid'}
              <select class="lsel" bind:value={stF} aria-label="สถานะ">{#each filters as [v, l]}<option value={v}>{l}</option>{/each}</select>
            {/if}
            {#if view === 'courses'}<button class="btn-sec" on:click={() => { msg = ''; panel = { kind: 'newreq' } }}><Icon name="plus" size={15} /> เพิ่มข้อกำหนด</button>{/if}
          </div>
        {/if}

        {#if !reqs.length && view !== 'courses'}
          <div class="empty-state !py-12"><Icon name="list-checks" size={38} stroke={1.5} />
            <p>ยังไม่มีข้อกำหนดการอบรม</p>
            {#if manage}<button class="btn-sec" on:click={() => { setView('courses'); panel = { kind: 'newreq' } }}><Icon name="plus" size={15} /> เพิ่มข้อกำหนดแรก</button>{/if}
          </div>
        {:else if view === 'people' || !manage}
          {#if !peopleRows.length}
            <div class="empty-state !py-12"><Icon name="user" size={38} stroke={1.5} /><p>{!emps.length ? 'ไม่พบข้อมูลพนักงานของคุณในระบบ — ติดต่อฝ่ายบุคคล' : needle || stF ? 'ไม่พบพนักงานที่ตรงกับเงื่อนไข' : 'ไม่มีพนักงานในแผนกนี้'}</p></div>
          {:else}
            <table class="dtable">
              <thead><tr><th>รหัส</th><th>พนักงาน</th><th class="c-who">แผนก</th><th class="c-due">ผ่าน/ที่ต้องมี</th><th>สถานะ</th></tr></thead>
              <tbody>
                {#each peopleRows as e (e.code)}
                  {@const pl = pillOf(e)}
                  <tr class:sel={panel?.code === e.code} tabindex="0" on:click={() => openPerson(e)} on:keydown={(x) => x.key === 'Enter' && openPerson(e)}>
                    <td class="c-ref"><span class="ref">{e.code}</span></td>
                    <td class="c-title"><span class="t">{e.name}</span>{#if e.position}<span class="s">{e.position}</span>{/if}</td>
                    <td class="c-who">{DEPTNAME[e.dept] || e.dept || '—'}</td>
                    <td class="c-due"><span class="tm-prog"><span class="tm-bar"><i class:full={e.met >= e.required} style="width:{e.required ? Math.round((e.met / e.required) * 100) : 0}%"></i></span>{e.met}/{e.required}</span></td>
                    <td class="c-st"><span class="stp {pl[1]}">{pl[0]}</span></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        {:else if view === 'courses'}
          {#if !courseRows.length}
            <div class="empty-state !py-12"><Icon name="list-checks" size={38} stroke={1.5} /><p>{reqs.length ? 'ไม่พบข้อกำหนดที่ตรงกับเงื่อนไข' : 'ยังไม่มีข้อกำหนดการอบรม — กด “เพิ่มข้อกำหนด”'}</p></div>
          {:else}
            <table class="dtable">
              <thead><tr><th>ชนิด</th><th>หลักสูตร / เอกสาร</th><th class="c-who">ใครต้องผ่าน</th><th class="c-due">ผ่านแล้ว</th><th>ยังขาด</th></tr></thead>
              <tbody>
                {#each courseRows as x (x.r.id)}
                  <tr class:sel={panel?.id === x.r.id && panel?.kind === 'req'} tabindex="0" on:click={() => openReq(x.r)} on:keydown={(ev) => ev.key === 'Enter' && openReq(x.r)}>
                    <td class="c-ref"><span class="tm-kind k-{x.r.kind}">{x.r.kind === 'doc' ? 'เอกสาร' : 'หลักสูตร'}</span></td>
                    <td class="c-title"><span class="t">{x.r.title}</span><span class="s">{x.r.kind === 'doc' ? x.r.docCode : x.r.validityMonths ? `ทบทวนทุก ${x.r.validityMonths} เดือน` : 'ไม่หมดอายุ'}</span></td>
                    <td class="c-who">{tgt(x.r)}</td>
                    <td class="c-due"><span class="tm-prog"><span class="tm-bar"><i class:full={!x.miss} style="width:{x.need ? Math.round(((x.need - x.miss) / x.need) * 100) : 0}%"></i></span>{x.need - x.miss}/{x.need}</span></td>
                    <td class="c-st"><span class="stp {x.miss ? (x.expired ? 's-overdue' : 's-open') : x.need ? 's-closed' : ''}">{x.miss ? `${x.miss} คน` : x.need ? 'ครบ' : 'ไม่มีคน'}</span></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        {:else}
          <TrainingGrid rows={emps.filter((e) => hit(e.name, e.code, e.position))} {reqs} selCode={panel?.code || ''} on:person={(ev) => openPerson(ev.detail)} />
        {/if}
      </section>

      {#if person}
        <TrainingPerson bind:this={personEl} {person} {reqs} employees={emps} {me} canManage={manage} {docs}
          on:close={closePanel} on:open={openDoc} on:saved={onPersonSaved} />
      {:else if panel?.kind === 'req' && selReq}
        <TrainingReq req={selReq} employees={emps} {docs} positions={data.positions || []}
          on:close={closePanel} on:open={openDoc} on:person={(ev) => openPerson(ev.detail)} on:saved={onReqSaved}
          on:record={(ev) => openRecord(ev.detail, { kind: 'req', id: selReq.id })} />
      {:else if panel?.kind === 'newreq'}
        <TrainingReq req={null} employees={emps} {docs} positions={data.positions || []} on:close={closePanel} on:saved={onReqSaved} />
      {:else if panel?.kind === 'record'}
        <aside class="dpanel" aria-label="บันทึกการอบรม">
          <header class="dp-h">
            <div class="min-w-0 flex-1"><h2>บันทึกการอบรม</h2><p>อบรมภายนอก, OJT, ใบรับรองวิชาชีพ (นอก FM-HR-008) · บันทึกโดย {me?.name}</p></div>
            <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
          </header>
          <div class="dp-body">
            {#key panel.k}
              <TrainingRecordFields bind:this={recEl} bind:busy={recBusy} {reqs} employees={emps} preset={panel.preset} on:saved={onRecordSaved} />
            {/key}
          </div>
          <footer class="dp-f">
            <button class="btn-sec" disabled={recBusy} on:click={() => (panel = panel.back || null)}>ยกเลิก</button>
            <button class="btn-pri" disabled={recBusy} on:click={() => recEl.save()}>{recBusy ? 'กำลังบันทึก…' : 'บันทึกการอบรม'}</button>
          </footer>
        </aside>
      {/if}
    </div>
  {/if}
</div>
{#if panel && data}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  .tm-mine { display: flex; align-items: center; gap: 8px; width: 100%; padding: 10px 14px; border: 1px solid #F3DDB0; border-radius: 10px; background: #FDF8EC; color: var(--warn); font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  .tm-mine span { margin-left: auto; display: inline-flex; align-items: center; gap: 2px; color: var(--brand); font-weight: 500; white-space: nowrap; }
  .tm-prog { display: inline-flex; align-items: center; gap: 8px; color: var(--ink); }
  .tm-bar { width: 64px; height: 6px; border-radius: 999px; background: var(--canvas); overflow: hidden; flex-shrink: 0; }
  .tm-bar i { display: block; height: 100%; background: var(--warn); border-radius: 999px; }
  .tm-bar i.full { background: var(--ok); }
  .tm-kind { font-size: 12px; font-weight: 600; padding: 2px 8px; border-radius: 6px; background: var(--brand-light); color: var(--brand); white-space: nowrap; }
  .tm-kind.k-doc { background: #EEE9FB; color: #5B3FB0; }
  @media (max-width: 760px) { .tm-bar { width: 44px; } }
</style>
