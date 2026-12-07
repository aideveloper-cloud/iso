<script>
  // คำขอแก้ไขเอกสาร (DCR, ISO 9001:2015 ข้อ 7.5.2–7.5.3): ตาราง + แท็บสถานะ + แผงสรุปด้านขวา
  //   ขั้นตอน: ผู้จัดทำส่งฉบับร่าง → ผู้ทบทวนลงนาม → ผู้อนุมัติลงนาม (PIN) → มีผลบังคับใช้เป็นฉบับใหม่
  //   การอนุมัติ/ตีกลับ/ส่งใหม่/ยกเลิก ทำในหน้าเอกสาร (DocViewer) — แผงขวาบอกขั้นถัดไปและปุ่มเปิดเอกสารที่คำขอนั้น
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DCR_STATUS, dcrStepLabel, fmtWhen } from './lib/changeNote.js'
  import Icon from './Icon.svelte'

  export let me = null
  /** เปลี่ยนค่าเมื่อมีการบันทึกที่อื่น เพื่อโหลดรายการใหม่ */
  export let refresh = 0
  export let focus = '' // เลขที่คำขอที่ต้องเปิดทันที (จากงานของฉัน/กระดิ่ง)
  const dispatch = createEventDispatcher()

  // สีป้ายสถานะ: ใช้ชุดสีกลางของ .stp
  const PILL = { review: 's-verify', approve: 's-verify', returned: 's-overdue', effective: 's-closed', cancelled: 's-cancelled' }
  const STEPS = ['ส่งฉบับร่าง', 'ทบทวน', 'อนุมัติ', 'มีผลบังคับใช้']

  let list = [], loading = true, err = '', q = '', dept = ''
  let tab = 'wait', firstLoad = true
  let d = null, steps = [], stepsLoading = false, stepsErr = ''

  $: approverRole = ['approver', 'admin'].includes(me?.role)
  const isWait = (c) => !!(c.can?.review || c.can?.approve || c.can?.resubmit)
  const isOpen = (c) => ['review', 'approve', 'returned'].includes(c.status)
  $: TABS = [
    ['wait', approverRole ? 'รอฉันลงนาม' : 'รอฉันแก้ไข', isWait],
    ['own', 'ของฉัน', (c) => !!me && c.preparedBy === me.empCode],
    ['open', 'กำลังดำเนินการ', isOpen],
    ['done', 'เสร็จแล้ว', (c) => c.status === 'effective'],
    ['cancelled', 'ยกเลิก', (c) => c.status === 'cancelled'],
    ['all', 'ทั้งหมด', () => true],
  ]

  async function load() {
    loading = true; err = ''
    try { list = await api.changes() } catch (x) { err = 'โหลดรายการไม่สำเร็จ: ' + x.message }
    loading = false
    if (firstLoad) { firstLoad = false; if (!list.some(isWait)) tab = list.some(isOpen) ? 'open' : 'all' }
    if (focus) {
      const c = list.find((x) => x.refNo === focus); focus = ''
      if (c) { tab = 'all'; select(c); openInDoc(c) }
    } else if (d) {
      const c = list.find((x) => x.id === d.id)
      if (c) { d = c; loadSteps(c) } else d = null
    }
  }
  onMount(load)
  let lastRefresh = refresh
  $: if (refresh !== lastRefresh) { lastRefresh = refresh; load() }

  $: depts = [...new Set(list.map((c) => c.deptName).filter(Boolean))].sort((a, b) => a.localeCompare(b, 'th'))
  $: needle = q.trim().toLowerCase()
  $: base = list.filter((c) => (!dept || c.deptName === dept)
    && (!needle || [c.refNo, c.docCode, c.docName, c.preparedName, c.reason].some((s) => (s || '').toLowerCase().includes(needle))))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, base.filter(fn).length]))
  $: tabFn = (TABS.find(([k]) => k === tab) || TABS[0])[2]
  $: rows = base.filter(tabFn).slice().sort((a, b) => Number(isWait(b)) - Number(isWait(a)) || (b.updatedAt || '').localeCompare(a.updatedAt || ''))

  function rowHint(c) {
    if (c.can?.review) return 'รอคุณทบทวน'
    if (c.can?.approve) return 'รอคุณอนุมัติ'
    if (c.can?.resubmit) return 'ถูกตีกลับ — รอคุณแก้ไขและส่งใหม่'
    return ''
  }

  // ---- แผงสรุป ----
  async function loadSteps(c) {
    stepsLoading = true; stepsErr = ''
    try {
      const r = await api.change(c.id)
      if (r.error) throw new Error(r.error)
      if (d?.id === c.id) steps = r.steps || []
    } catch (x) { if (d?.id === c.id) { steps = []; stepsErr = 'โหลดประวัติไม่สำเร็จ: ' + x.message } }
    stepsLoading = false
  }
  function select(c) { d = c; steps = []; loadSteps(c) }
  function closePanel() { d = null }
  function openInDoc(c) { dispatch('open', { code: c.docCode, change: c.id }) }

  const fmtSize = (n) => (!n ? '' : n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`)
  $: lastReturn = steps.filter((s) => s.action === 'return').pop()
  $: cancelStep = steps.filter((s) => s.action === 'cancel').pop()
  $: stepIdx = !d ? -1 : d.status === 'effective' ? 4 : d.status === 'approve' ? 2 : d.status === 'review' ? 1 : d.status === 'returned' ? 0 : -1
  // ขั้นถัดไป: ข้อความเดียว + ปุ่มเดียวที่ต้องกด (ทำต่อในหน้าเอกสาร)
  $: next = !d ? null
    : d.status === 'effective' ? { tone: 'ok', label: 'เสร็จสิ้น', text: `มีผลบังคับใช้แล้วเป็นฉบับ ${d.newRev}${d.closedAt ? ' เมื่อ ' + fmtWhen(d.closedAt) : ''}`, btn: 'เปิดเอกสารฉบับนี้', pri: false }
    : d.status === 'cancelled' ? { tone: 'mut', label: 'สถานะ', text: `ยกเลิกคำขอแล้ว${cancelStep?.comment ? ': ' + cancelStep.comment : ''}`, btn: 'เปิดเอกสาร', pri: false }
    : d.can?.review ? { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: 'ตรวจฉบับร่าง แล้วลงนามผู้ทบทวน (PIN) หรือตีกลับให้ผู้จัดทำแก้', btn: 'เปิดฉบับร่างเพื่อทบทวน', icon: 'pen-line', pri: true }
    : d.can?.approve ? { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: 'ตรวจฉบับร่าง แล้วอนุมัติ (ลงนามด้วย PIN) หรือตีกลับให้ผู้จัดทำแก้', btn: 'เปิดฉบับร่างเพื่ออนุมัติ', icon: 'pen-line', pri: true }
    : d.can?.resubmit ? { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: 'คำขอถูกตีกลับ แก้ฉบับร่างตามความเห็นแล้วส่งใหม่', btn: 'เปิดเพื่อแก้ไขและส่งใหม่', icon: 'upload', pri: true }
    : d.status === 'review' ? { tone: 'wait', label: 'สถานะ', text: 'รอผู้ทบทวนตรวจฉบับร่างและลงนาม', btn: 'เปิดดูฉบับร่าง', pri: false }
    : d.status === 'approve' ? { tone: 'wait', label: 'สถานะ', text: 'รอผู้อนุมัติตรวจฉบับร่างและลงนาม', btn: 'เปิดดูฉบับร่าง', pri: false }
    : { tone: 'wait', label: 'สถานะ', text: `ถูกตีกลับ รอ ${d.preparedName || 'ผู้จัดทำ'} แก้ไขและส่งใหม่`, btn: 'เปิดดูคำขอ', pri: false }

  function onKey(k) { if (k.key === 'Escape' && d) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">คำขอแก้ไขเอกสาร (DCR)</h1>
      <p class="pg-sub pg-flow">ขอแก้เอกสารใหม่: เปิดเอกสาร แล้วกด “ขอแก้ไข” · ส่งฉบับร่าง → ผู้ทบทวน → ผู้อนุมัติ (ลงนาม PIN) → มีผลเป็นฉบับใหม่ · QP/WI ใส่ลายเซ็นในตารางลงนามให้อัตโนมัติ</p>
    </div>
  </div>

  <div class="split {d ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => (tab = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาเลขที่ รหัส/ชื่อเอกสาร ผู้ขอ เหตุผล" aria-label="ค้นหาคำขอแก้ไขเอกสาร" /></label>
        {#if depts.length > 1}
          <select class="lsel" bind:value={dept} aria-label="แผนก">
            <option value="">ทุกแผนก</option>
            {#each depts as dp}<option value={dp}>{dp}</option>{/each}
          </select>
        {/if}
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !rows.length}
        <div class="empty-state !py-12">
          <Icon name="clipboard-check" size={38} stroke={1.5} />
          <p>{needle || dept ? 'ไม่พบคำขอที่ตรงกับคำค้น' : tab === 'wait' ? 'ไม่มีคำขอที่รอคุณ' : 'ไม่มีคำขอในแท็บนี้'}</p>
          <p class="hint">ต้องการแก้เอกสาร? เปิดเอกสารจากทะเบียน แล้วกด “ขอแก้ไข”</p>
        </div>
      {:else}
        <table class="dtable">
          <thead><tr><th>เลขที่</th><th>เอกสาร / เหตุผล</th><th class="c-who">ผู้ขอ</th><th class="c-due">อัปเดต</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each rows as c (c.id)}
              {@const hint = rowHint(c)}
              <tr class:sel={d?.id === c.id} tabindex="0" on:click={() => select(c)} on:keydown={(k) => k.key === 'Enter' && select(c)}>
                <td class="c-ref"><span class="ref">{c.refNo}</span></td>
                <td class="c-title">
                  <span class="t">{c.docCode} {c.docName || ''}</span>
                  <span class="s">{c.fromRev || '—'} → {c.newRev}{c.reason ? ' · ' + c.reason : ''}</span>
                </td>
                <td class="c-who">{c.preparedName || '—'}</td>
                <td class="c-due">{fmtWhen(c.updatedAt)}</td>
                <td class="c-st"><span class="stp {PILL[c.status] || ''}">{DCR_STATUS[c.status] || c.status}</span>{#if hint}<span class="row-hint">{hint}</span>{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    {#if d}
      <aside class="dpanel" aria-label="คำขอ {d.refNo}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{d.refNo} <span class="stp {PILL[d.status] || ''}">{DCR_STATUS[d.status] || d.status}</span></div>
            <h2>{d.docCode} {d.docName || ''}</h2>
            <p>ขอโดย {d.preparedName}{d.preparedPosition ? ` (${d.preparedPosition})` : ''} · {fmtWhen(d.createdAt)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>

        <div class="dp-body">
          {#if d.status !== 'cancelled'}
            <ol class="flow f3">
              {#each STEPS as l, i}
                <li class:done={stepIdx > i} class:cur={stepIdx === i}><span class="fn">{#if stepIdx > i}<Icon name="check" size={13} />{:else}{i + 1}{/if}</span>{l}</li>
              {/each}
            </ol>
          {/if}

          <div class="nextbox t-{next.tone}">
            <div class="nb-l">{next.label}</div>
            <div class="nb-t">{next.text}</div>
            {#if d.status === 'returned' && lastReturn}<div class="nb-warn">ความเห็นผู้ตีกลับ ({lastReturn.actorName}): {lastReturn.comment || '—'}</div>{/if}
            <button class={next.pri ? 'btn-pri' : 'btn-sec'} on:click={() => openInDoc(d)}><Icon name={next.icon || 'external-link'} size={15} /> {next.btn}</button>
          </div>

          <details class="dsec" open>
            <summary>รายละเอียดคำขอ</summary>
            <dl class="kv">
              <dt>เอกสาร</dt><dd><b>{d.docCode}</b> {d.docName || ''}{#if d.deptName}<span class="mut">{' · ' + d.deptName}</span>{/if}</dd>
              <dt>ฉบับ</dt><dd>{d.fromRev || '—'} → <b>{d.newRev}</b></dd>
              <dt>เหตุผล</dt><dd>{d.reason || '—'}</dd>
              {#if d.note}<dt>สิ่งที่แก้</dt><dd class="pre">{d.note}</dd>{/if}
              <dt>ผู้ขอ</dt><dd>{d.preparedName}{d.preparedPosition ? ` · ${d.preparedPosition}` : ''}</dd>
              {#if d.filename}<dt>ไฟล์ฉบับร่าง</dt><dd class="brk">{d.filename}{#if d.size}<span class="mut">{' · ' + fmtSize(d.size)}</span>{/if}</dd>{/if}
              <dt>อัปเดตล่าสุด</dt><dd>{fmtWhen(d.updatedAt)}</dd>
            </dl>
          </details>

          <details class="dsec">
            <summary>ประวัติการลงนาม{steps.length ? ` (${steps.length})` : ''}</summary>
            {#if stepsLoading}
              <div class="loadwrap !py-4"><span class="spin"></span></div>
            {:else if stepsErr}
              <div class="merr">{stepsErr}</div>
            {:else if !steps.length}
              <p class="dtext mut">ยังไม่มีประวัติ</p>
            {:else}
              <ul class="hist">
                {#each steps as s}<li><span class="h-when">{fmtWhen(s.at)}</span><span><b>{s.actorName}</b> {dcrStepLabel(s)}{s.comment ? ' · ' + s.comment : ''}</span></li>{/each}
              </ul>
            {/if}
          </details>

          {#if d.can?.cancel}<button class="link-danger" on:click={() => openInDoc(d)}>ต้องการยกเลิกคำขอนี้? เปิดในหน้าเอกสาร</button>{/if}
        </div>
      </aside>
    {/if}
  </div>
</div>
{#if d}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  .flow.f3 { grid-template-columns: repeat(4, 1fr); }
  .row-hint { display: block; margin-top: 4px; font-size: 11.5px; color: var(--brand); font-weight: 500; }
  .empty-state .hint { font-size: 13px; color: var(--faint); }
  .kv { display: grid; grid-template-columns: 96px minmax(0, 1fr); gap: 8px 12px; margin: 0; font-size: 14px; }
  .kv dt { color: var(--mut); font-size: 13px; }
  .kv dd { margin: 0; color: var(--ink); line-height: 1.5; min-width: 0; }
  .kv .pre { white-space: pre-wrap; }
  .kv .brk { overflow-wrap: anywhere; }
  .mut { color: var(--mut); }
  @media (max-width: 760px) { .row-hint { text-align: right; } }
</style>
