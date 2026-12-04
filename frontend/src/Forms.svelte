<script>
  // กรอกแบบฟอร์ม (e-form): งานของฉัน — รอฉันอนุมัติ / ร่างของฉัน / ส่งแล้ว / ตีกลับ — และเริ่มกรอกแบบฟอร์มใหม่
  //   รายการแบบตาราง + แท็บสถานะ · ปุ่ม "กรอกแบบฟอร์มใหม่" เปิดแผงขวาเลือกแบบฟอร์ม (ค้นหา จัดกลุ่มตามแผนก)
  //   เปิดใบ → หน้ากรอก/อนุมัติแบบกว้าง (FormsRecord) ที่บอก "ขั้นถัดไปของคุณ" อย่างเดียว
  //   ใบที่อนุมัติแล้วของทุกแบบฟอร์มค้นดูที่เมนู "บันทึกที่กรอกแล้ว" (Records.svelte)
  import { onMount, tick, createEventDispatcher } from 'svelte'
  import * as XLSX from 'xlsx'
  import { api } from './lib/api.js'
  import { DEPTNAME, MODULE_FORMS } from './lib/const.js'
  import Icon from './Icon.svelte'
  import FormsRecord from './FormsRecord.svelte'
  import FormsLists from './FormsLists.svelte'
  import { STATUS, thDate } from './FormsPaper.svelte'

  export let launch = null
  export let me = null
  export let focus = '' // เลขที่บันทึกที่ต้องเปิดทันที (จากงานของฉัน/กระดิ่ง)
  const dispatch = createEventDispatcher()

  $: writer = !!me && me.role !== 'viewer'
  $: isAdmin = me?.role === 'admin'
  $: approver = me?.role === 'approver' || isAdmin

  let schemas = [], list = [], pend = [], stats = { thisMonth: 0, pending: 0, overdue: 0 }
  let loading = true, err = '', msg = ''
  let tabF = '', q = '', formF = '', statusF = ''
  let rec = null, recFresh = false, recKey = 0, recCmp
  let panel = '' // pick | training | admin
  let listsOpen = false

  async function load() {
    loading = true; err = ''
    try {
      ;[schemas, list, pend, stats] = await Promise.all([
        api.schemas(),
        api.formRecords({}),
        approver ? api.formPending().then((p) => p.items || []) : Promise.resolve([]),
        api.formStats(),
      ])
      if (!Array.isArray(list)) throw new Error(list?.error || 'รูปแบบข้อมูลไม่ถูกต้อง')
    } catch (e) { err = 'โหลดรายการไม่สำเร็จ: ' + e.message; list = Array.isArray(list) ? list : [] }
    loading = false
    await tick()
    if (!tabF) tabF = (approver && pend.length && 'todo') || (counts.returned && 'returned') || (counts.draft && 'draft') || (counts.sent && 'sent') || 'all'
  }
  function counted() { api.formStats().then((x) => (stats = x)).catch(() => {}); dispatch('changed') }

  onMount(async () => {
    await load()
    if (focus) {
      const f = focus; focus = ''
      const hit = [...pend, ...list].find((r) => r.refNo === f) || (await api.formRecords({ q: f }).catch(() => [])).find?.((r) => r.refNo === f)
      if (hit) openId(hit.id); else err = `ไม่พบบันทึก ${f} หรือคุณไม่มีสิทธิ์เห็น`
    }
  })

  // ---- แท็บ ----
  const mine = (r) => r.preparedBy === me?.empCode
  const TAB_DEF = [
    ['todo', 'รอฉันอนุมัติ'],
    ['draft', 'ร่างของฉัน', (r) => mine(r) && r.status === 'draft'],
    ['sent', 'ส่งแล้ว', (r) => mine(r) && ['approve', 'approved'].includes(r.status)],
    ['returned', 'ตีกลับ', (r) => mine(r) && r.status === 'returned'],
    ['all', 'ทั้งหมด', () => true],
  ]
  $: TABS = TAB_DEF.filter(([k]) => (k === 'todo' ? approver : k === 'all' || writer))
  $: formName = Object.fromEntries((schemas || []).map((x) => [x.formCode, x.title]))
  $: needle = q.trim().toLowerCase()
  const hitQ = (r, n) => !n || [r.refNo, r.title, formName[r.formCode], r.formCode, r.preparedName, r.place].some((s) => String(s || '').toLowerCase().includes(n))
  $: srcOf = (k) => (k === 'todo' ? pend : list)
  $: base = (k) => srcOf(k).filter((r) => (!formF || r.formCode === formF) && hitQ(r, needle))
  $: counts = Object.fromEntries(TAB_DEF.map(([k, , fn]) => [k, base(k).filter(fn || (() => true)).length]))
  $: curDef = TAB_DEF.find(([k]) => k === tabF) || TAB_DEF[4]
  $: rows = base(curDef[0]).filter(curDef[2] || (() => true)).filter((r) => curDef[0] !== 'all' || !statusF || r.status === statusF)
  $: formsInList = [...new Set([...list, ...pend].map((r) => r.formCode))].sort()
  const stCls = (s) => ({ draft: 'draft', approve: 'wait', approved: 'closed', returned: 'overdue', imported: 'open' }[s] || 'mut')
  const when = (r) => thDate((r.submittedAt || r.updatedAt || r.createdAt || '').slice(0, 10))
  const isDraftNo = (r) => (r.refNo || '').startsWith('DRAFT-')
  const EMPTY = { todo: 'ไม่มีใบรอคุณอนุมัติ', draft: 'ไม่มีใบร่างค้าง', sent: 'ยังไม่มีใบที่คุณส่ง', returned: 'ไม่มีใบถูกตีกลับ', all: 'ยังไม่มีบันทึก' }

  // ---- เปิด/ปิดใบ ----
  async function openId(id, fresh = false) {
    err = ''; msg = ''
    try {
      const b = await api.formGet(id)
      if (b.error) throw new Error(b.error)
      await closeRec(false)
      panel = ''; rec = b; recFresh = fresh; recKey += 1
    } catch (e) { err = 'เปิดใบไม่สำเร็จ: ' + e.message }
  }
  async function closeRec(reload = true, m = '') {
    if (recCmp) await recCmp.leave()
    if (!rec) return
    rec = null; recFresh = false
    if (m) msg = m
    if (reload) load()
  }

  // ---- เริ่มกรอกใหม่ ----
  let pq = '', pickEl
  function openPicker() { closeRec(); panel = 'pick'; pq = ''; setTimeout(() => pickEl?.focus(), 30) }
  async function startNew(code) {
    if (!writer) { err = 'สิทธิ์นี้ดูได้อย่างเดียว'; return }
    if (MODULE_FORMS[code]) { dispatch('goto', { tab: MODULE_FORMS[code][0] }); return }
    await closeRec(false)
    const { ok, body } = await api.formCreate(code)
    if (!ok) { err = body.error || 'เปิดฟอร์มไม่ได้'; panel = ''; return }
    panel = ''; msg = ''
    rec = body; recFresh = true; recKey += 1
  }
  $: pneedle = pq.trim().toLowerCase()
  $: pickable = (schemas || []).filter((s) => !MODULE_FORMS[s.formCode] && (!pneedle || s.formCode.toLowerCase().includes(pneedle) || (s.title || '').toLowerCase().includes(pneedle)))
  $: pickGroups = Object.entries(pickable.reduce((m, s) => { const d = s.formCode.split('-')[1] || 'อื่น ๆ'; (m[d] ||= []).push(s); return m }, {})).sort((a, b) => a[0].localeCompare(b[0]))
  $: moduleForms = (schemas || []).filter((s) => MODULE_FORMS[s.formCode] && (!pneedle || s.formCode.toLowerCase().includes(pneedle) || (s.title || '').toLowerCase().includes(pneedle)))

  // จากที่อื่น (บันทึกที่กรอกแล้ว / หน้าแรก): เริ่มกรอกแบบฟอร์มนั้นทันที หรือกรองรายการ
  let seenLaunch = 0
  $: if (launch && launch.n && launch.n !== seenLaunch) { seenLaunch = launch.n; doLaunch(launch) }
  async function doLaunch(l) {
    if (l.mode === 'list') { await closeRec(false); formF = l.code || ''; tabF = 'all'; return }
    if (!l.code) { openPicker(); return }
    startNew(l.code)
  }

  // ---- เครื่องมืออื่น ----
  function exportXlsx() {
    const sheet = rows.map((r) => ({
      เลขที่: r.refNo, แบบฟอร์ม: r.formCode, เรื่อง: r.title || formName[r.formCode] || '', สถานะ: STATUS[r.status] || r.status,
      วันที่อบรม: r.trainDate || '', สถานที่: r.place || '', ผู้จัดทำ: r.preparedName, แผนก: r.dept,
    }))
    const wb = XLSX.utils.book_new()
    XLSX.utils.book_append_sheet(wb, XLSX.utils.json_to_sheet(sheet), 'บันทึก')
    XLSX.writeFile(wb, 'form-records.xlsx')
  }
  let training = [], tq = '', tLoading = false
  async function loadTraining() { tLoading = true; try { training = await api.formTraining(tq) } catch (e) { training = [] } tLoading = false }
  function openTraining() { panel = 'training'; loadTraining() }
  let csv = '', schemaText = '', adminMsg = ''
  async function importCsv() {
    const { ok, body } = await api.employeeSave({ csv })
    adminMsg = ok ? `นำเข้า ${body.count} คน` : (body.error || 'นำเข้าไม่ได้')
  }
  async function importSchema() {
    let parsed
    try { parsed = JSON.parse(schemaText) } catch { adminMsg = 'JSON ไม่ถูกต้อง'; return }
    const { ok, body } = await api.schemaSave(parsed)
    adminMsg = ok ? 'บันทึก schema แล้ว' : (body.error || 'บันทึกไม่ได้')
    if (ok) schemas = await api.schemas()
  }

  function onKey(k) { if (k.key === 'Escape' && !rec && panel && !listsOpen) panel = '' }
</script>

<svelte:window on:keydown={onKey} />

{#if rec}
  {#key recKey}
    <FormsRecord bind:this={recCmp} body={rec} {me} fresh={recFresh} on:changed={counted} on:close={(e) => closeRec(true, e.detail?.msg || '')} />
  {/key}
{:else}
<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">กรอกแบบฟอร์ม</h1>
      <p class="pg-sub">กรอก → ส่งอนุมัติ → ลงนามด้วย PIN · รออนุมัติทั้งระบบ {stats.pending}{#if stats.overdue} · <span class="text-danger">ค้างเกิน 7 วัน {stats.overdue}</span>{/if} · เดือนนี้ {stats.thisMonth} ใบ</p>
    </div>
    {#if writer}<div class="pg-act"><button class="btn-pri" on:click={openPicker}><Icon name="plus" size={16} /> กรอกแบบฟอร์มใหม่</button></div>{/if}
  </div>

  {#if msg}<div class="save-ok !mb-0">{msg}</div>{/if}

  <div class="split {panel ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tabF === k} class:on={tabF === k} on:click={() => (tabF = k)}>{label} <span class="lt-n">{counts[k] ?? 0}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาเลขที่ เรื่อง ผู้จัดทำ" aria-label="ค้นหาบันทึก" /></label>
        <select class="lsel" bind:value={formF} aria-label="แบบฟอร์ม">
          <option value="">ทุกแบบฟอร์ม</option>
          {#each formsInList as c}<option value={c}>{c}{formName[c] ? ' · ' + formName[c] : ''}</option>{/each}
        </select>
        {#if tabF === 'all'}
          <select class="lsel f-st" bind:value={statusF} aria-label="สถานะ">
            <option value="">ทุกสถานะ</option>
            {#each Object.entries(STATUS) as [k, lab]}<option value={k}>{lab}</option>{/each}
          </select>
        {/if}
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12"><Icon name="clipboard-list" size={38} stroke={1.5} />
          <p>{needle || formF ? 'ไม่พบใบที่ตรงกับคำค้น' : EMPTY[tabF] || 'ไม่มีใบในแท็บนี้'}</p>
          {#if writer && !needle && tabF !== 'todo'}<button class="btn-sec" on:click={openPicker}><Icon name="plus" size={15} /> กรอกแบบฟอร์มใหม่</button>{/if}
        </div>
      {:else}
        <table class="dtable">
          <thead><tr><th>เลขที่</th><th>เรื่อง</th><th class="c-who">ผู้จัดทำ</th><th class="c-due">วันที่</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as r (r.id)}
              <tr tabindex="0" on:click={() => openId(r.id)} on:keydown={(k) => k.key === 'Enter' && openId(r.id)}>
                <td class="c-ref"><span class="ref" class:draftno={isDraftNo(r)}>{isDraftNo(r) ? 'ยังไม่ออกเลข' : r.refNo}</span></td>
                <td class="c-title"><span class="t">{r.title || formName[r.formCode] || r.formCode}</span><span class="s">{r.formCode}{#if r.title && formName[r.formCode]} · {formName[r.formCode]}{/if}{#if r.revNo > 1} · แก้ครั้งที่ {r.revNo}{/if}</span></td>
                <td class="c-who">{r.preparedName || '—'}</td>
                <td class="c-due">{when(r)}</td>
                <td class="c-st"><span class="stp s-{stCls(r.status)}">{STATUS[r.status] || r.status}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}

      <div class="ftools">
        <span class="ft-l">เพิ่มเติม:</span>
        <button on:click={openTraining}><Icon name="graduation-cap" size={14} /> ประวัติอบรม (FM-HR-007)</button>
        <button on:click={() => (listsOpen = true)}><Icon name="list-checks" size={14} /> รายการตัวเลือก</button>
        {#if rows.length}<button class="desk" on:click={exportXlsx}><Icon name="file-spreadsheet" size={14} /> ส่งออก Excel</button>{/if}
        {#if isAdmin}<button on:click={() => { panel = 'admin'; adminMsg = '' }}><Icon name="settings" size={14} /> นำเข้าข้อมูล (ผู้ดูแล)</button>{/if}
      </div>
    </section>

    {#if panel === 'pick'}
      <aside class="dpanel" aria-label="เลือกแบบฟอร์ม">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>กรอกแบบฟอร์มใหม่</h2><p>เลือกแบบฟอร์ม · ผู้จัดทำคือคุณ ({me?.name}) · เลขที่ออกตอนส่งอนุมัติ</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={() => (panel = '')}><Icon name="x" size={18} /></button>
        </header>
        <div class="pk-search">
          <label class="lsearch"><Icon name="search" size={16} /><input bind:this={pickEl} bind:value={pq} placeholder="พิมพ์รหัสหรือชื่อแบบฟอร์ม เช่น ใบขอซื้อ" aria-label="ค้นหาแบบฟอร์ม"
            on:keydown={(k) => k.key === 'Enter' && pickable.length === 1 && startNew(pickable[0].formCode)} /></label>
        </div>
        <div class="dp-body pk-body">
          {#if !pickGroups.length}
            <div class="empty-state !py-8"><Icon name="search" size={30} stroke={1.5} /><p>ไม่พบแบบฟอร์มที่ตรงกับคำค้น</p></div>
          {/if}
          {#each pickGroups as [dept, fs]}
            <div class="pk-g">
              <div class="pk-h">{DEPTNAME[dept] || dept} <span>{dept}</span></div>
              {#each fs as s (s.formCode)}
                <button class="pk-i" on:click={() => startNew(s.formCode)}>
                  <span class="pk-code">{s.formCode}</span><span class="pk-t">{s.title || '—'}</span><Icon name="chevron-right" size={16} />
                </button>
              {/each}
            </div>
          {/each}
          {#if moduleForms.length}
            <details class="dsec">
              <summary>บันทึกที่กรอกในเมนูอื่นของระบบ ({moduleForms.length})</summary>
              <p class="dtext text-mut text-[13px]">แบบฟอร์มเหล่านี้มีหน้าจอเฉพาะ — กดแล้วพาไปเมนูนั้น</p>
              {#each moduleForms as s (s.formCode)}
                <button class="pk-i" on:click={() => dispatch('goto', { tab: MODULE_FORMS[s.formCode][0] })}>
                  <span class="pk-code">{s.formCode}</span><span class="pk-t">{s.title} <small>→ {MODULE_FORMS[s.formCode][1]}</small></span><Icon name="external-link" size={15} />
                </button>
              {/each}
            </details>
          {/if}
        </div>
      </aside>
    {:else if panel === 'training'}
      <aside class="dpanel" aria-label="ประวัติอบรม">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>ประวัติอบรม</h2><p>จากบันทึกการฝึกอบรม FM-HR-007 ที่อนุมัติแล้ว</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={() => (panel = '')}><Icon name="x" size={18} /></button>
        </header>
        <div class="pk-search">
          <label class="lsearch"><Icon name="search" size={16} /><input bind:value={tq} on:keydown={(k) => k.key === 'Enter' && loadTraining()} placeholder="ค้นชื่อ / หลักสูตร / เลขที่ แล้วกด Enter" aria-label="ค้นหาประวัติอบรม" /></label>
        </div>
        <div class="dp-body">
          {#if tLoading}<div class="loadwrap"><span class="spin"></span></div>
          {:else if !training.length}<div class="empty-state !py-8"><p>ไม่พบประวัติอบรม</p></div>
          {:else}
            <ul class="tr-list">
              {#each training as t}
                <li class:fail={t.result === 'fail'}>
                  <div><b>{t.name}</b> <span class="text-mut">{t.empCode}</span></div>
                  <div class="text-[13px]">{t.course}</div>
                  <div class="tr-m"><span>{thDate(t.trainDate)}</span><span class:text-danger={t.result === 'fail'}>{t.result === 'fail' ? 'ไม่ผ่าน — ต้องอบรมซ้ำ' : t.result === 'pass' ? 'ผ่าน' : '—'}</span>
                    <button on:click={() => openId(t.recordId)}>{t.refNo}</button></div>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </aside>
    {:else if panel === 'admin'}
      <aside class="dpanel" aria-label="นำเข้าข้อมูล">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>นำเข้าข้อมูล (ผู้ดูแล)</h2><p>พนักงานจาก CSV และโครงแบบฟอร์ม (JSON)</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={() => (panel = '')}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          {#if adminMsg}<div class="save-ok !mb-0">{adminMsg}</div>{/if}
          <label class="fld"><span class="fl">นำเข้าพนักงาน (CSV)</span><textarea rows="6" bind:value={csv} placeholder="emp_code,name_th,name_en,position,dept,role,pin"></textarea>
            <span class="fh">คอลัมน์: emp_code,name_th,name_en,position,dept,role,pin</span></label>
          <button class="btn-sec" disabled={!csv.trim()} on:click={importCsv}><Icon name="upload" size={15} /> นำเข้าพนักงาน</button>
          <label class="fld"><span class="fl">schema แบบฟอร์ม (JSON)</span><textarea rows="6" bind:value={schemaText}></textarea></label>
          <button class="btn-sec" disabled={!schemaText.trim()} on:click={importSchema}><Icon name="save" size={15} /> บันทึก schema</button>
          <p class="fh">เปลี่ยน PIN และตั้งลายเซ็น: กดชื่อของคุณที่มุมขวาบน → บัญชีของฉัน</p>
        </div>
      </aside>
    {/if}
  </div>
</div>
{#if panel}<div class="dp-shade" on:click={() => (panel = '')} aria-hidden="true"></div>{/if}
{/if}

{#if listsOpen}<FormsLists on:close={() => (listsOpen = false)} />{/if}

<style>
  .ref.draftno { font-weight: 500; color: var(--faint); font-size: 12.5px; }
  .stp.s-draft { background: #EEF1F5; color: var(--mut); }
  .stp.s-wait { background: #FDF3E1; color: var(--warn); }
  .stp.s-mut { background: var(--canvas); color: var(--faint); }
  .f-st { flex-basis: 160px; }
  .ftools { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 14px; padding: 10px 14px; border-top: 1px solid var(--line); font-size: 13px; }
  .ft-l { color: var(--faint); }
  .ftools button { display: inline-flex; align-items: center; gap: 5px; border: 0; background: none; padding: 4px 0; font: inherit; font-size: 13px; color: var(--brand); cursor: pointer; }
  .ftools button:hover { text-decoration: underline; }
  .pk-search { padding: 12px 16px; border-bottom: 1px solid var(--line); display: flex; }
  .pk-body { gap: 16px; }
  .pk-g { display: flex; flex-direction: column; gap: 2px; }
  .pk-h { font-size: 12.5px; font-weight: 600; color: var(--mut); padding: 0 4px 4px; }
  .pk-h span { font-weight: 400; color: var(--faint); margin-left: 4px; }
  .pk-i { display: flex; align-items: center; gap: 10px; width: 100%; padding: 10px; border: 0; border-radius: 10px; background: none; font: inherit; text-align: left; cursor: pointer; color: var(--faint); }
  .pk-i:hover, .pk-i:focus-visible { background: var(--brand-light); color: var(--brand); outline: none; }
  .pk-code { flex-shrink: 0; width: 88px; font-size: 12.5px; font-weight: 600; color: var(--brand); }
  .pk-t { flex: 1; min-width: 0; font-size: 14px; color: var(--ink); line-height: 1.4; }
  .pk-t small { color: var(--mut); font-size: 12px; }
  .tr-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .tr-list li { padding: 10px 4px; border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 2px; font-size: 14px; }
  .tr-list li.fail { background: #FDF5F4; }
  .tr-m { display: flex; gap: 10px; flex-wrap: wrap; font-size: 12.5px; color: var(--mut); }
  .tr-m button { margin-left: auto; border: 0; background: none; padding: 0; font: inherit; color: var(--brand); text-decoration: underline; cursor: pointer; }
  @media (max-width: 760px) { .ftools .desk { display: none; } .pk-code { width: 76px; } }
</style>
