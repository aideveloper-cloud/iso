<script>
  // ทบทวนฝ่ายบริหาร (ISO 9001:2015 ข้อ 9.3) — ตารางการประชุม + แท็บสถานะ + แท็บ "งานติดตาม" รวมทุกการประชุม
  //   แผงขวา (กว้าง): ขั้นตอน เตรียมวาระ → ประชุม/มอบหมายงาน → ลงนามอนุมัติ → ติดตามงาน → ปิด
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { MR_STATUS, isLate, today } from './lib/mreview.js'
  import { fmtDate } from './lib/changeNote.js'
  import MrDetail from './MrDetail.svelte'
  import MrMinutes from './MrMinutes.svelte'
  import MrActStatus from './MrActStatus.svelte'
  import Icon from './Icon.svelte'

  export let me = null
  export let focus = '' // เลขที่การประชุม หรือเลขที่งานติดตาม (เช่น MR-2569-010-A01) ที่ต้องเปิดทันที
  const dispatch = createEventDispatcher()

  let data = null, err = '', loading = true
  let tabF = '', q = '', actF = 'open'
  let openId = null, openAid = null // การประชุมที่เปิด + งานที่ต้องกางไว้
  let creating = false, printing = null, modal = false
  let allActs = null, actsErr = '' // งานติดตามทุกการประชุม (โหลดจากรายละเอียดแต่ละการประชุม)

  async function load() {
    err = ''
    try { data = await api.mrList(); if (data.error) throw new Error(data.error) } catch (x) { err = 'โหลดรายการไม่สำเร็จ: ' + x.message; data = data || null }
    loading = false
    if (data && !tabF) tabF = data.meetings.some((m) => ['draft', 'approve'].includes(m.status)) ? 'prep' : data.meetings.some((m) => m.status === 'monitoring') ? 'follow' : 'all'
    loadActs()
    if (focus && data) {
      const f = focus
      focus = ''
      const m = data.meetings.find((x) => x.refNo === f)
      const a = data.myActions?.find((x) => x.refNo === f)
      if (m) openMeeting(m.id)
      else if (a) openMeeting(a.meetingId, a.id)
      else if (/-A\d+$/.test(f)) {
        // งานของคนอื่น: หาจากงานติดตามทั้งหมด
        await loadActs()
        const x = (allActs || []).find((y) => y.refNo === f)
        if (x) openMeeting(x.meetingId, x.id)
      }
    }
  }
  let actsLoading = null
  function loadActs() {
    if (!data) return Promise.resolve()
    const ms = data.meetings.filter((m) => m.actions > 0 && !['draft', 'superseded'].includes(m.status))
    actsLoading = Promise.all(ms.map((m) => api.mrGet(m.id).then((d) => (d.error ? [] : d.actions.map((a) => ({ ...a, meetingRef: d.refNo, meetingRev: d.revision, period: d.period, mstatus: d.status }))))))
      .then((lists) => { allActs = lists.flat(); actsErr = '' })
      .catch((x) => { actsErr = 'โหลดงานติดตามไม่สำเร็จ: ' + x.message; allActs = allActs || [] })
    return actsLoading
  }
  onMount(load)

  // ---- การประชุม ----
  const TABS = [
    ['prep', 'กำลังเตรียม', (m) => ['draft', 'approve'].includes(m.status)],
    ['follow', 'ประชุมแล้ว', (m) => m.status === 'monitoring'],
    ['closed', 'ปิดแล้ว', (m) => ['closed', 'superseded'].includes(m.status)],
    ['all', 'ทั้งหมด', () => true],
  ]
  $: needle = q.trim().toLowerCase()
  $: meetings = (data?.meetings || []).filter((m) => !needle || [m.refNo, m.period, m.chair].some((s) => (s || '').toLowerCase().includes(needle)))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, meetings.filter(fn).length]))
  $: rows = tabF === 'acts' ? [] : meetings.filter((TABS.find(([k]) => k === tabF) || TABS[3])[2])

  // ---- งานติดตาม ----
  const ACT_FILTERS = [
    ['open', 'ยังไม่เสร็จ', (a) => ['not_started', 'in_progress'].includes(a.status)],
    ['mine', 'งานของฉัน', (a) => a.ownerCode === me?.empCode && a.status !== 'cancelled'],
    ['late', 'เลยกำหนด', (a) => isLate(a)],
    ['verify', 'รอทวนสอบ', (a) => a.status === 'completed' && a.effectiveness !== 'effective'],
    ['done', 'เสร็จและได้ผลแล้ว', (a) => a.status === 'completed' && a.effectiveness === 'effective'],
    ['all', 'ทั้งหมด', () => true],
  ]
  $: actBase = (allActs || []).filter((a) => !needle || [a.refNo, a.title, a.ownerName, a.meetingRef, a.dept].some((s) => (s || '').toLowerCase().includes(needle)))
  $: actRows = actBase.filter(ACT_FILTERS.find(([k]) => k === actF)[2])
    .slice().sort((a, b) => Number(isLate(b)) - Number(isLate(a)) || (a.dueDate || '9').localeCompare(b.dueDate || '9') || (a.refNo || '').localeCompare(b.refNo || ''))
  $: openActCount = allActs ? actBase.filter((a) => ['not_started', 'in_progress'].includes(a.status)).length
    : (data?.meetings || []).filter((m) => m.status === 'monitoring').reduce((n, m) => n + m.openActions, 0)
  $: myOpen = data?.myActions?.length || 0

  function openMeeting(id, aid = null) { creating = false; openAid = aid; openId = id }
  function closePanel() { openId = null; openAid = null; creating = false }
  function onChanged() { load() }

  // ---- สร้างการประชุม ----
  let f = {}, more = false, fErr = {}, formErr = '', saving = false, periodEl, dateEl
  function openCreate() {
    const y = new Date().getFullYear() + 543
    const qn = Math.floor(new Date().getMonth() / 3) + 1
    f = { period: `Q${qn}/${y}`, meetDate: today(), meetTime: '09:00', location: '', chair: '', secretary: me?.name || '', attendees: '', nextDue: '' }
    fErr = {}; formErr = ''; more = false
    openId = null; openAid = null; creating = true
    setTimeout(() => periodEl?.focus(), 30)
  }
  async function create() {
    fErr = {}
    if (!f.period.trim()) { fErr = { period: 'กรุณาระบุรอบการทบทวน' }; periodEl?.focus(); return }
    if (!f.meetDate) { fErr = { meetDate: 'กรุณาเลือกวันที่ประชุม' }; dateEl?.focus(); return }
    saving = true; formErr = ''
    const r = await api.mrCreate(f)
    saving = false
    if (!r.ok) { formErr = r.body.error || 'สร้างไม่สำเร็จ'; return }
    creating = false
    await load()
    tabF = 'prep'
    openMeeting(r.body.id)
  }

  const MST = { draft: 'draft', approve: 'verify', monitoring: 'in_progress', closed: 'closed', superseded: 'super' }
  function onKey(k) { if (k.key === 'Escape' && !modal && !printing && (openId || creating)) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

{#if printing}
  <div class="pg">
    <div class="pg-head no-print">
      <div class="min-w-0">
        <h1 class="pg-title">รายงานการประชุม {printing.refNo}</h1>
        <p class="pg-sub">พิมพ์หรือบันทึกเป็น PDF จากเบราว์เซอร์</p>
      </div>
      <div class="pg-act"><button class="btn-sec" on:click={() => (printing = null)}><Icon name="chevrons-left" size={16} /> กลับ</button></div>
    </div>
    <MrMinutes m={printing} />
  </div>
{:else}
  <div class="pg">
    <div class="pg-head">
      <div class="min-w-0">
        <h1 class="pg-title">ทบทวนฝ่ายบริหาร</h1>
        <p class="pg-sub pg-flow">ISO 9001 ข้อ 9.3 · ประชุม → มอบหมายงาน → ลงนามอนุมัติ → ติดตามจนปิด</p>
      </div>
      {#if data?.canCreate}<div class="pg-act"><button class="btn-pri" on:click={openCreate}><Icon name="plus" size={16} /> สร้างการประชุม</button></div>{/if}
    </div>

    <div class="split mr-split {openId || creating ? 'has-panel' : ''}">
      <section class="bx list-bx">
        <div class="ltabs" role="tablist">
          {#each TABS as [k, label]}
            <button role="tab" aria-selected={tabF === k} class:on={tabF === k} on:click={() => (tabF = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
          {/each}
          <button role="tab" aria-selected={tabF === 'acts'} class:on={tabF === 'acts'} on:click={() => (tabF = 'acts')}>งานติดตาม <span class="lt-n">{openActCount}</span></button>
        </div>
        <div class="ltools">
          <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder={tabF === 'acts' ? 'ค้นหาเลขที่งาน งาน ผู้รับผิดชอบ' : 'ค้นหาเลขที่ รอบ ประธาน'} aria-label="ค้นหา" /></label>
          {#if tabF === 'acts'}
            <select class="lsel" bind:value={actF} aria-label="สถานะงาน">
              {#each ACT_FILTERS as [k, l]}<option value={k}>{l}</option>{/each}
            </select>
          {/if}
        </div>
        {#if myOpen && tabF !== 'acts'}
          <button class="mine-hint" on:click={() => { tabF = 'acts'; actF = 'mine' }}><Icon name="flag" size={15} /> คุณมีงานติดตามที่ต้องทำ {myOpen} งาน <span class="mh-go">ดูงาน <Icon name="chevron-right" size={14} /></span></button>
        {/if}

        {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
        {#if loading}
          <div class="loadwrap !py-10"><span class="spin"></span></div>
        {:else if tabF === 'acts'}
          {#if actsErr}<div class="merr m-4">{actsErr}</div>{/if}
          {#if !allActs}
            <div class="loadwrap !py-10"><span class="spin"></span></div>
          {:else if !actRows.length}
            <div class="empty-state !py-12"><Icon name="flag" size={38} stroke={1.5} /><p>{needle ? 'ไม่พบงานที่ตรงกับคำค้น' : 'ไม่มีงานติดตามในกลุ่มนี้'}</p></div>
          {:else}
            <table class="dtable">
              <thead><tr><th>เลขที่งาน</th><th>งาน</th><th class="c-who">ผู้รับผิดชอบ</th><th class="c-due">กำหนดเสร็จ</th><th>สถานะ</th></tr></thead>
              <tbody>
                {#each actRows as a (a.id)}
                  <tr class:sel={openAid === a.id} tabindex="0" on:click={() => openMeeting(a.meetingId, a.id)} on:keydown={(k) => k.key === 'Enter' && openMeeting(a.meetingId, a.id)}>
                    <td class="c-ref"><span class="ref">{a.refNo}</span></td>
                    <td class="c-title"><span class="t">{a.title}</span><span class="s">{a.meetingRef} · รอบ {a.period}{a.mstatus === 'approve' ? ' · รออนุมัติ' : ''}</span></td>
                    <td class="c-who">{a.ownerName || '—'}{#if a.ownerCode && a.ownerCode === me?.empCode} <span class="me-tag">ฉัน</span>{/if}</td>
                    <td class="c-due {isLate(a) ? 'late' : ''}">{a.dueDate ? fmtDate(a.dueDate) : '—'}</td>
                    <td class="c-st"><MrActStatus {a} /></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        {:else if !rows.length}
          <div class="empty-state !py-12"><Icon name="building" size={38} stroke={1.5} /><p>{needle ? 'ไม่พบการประชุมที่ตรงกับคำค้น' : data?.meetings?.length ? 'ไม่มีการประชุมในแท็บนี้' : 'ยังไม่มีการประชุมทบทวนฝ่ายบริหาร'}</p></div>
        {:else}
          <table class="dtable">
            <thead><tr><th>เลขที่</th><th>การประชุม</th><th class="c-who">งานติดตาม</th><th class="c-due">วันที่ประชุม</th><th>สถานะ</th></tr></thead>
            <tbody>
              {#each rows as m (m.id)}
                <tr class:sel={openId === m.id} tabindex="0" on:click={() => openMeeting(m.id)} on:keydown={(k) => k.key === 'Enter' && openMeeting(m.id)}>
                  <td class="c-ref"><span class="ref">{m.refNo}</span>{#if m.revision}<span class="rev">ฉบับแก้ไข {m.revision}</span>{/if}</td>
                  <td class="c-title"><span class="t">ทบทวนฝ่ายบริหาร {m.period}</span>{#if m.chair}<span class="s">ประธาน {m.chair}</span>{/if}</td>
                  <td class="c-who">
                    {#if !m.actions}<span class="mutx">ยังไม่มีงาน</span>
                    {:else}{m.actions} งาน{#if m.openActions} · ค้าง {m.openActions}{/if}{#if m.lateActions} · <b class="late-n">เลยกำหนด {m.lateActions}</b>{/if}{/if}
                  </td>
                  <td class="c-due">{fmtDate(m.meetDate)}</td>
                  <td class="c-st"><span class="stp s-{MST[m.status]}">{MR_STATUS[m.status]}</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>

      {#if creating}
        <aside class="dpanel" aria-label="สร้างการประชุมทบทวน">
          <header class="dp-h">
            <div class="min-w-0 flex-1"><h2>สร้างการประชุมทบทวนฝ่ายบริหาร</h2><p>ระบบดึงข้อมูลนำเข้า 13 หัวข้อจากระบบให้ทันที · เลขที่ออกให้อัตโนมัติ</p></div>
            <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
          </header>
          <div class="dp-body">
            <div class="fgrid">
              <label class="fld"><span class="fl">รอบการทบทวน <em>*</em></span><input bind:this={periodEl} bind:value={f.period} on:input={() => (fErr = {})} aria-invalid={!!fErr.period} placeholder="เช่น Q3/2569" />{#if fErr.period}<span class="ferr">{fErr.period}</span>{/if}</label>
              <label class="fld"><span class="fl">วันที่ประชุม <em>*</em></span><input bind:this={dateEl} type="date" bind:value={f.meetDate} on:input={() => (fErr = {})} aria-invalid={!!fErr.meetDate} />{#if fErr.meetDate}<span class="ferr">{fErr.meetDate}</span>{/if}</label>
            </div>
            <label class="fld"><span class="fl">ประธาน</span><input bind:value={f.chair} placeholder="เช่น กรรมการผู้จัดการ" /></label>
            <button class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (เวลา สถานที่ เลขานุการ ผู้เข้าประชุม)'}</button>
            {#if more}
              <div class="fgrid">
                <label class="fld"><span class="fl">เวลา</span><input bind:value={f.meetTime} /></label>
                <label class="fld"><span class="fl">สถานที่</span><input bind:value={f.location} /></label>
                <label class="fld"><span class="fl">เลขานุการ</span><input bind:value={f.secretary} /></label>
                <label class="fld"><span class="fl">ทบทวนครั้งถัดไป</span><input type="date" bind:value={f.nextDue} /></label>
              </div>
              <label class="fld"><span class="fl">ผู้เข้าประชุม</span><textarea rows="3" bind:value={f.attendees} placeholder="หนึ่งคนต่อบรรทัด: ชื่อ – ตำแหน่ง"></textarea></label>
            {/if}
            {#if formErr}<div class="merr">{formErr}</div>{/if}
          </div>
          <footer class="dp-f">
            <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
            <button class="btn-pri" disabled={saving} on:click={create}>{saving ? 'กำลังสร้าง…' : 'สร้างและดึงข้อมูล'}</button>
          </footer>
        </aside>
      {:else if openId}
        <aside class="dpanel" aria-label="การประชุมทบทวน">
          {#key openId}
            <MrDetail id={openId} {me} focusAid={openAid} bind:modal
              on:close={closePanel} on:changed={onChanged} on:open={(e) => openMeeting(e.detail)} on:print={(e) => (printing = e.detail)}
              on:doc={(e) => dispatch('doc', e.detail)} />
          {/key}
        </aside>
      {/if}
    </div>
  </div>
  {#if openId || creating}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}
{/if}

<style>
  @media (min-width: 1200px) { .split.mr-split.has-panel { grid-template-columns: minmax(0, 1fr) 600px; } }
  @media (max-width: 1199px) { .mr-split .dpanel { width: min(680px, 100%); } }
  .stp.s-draft { background: #E8EEF8; color: var(--brand); }
  .stp.s-super { background: var(--canvas); color: var(--faint); }
  .dtable .rev { display: block; font-size: 12px; color: var(--mut); margin-top: 2px; }
  .dtable .c-st { white-space: nowrap; }
  .mutx { font-size: 12.5px; color: var(--faint); }
  .late-n { color: var(--danger); font-weight: 600; }
  .me-tag { display: inline-block; padding: 0 7px; border-radius: 999px; background: #FDF3E1; color: var(--warn); font-size: 11.5px; font-weight: 600; }
  .mine-hint { display: flex; align-items: center; gap: 8px; width: 100%; padding: 10px 14px; border: 0; border-bottom: 1px solid var(--line); background: #FFF9EE; color: var(--ink); font: inherit; font-size: 13.5px; cursor: pointer; text-align: left; }
  .mine-hint :global(svg) { color: var(--warn); flex: none; }
  .mh-go { margin-left: auto; display: inline-flex; align-items: center; gap: 2px; color: var(--brand); font-weight: 600; white-space: nowrap; }
  .split.has-panel .dtable .c-due { display: none; }
  @media (max-width: 1199px) { .split.has-panel .dtable .c-due { display: table-cell; } }
  @media (max-width: 760px) { .split.has-panel .dtable .c-due { display: block; } }
</style>
