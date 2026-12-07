<script>
  // การรับทราบเอกสาร (ISO 9001:2015 ข้อ 7.5.3 / 7.3): ตาราง + แท็บ + แผงรายละเอียดด้านขวา
  //   พนักงาน: แท็บ "ต้องรับทราบ" → ปุ่ม "อ่านและรับทราบ" เปิดเอกสาร (อ่านแล้วลงนามด้วย PIN ในหน้าเอกสาร)
  //   ผู้อนุมัติ/ผู้ดูแล: แท็บ "ภาพรวม" ความคืบหน้าต่อเอกสาร → แผงขวาแสดงใครยังไม่รับทราบ + รายชื่อแจกจ่าย · ส่งคำขอทีละหลายฉบับ
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME, typesOf } from './lib/const.js'
  import { fmtWhen, fmtDate } from './lib/changeNote.js'
  import Icon from './Icon.svelte'

  export let me = null
  export let docs = []
  export let refresh = 0
  const dispatch = createEventDispatcher()

  const ROLE_LABEL = { admin: 'ผู้ดูแลระบบ', approver: 'ผู้อนุมัติ', editor: 'ผู้จัดทำ', staff: 'พนักงาน', viewer: 'ผู้ดู' }
  const STEPS = ['ได้รับคำขอ', 'เปิดอ่าน', 'ลงนามรับทราบ']

  let mine = [], ov = null, loading = true, err = '', msg = ''
  let tab = 'pending', q = '', docF = 'pending'
  let sel = null // คำขอของฉันที่เปิดดู
  let selDoc = null, docInfo = null, docBusy = false, docMsg = '', docErr = ''
  let creating = false, bulkType = '', bulkDept = '', bulkErr = '', busy = false

  $: approver = ['approver', 'admin'].includes(me?.role)

  async function load() {
    err = ''
    try {
      mine = await api.acksMine()
      if (approver) ov = await api.acksOverview()
    } catch (e) { err = 'โหลดไม่สำเร็จ: ' + e.message }
    loading = false
    if (sel) sel = mine.find((a) => a.id === sel.id) || null
  }
  onMount(load)
  $: if (refresh) load()

  const stOf = (a) => (a.status === 'pending' ? (a.overdue ? 'overdue' : 'open') : a.status)
  const ST_LABEL = { open: 'รอรับทราบ', overdue: 'เลยกำหนด', acknowledged: 'รับทราบแล้ว', superseded: 'มีฉบับใหม่แทน' }

  // ---- แท็บ ----
  $: pending = mine.filter((a) => a.status === 'pending').sort((a, b) => Number(b.overdue) - Number(a.overdue) || (a.dueDate || '9').localeCompare(b.dueDate || '9'))
  $: done = mine.filter((a) => a.status !== 'pending')
  $: docsPending = ov ? ov.docs.filter((d) => d.acknowledged < d.total).length : 0
  $: TABS = [['pending', 'ต้องรับทราบ', pending.length], ['done', 'รับทราบแล้ว', done.length], ...(approver ? [['ov', 'ภาพรวมทั้งบริษัท', docsPending]] : [])]
  $: needle = q.trim().toLowerCase()
  const hit = (...xs) => !needle || xs.some((s) => (s || '').toLowerCase().includes(needle))
  $: myRows = (tab === 'done' ? done : pending).filter((a) => hit(a.docCode, a.docName, a.requestedBy))

  // ---- ภาพรวม ----
  $: byDoc = ov ? ov.acks.reduce((m, a) => ((m[a.docCode] ||= []).push(a), m), {}) : {}
  const DOC_F = [['pending', 'ยังมีคนไม่รับทราบ'], ['overdue', 'มีคนเลยกำหนด'], ['complete', 'รับทราบครบแล้ว'], ['', 'ทุกเอกสาร']]
  $: docRows = !ov ? [] : ov.docs
    .filter((d) => docF === 'pending' ? d.acknowledged < d.total : docF === 'overdue' ? d.overdue > 0 : docF === 'complete' ? d.acknowledged >= d.total : true)
    .filter((d) => !needle || hit(d.docCode, d.docName) || (byDoc[d.docCode] || []).some((a) => a.status === 'pending' && hit(a.empName, a.empCode)))
    .slice().sort((a, b) => b.overdue - a.overdue || a.rate - b.rate || a.docCode.localeCompare(b.docCode))

  // ---- แผงขวา: คำขอของฉัน ----
  function openMine(a) { closePanel(); sel = a }
  function readAndAck(a) { dispatch('open', a.docCode) }
  $: stepIdx = !sel ? -1 : sel.status === 'acknowledged' ? 3 : sel.openedAt ? 2 : 1

  // ---- แผงขวา: เอกสารหนึ่งฉบับ (ภาพรวม) ----
  async function openDoc(d) {
    closePanel(); selDoc = d; docInfo = null; docMsg = ''; docErr = ''
    try {
      const r = await api.docAcks(d.docCode)
      if (r.error) throw new Error(r.error)
      if (selDoc?.docCode === d.docCode) docInfo = r
    } catch (x) { docErr = 'โหลดรายชื่อแจกจ่ายไม่สำเร็จ: ' + x.message }
  }
  $: dAcks = selDoc ? byDoc[selDoc.docCode] || [] : []
  $: dPending = dAcks.filter((a) => a.status === 'pending').sort((a, b) => Number(b.overdue) - Number(a.overdue) || (a.dept || '').localeCompare(b.dept || ''))
  $: dDone = dAcks.filter((a) => a.status === 'acknowledged')
  $: requested = new Set(dAcks.map((a) => a.empCode))
  $: notAsked = docInfo && docInfo.currentVersion === selDoc?.version ? docInfo.people.filter((p) => !requested.has(p.code)) : []
  const targetLabel = (t) => t.type === 'all' ? 'ทุกคน' : t.type === 'dept' ? 'แผนก ' + (DEPTNAME[t.value] || t.value) : t.type === 'role' ? 'บทบาท ' + (ROLE_LABEL[t.value] || t.value) : t.type === 'position' ? 'ตำแหน่ง ' + t.value : 'พนักงาน ' + t.value

  async function requestDoc() {
    docBusy = true; docErr = ''; docMsg = ''
    const r = await api.docAckRequest(selDoc.docCode)
    docBusy = false
    if (!r.ok) { docErr = r.body.error || 'ส่งไม่สำเร็จ'; return }
    docInfo = r.body
    docMsg = 'ส่งคำขอรับทราบให้คนที่ยังไม่ได้รับแล้ว'
    const code = selDoc.docCode
    await load()
    selDoc = ov?.docs.find((x) => x.docCode === code) || selDoc
  }
  async function copyPending() {
    const txt = `ขอให้เปิดอ่านและกดรับทราบเอกสาร ${selDoc.docCode} ${selDoc.docName} (${selDoc.rev}) ในระบบ ISO\n` +
      dPending.map((a) => `- ${a.empName} (${DEPTNAME[a.dept] || a.dept || '—'})${a.overdue ? ' · เลยกำหนด' : ''}`).join('\n')
    try { await navigator.clipboard.writeText(txt); docMsg = `คัดลอกรายชื่อ ${dPending.length} คนแล้ว นำไปวางในไลน์/อีเมลเพื่อเตือนได้` } catch { docErr = 'คัดลอกไม่สำเร็จ' }
  }

  // ---- ส่งคำขอทีละหลายฉบับ ----
  $: bulkCodes = docs.filter((d) => d.docStatus !== 'obsolete' && !d.missing && (!bulkType || d.type === bulkType) && (!bulkDept || d.dept === bulkDept)).map((d) => d.code)
  function openBulk() { closePanel(); bulkType = ''; bulkDept = ''; bulkErr = ''; creating = true }
  async function bulk() {
    if (!bulkCodes.length) { bulkErr = 'ไม่มีเอกสารที่ตรงกับประเภท/แผนกนี้ เลือกใหม่อีกครั้ง'; return }
    busy = true; bulkErr = ''
    const r = await api.acksBulk(bulkCodes)
    busy = false
    if (!r.ok) { bulkErr = r.body.error || 'ส่งไม่สำเร็จ'; return }
    creating = false
    msg = `ส่งคำขอรับทราบ ${r.body.docs} ฉบับ รวม ${r.body.requests} คำขอ (คนที่ได้รับฉบับนั้นแล้วไม่ถูกส่งซ้ำ)`
    tab = 'ov'
    load()
  }

  function exportCsv() {
    const cell = (v) => { let x = String(v ?? ''); if (/^[\s]*[=+\-@\t\r]/.test(x)) x = "'" + x; return '"' + x.replace(/"/g, '""') + '"' }
    const rows = [['เอกสาร', 'ชื่อเอกสาร', 'ฉบับ', 'พนักงาน', 'รหัส', 'แผนก', 'สถานะ', 'ครบกำหนด', 'เปิดอ่าน', 'รับทราบ'],
      ...ov.acks.map((a) => [a.docCode, a.docName, a.rev, a.empName, a.empCode, a.dept, a.overdue ? 'เลยกำหนด' : a.status === 'acknowledged' ? 'รับทราบแล้ว' : 'รอรับทราบ', a.dueDate, a.openedAt ? fmtWhen(a.openedAt) : '', a.ackedAt ? fmtWhen(a.ackedAt) : ''])]
    const url = URL.createObjectURL(new Blob(['﻿' + rows.map((r) => r.map(cell).join(',')).join('\r\n')], { type: 'text/csv;charset=utf-8' }))
    const el = document.createElement('a'); el.href = url; el.download = 'document-acknowledgement.csv'; el.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }

  function setTab(k) { tab = k; closePanel() }
  function closePanel() { sel = null; selDoc = null; docInfo = null; creating = false }
  $: panel = !!(sel || selDoc || creating)
  function onKey(k) { if (k.key === 'Escape' && panel) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">รับทราบเอกสาร</h1>
      <p class="pg-sub pg-flow">เอกสารออกฉบับใหม่ → เปิดอ่าน → ลงนาม “อ่านและเข้าใจแล้ว” ด้วย PIN (เก็บเป็นหลักฐานในประวัติการอบรม)</p>
    </div>
    {#if approver}<div class="pg-act"><button class="btn-pri" on:click={openBulk}><Icon name="send" size={16} /> ส่งให้รับทราบ</button></div>{/if}
  </div>

  {#if approver && tab === 'ov' && ov}
    <div class="kcards">
      <button class="kcard" disabled><span class="kc-ic"><Icon name="circle-check" size={20} /></span><b>{ov.summary.rate ?? 0}%</b><span>อัตรารับทราบ ({ov.summary.acknowledged}/{ov.summary.total})</span></button>
      <button class="kcard k-amber {docF === 'pending' ? 'on' : ''}" on:click={() => (docF = 'pending')}><span class="kc-ic"><Icon name="clock" size={20} /></span><b>{ov.summary.pending}</b><span>คำขอที่ยังไม่รับทราบ</span></button>
      <button class="kcard k-red {docF === 'overdue' ? 'on' : ''}" on:click={() => (docF = 'overdue')}><span class="kc-ic"><Icon name="alert-triangle" size={20} /></span><b>{ov.summary.overdue}</b><span>เลยกำหนด · {ov.summary.overdueDocs.length} เอกสาร</span></button>
      <button class="kcard {docF === '' ? 'on' : ''}" on:click={() => (docF = '')}><span class="kc-ic"><Icon name="files" size={20} /></span><b>{ov.docs.length}</b><span>เอกสารที่ส่งให้รับทราบ (จาก {docs.length})</span></button>
    </div>
  {/if}

  <div class="split {panel ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label, n]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} on:click={() => setTab(k)}>{label} <span class="lt-n">{n}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder={tab === 'ov' ? 'ค้นหารหัส ชื่อเอกสาร หรือชื่อพนักงานที่ค้าง' : 'ค้นหารหัสหรือชื่อเอกสาร'} aria-label="ค้นหา" /></label>
        {#if tab === 'ov'}
          <select class="lsel" bind:value={docF} aria-label="สถานะเอกสาร">{#each DOC_F as [k, l]}<option value={k}>{l}</option>{/each}</select>
          <button class="btn-sec csv" on:click={exportCsv} disabled={!ov?.acks.length} title="ดาวน์โหลดรายการทั้งหมดเป็น CSV"><Icon name="download" size={15} /> CSV</button>
        {/if}
      </div>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if msg}<div class="save-ok m-4">{msg}</div>{/if}

      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if tab !== 'ov'}
        {#if !myRows.length}
          <div class="empty-state !py-12"><Icon name="circle-check" size={38} stroke={1.5} /><p>{needle ? 'ไม่พบเอกสารที่ตรงกับคำค้น' : tab === 'pending' ? 'ไม่มีเอกสารที่ต้องรับทราบ' : 'ยังไม่มีประวัติการรับทราบ'}</p></div>
        {:else}
          <table class="dtable">
            <thead><tr><th>เอกสาร</th><th>ชื่อเอกสาร</th><th class="c-who">{tab === 'pending' ? 'ส่งโดย' : 'รับทราบเมื่อ'}</th><th class="c-due">ครบกำหนด</th><th>สถานะ</th>{#if tab === 'pending'}<th></th>{/if}</tr></thead>
            <tbody>
              {#each myRows as a (a.id)}
                {@const st = stOf(a)}
                <tr class:sel={sel?.id === a.id} tabindex="0" on:click={() => openMine(a)} on:keydown={(k) => k.key === 'Enter' && openMine(a)}>
                  <td class="c-ref"><span class="ref">{a.docCode}</span> <span class="rev">{a.rev}</span></td>
                  <td class="c-title"><span class="t">{a.docName}</span>{#if a.status === 'pending' && a.openedAt}<span class="s">เปิดอ่านแล้ว · เหลือลงนาม</span>{/if}</td>
                  <td class="c-who">{tab === 'pending' ? a.requestedBy || '—' : a.ackedAt ? fmtWhen(a.ackedAt) : '—'}</td>
                  <td class="c-due {st === 'overdue' ? 'late' : ''}">{a.dueDate ? fmtDate(a.dueDate) : '—'}</td>
                  <td class="c-st"><span class="stp s-{st}">{ST_LABEL[st]}</span></td>
                  {#if tab === 'pending'}<td class="c-act"><button class="btn-pri sm" on:click|stopPropagation={() => readAndAck(a)}><Icon name="book-open" size={15} /> อ่านและรับทราบ</button></td>{/if}
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {:else if !ov?.docs.length}
        <div class="empty-state !py-12"><Icon name="clipboard-check" size={38} stroke={1.5} /><p>ยังไม่เคยส่งคำขอรับทราบ — กด “ส่งให้รับทราบ” ด้านบนเพื่อเริ่ม</p></div>
      {:else if !docRows.length}
        <div class="empty-state !py-12"><Icon name="circle-check" size={38} stroke={1.5} /><p>{needle ? 'ไม่พบเอกสารหรือพนักงานที่ตรงกับคำค้น' : 'ไม่มีเอกสารในกลุ่มนี้'}</p></div>
      {:else}
        <table class="dtable">
          <thead><tr><th>เอกสาร</th><th>ชื่อเอกสาร</th><th class="c-who">รับทราบ</th><th class="c-due">เลยกำหนด</th><th>ความคืบหน้า</th></tr></thead>
          <tbody>
            {#each docRows as d (d.docCode)}
              <tr class:sel={selDoc?.docCode === d.docCode} tabindex="0" on:click={() => openDoc(d)} on:keydown={(k) => k.key === 'Enter' && openDoc(d)}>
                <td class="c-ref"><span class="ref">{d.docCode}</span> <span class="rev">{d.rev}</span></td>
                <td class="c-title"><span class="t">{d.docName}</span>{#if d.total - d.acknowledged}<span class="s">ยังไม่รับทราบ {d.total - d.acknowledged} คน</span>{/if}</td>
                <td class="c-who">{d.acknowledged}/{d.total} คน</td>
                <td class="c-due {d.overdue ? 'late' : ''}">{d.overdue ? d.overdue + ' คน' : '—'}</td>
                <td class="c-st"><span class="pbar"><span class="prog"><span class="prog-fill" style="width:{d.rate}%"></span></span><b>{d.rate}%</b></span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    {#if creating}
      <aside class="dpanel" aria-label="ส่งให้รับทราบ">
        <header class="dp-h">
          <div class="min-w-0 flex-1"><h2>ส่งให้รับทราบฉบับปัจจุบัน</h2><p>ส่งตามรายชื่อแจกจ่ายของแต่ละเอกสาร · ครบกำหนด 14 วัน</p></div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="fgrid">
            <label class="fld"><span class="fl">ประเภทเอกสาร</span><select bind:value={bulkType} on:change={() => (bulkErr = '')}><option value="">ทุกประเภท</option>{#each typesOf(docs) as t}<option value={t}>{t}</option>{/each}</select></label>
            <label class="fld"><span class="fl">แผนกเจ้าของ</span><select bind:value={bulkDept} on:change={() => (bulkErr = '')}><option value="">ทุกแผนก</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
          </div>
          <div class="nextbox t-act">
            <div class="nb-l">จะส่ง</div>
            <div class="nb-t"><b>{bulkCodes.length}</b> ฉบับ{#if bulkCodes.length} — {bulkCodes.slice(0, 8).join(', ')}{bulkCodes.length > 8 ? ` และอีก ${bulkCodes.length - 8} ฉบับ` : ''}{/if}</div>
            {#if bulkErr}<span class="ferr">{bulkErr}</span>{/if}
          </div>
          <p class="fh">คนที่มีคำขอฉบับนั้นอยู่แล้วจะไม่ถูกส่งซ้ำ · เอกสารที่ยกเลิกใช้ไม่ถูกส่ง · ใช้ตอนเริ่มใช้ระบบหรือมีพนักงานใหม่ (ปกติระบบส่งให้เองเมื่อคำขอแก้ไขมีผล)</p>
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={busy} on:click={bulk}>{busy ? 'กำลังส่ง…' : `ส่งให้รับทราบ ${bulkCodes.length} ฉบับ`}</button>
        </footer>
      </aside>
    {:else if sel}
      {@const st = stOf(sel)}
      <aside class="dpanel" aria-label="รายละเอียด {sel.docCode}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{sel.docCode} · {sel.rev} <span class="stp s-{st}">{ST_LABEL[st]}</span></div>
            <h2>{sel.docName}</h2>
            <p>ส่งโดย {sel.requestedBy || '—'} · {fmtWhen(sel.requestedAt)}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          {#if sel.status !== 'superseded'}
            <ol class="flow">
              {#each STEPS as l, i}
                <li class:done={stepIdx > i} class:cur={stepIdx === i}><span class="fn">{#if stepIdx > i}<Icon name="check" size={13} />{:else}{i + 1}{/if}</span>{l}</li>
              {/each}
            </ol>
          {/if}
          {#if sel.status === 'pending'}
            <div class="nextbox t-act">
              <div class="nb-l">ขั้นถัดไปของคุณ</div>
              <div class="nb-t">{sel.openedAt ? 'เปิดอ่านแล้ว เหลือกด “อ่านและเข้าใจแล้ว” ในหน้าเอกสาร แล้วใส่ PIN เพื่อลงนาม' : 'เปิดอ่านเอกสารฉบับนี้ให้จบ แล้วกด “อ่านและเข้าใจแล้ว” ในหน้าเอกสาร ใส่ PIN เพื่อลงนาม'}</div>
              {#if sel.overdue}<div class="nb-warn">เลยกำหนดรับทราบแล้ว ({fmtDate(sel.dueDate)})</div>{/if}
              <button class="btn-pri" on:click={() => readAndAck(sel)}><Icon name="book-open" size={15} /> อ่านและรับทราบ</button>
            </div>
          {:else if sel.status === 'acknowledged'}
            <div class="nextbox t-ok"><div class="nb-l">เสร็จสิ้น</div><div class="nb-t">รับทราบแล้ว เมื่อ {fmtWhen(sel.ackedAt)} · บันทึกในประวัติการอบรมของคุณแล้ว</div></div>
          {:else}
            <div class="nextbox"><div class="nb-l">สถานะ</div><div class="nb-t">ไม่ต้องรับทราบฉบับนี้แล้ว เพราะมีฉบับใหม่หรือเอกสารถูกยกเลิกใช้</div></div>
          {/if}
          <details class="dsec" open>
            <summary>รายละเอียดคำขอ</summary>
            <dl class="kv">
              <dt>ฉบับ</dt><dd>{sel.rev || '—'} (เวอร์ชัน {sel.version})</dd>
              <dt>ครบกำหนด</dt><dd class:late={sel.overdue}>{sel.dueDate ? fmtDate(sel.dueDate) : '—'}</dd>
              <dt>เปิดอ่านเมื่อ</dt><dd>{sel.openedAt ? fmtWhen(sel.openedAt) : 'ยังไม่เปิด'}</dd>
              <dt>รับทราบเมื่อ</dt><dd>{sel.ackedAt ? fmtWhen(sel.ackedAt) : '—'}</dd>
              {#if sel.comment}<dt>ความเห็น</dt><dd>{sel.comment}</dd>{/if}
              {#if sel.sha256}<dt>รหัสไฟล์ (SHA-256)</dt><dd class="hash">{sel.sha256.slice(0, 16)}…</dd>{/if}
            </dl>
          </details>
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={() => readAndAck(sel)}><Icon name="external-link" size={15} /> เปิดเอกสาร</button>
        </footer>
      </aside>
    {:else if selDoc}
      {@const late = dPending.filter((a) => a.overdue).length}
      <aside class="dpanel" aria-label="การรับทราบ {selDoc.docCode}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{selDoc.docCode} · {selDoc.rev} <span class="stp {selDoc.acknowledged >= selDoc.total ? 's-closed' : late ? 's-overdue' : 's-open'}">{selDoc.acknowledged >= selDoc.total ? 'รับทราบครบ' : late ? 'มีคนเลยกำหนด' : 'กำลังรับทราบ'}</span></div>
            <h2>{selDoc.docName}</h2>
            <p>ส่งให้ {selDoc.total} คน · รับทราบแล้ว {selDoc.acknowledged} คน</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="pbar big"><span class="prog"><span class="prog-fill" style="width:{selDoc.rate}%"></span></span><b>{selDoc.rate}%</b></div>
          {#if docMsg}<div class="save-ok">{docMsg}</div>{/if}
          {#if dPending.length || notAsked.length}
            <div class="nextbox t-act">
              <div class="nb-l">สิ่งที่ทำได้</div>
              <div class="nb-t">{[dPending.length ? `ยังไม่รับทราบ ${dPending.length} คน${late ? ` (เลยกำหนด ${late} คน)` : ''}` : '', notAsked.length ? `มี ${notAsked.length} คนในรายชื่อแจกจ่ายที่ยังไม่ได้รับคำขอ` : ''].filter(Boolean).join(' · ')}</div>
              <div class="flex gap-2 flex-wrap">
                {#if notAsked.length}<button class="btn-pri" disabled={docBusy} on:click={requestDoc}><Icon name="send" size={15} /> {docBusy ? 'กำลังส่ง…' : `ส่งคำขอให้ ${notAsked.length} คน`}</button>{/if}
                {#if dPending.length}<button class="btn-sec" on:click={copyPending}><Icon name="note" size={15} /> คัดลอกรายชื่อไปเตือน</button>{/if}
              </div>
            </div>
          {:else}
            <div class="nextbox t-ok"><div class="nb-l">เสร็จสิ้น</div><div class="nb-t">ทุกคนในรายชื่อรับทราบฉบับนี้แล้ว</div></div>
          {/if}
          {#if docErr}<div class="merr">{docErr}</div>{/if}

          <details class="dsec" open>
            <summary>ยังไม่รับทราบ ({dPending.length})</summary>
            {#if dPending.length}
              <ul class="plist">
                {#each dPending as a (a.id)}
                  <li><span class="pn"><b>{a.empName}</b><span>{a.empCode} · {DEPTNAME[a.dept] || a.dept || '—'}</span></span>
                    <span class="pr">{#if a.overdue}<span class="stp s-overdue">เลยกำหนด</span>{:else if a.openedAt}<span class="stp s-in_progress">เปิดอ่านแล้ว</span>{:else}<span class="stp">ยังไม่เปิด</span>{/if}<span class="pd">ครบ {a.dueDate ? fmtDate(a.dueDate) : '—'}</span></span></li>
                {/each}
              </ul>
            {:else}<p class="fh">ไม่มี</p>{/if}
          </details>

          <details class="dsec" open={!dPending.length}>
            <summary>รับทราบแล้ว ({dDone.length})</summary>
            {#if dDone.length}
              <ul class="plist">
                {#each dDone as a (a.id)}
                  <li><span class="pn"><b>{a.empName}</b><span>{a.empCode} · {DEPTNAME[a.dept] || a.dept || '—'}</span></span><span class="pr"><span class="pd">{fmtWhen(a.ackedAt)}</span></span></li>
                {/each}
              </ul>
            {:else}<p class="fh">ยังไม่มี</p>{/if}
          </details>

          <details class="dsec">
            <summary>รายชื่อแจกจ่าย</summary>
            {#if !docInfo && !docErr}
              <div class="loadwrap !py-4"><span class="spin"></span></div>
            {:else if docInfo}
              <div class="chips">{#each docInfo.targets as t}<span class="chip">{targetLabel(t)}</span>{:else}<span class="fh">ยังไม่กำหนด</span>{/each}</div>
              <p class="fh">{docInfo.isDefault ? 'ใช้ค่าเริ่มต้น (แผนกเจ้าของเอกสาร · คู่มือคุณภาพ = ทุกคน)' : 'กำหนดเองโดยผู้อนุมัติ'} · รวม {docInfo.people.length} คนที่ใช้งานอยู่ · ฉบับปัจจุบัน {docInfo.currentRev || '—'}</p>
              {#if notAsked.length}<p class="fh">ยังไม่ได้รับคำขอ: {notAsked.slice(0, 12).map((p) => p.name).join(', ')}{notAsked.length > 12 ? ` และอีก ${notAsked.length - 12} คน` : ''}</p>{/if}
              <p class="fh">แก้รายชื่อแจกจ่ายได้ที่หน้าเอกสาร (กด “เปิดเอกสาร” ด้านล่าง)</p>
            {/if}
          </details>
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={() => dispatch('open', selDoc.docCode)}><Icon name="external-link" size={15} /> เปิดเอกสาร</button>
        </footer>
      </aside>
    {/if}
  </div>
</div>
{#if panel}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  .kcards { margin-bottom: 0; }
  .rev { font-size: 12.5px; color: var(--mut); white-space: nowrap; }
  .csv { height: 38px; display: inline-flex; align-items: center; gap: 6px; }
  .btn-pri.sm { padding: 6px 12px; font-size: 13.5px; white-space: nowrap; display: inline-flex; align-items: center; gap: 6px; }
  .c-act { text-align: right; vertical-align: middle; }
  .pbar { display: inline-flex; align-items: center; gap: 8px; min-width: 120px; }
  .pbar .prog { flex: 1; min-width: 70px; display: block; }
  .pbar b { font-size: 13px; font-weight: 600; color: var(--ink); min-width: 36px; text-align: right; }
  .pbar.big { display: flex; width: 100%; }
  .pbar.big .prog { height: 10px; }
  .kv { display: grid; grid-template-columns: max-content 1fr; gap: 6px 14px; margin: 0; font-size: 14px; }
  .kv dt { color: var(--mut); }
  .kv dd { margin: 0; color: var(--ink); min-width: 0; overflow-wrap: anywhere; }
  .kv dd.late { color: var(--danger); font-weight: 600; }
  .hash { font-family: ui-monospace, monospace; font-size: 12.5px; }
  .plist { list-style: none; margin: 0; padding: 0; }
  .plist li { display: flex; align-items: center; gap: 10px; padding: 9px 0; border-top: 1px solid var(--line); }
  .plist li:first-child { border-top: 0; }
  .pn { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .pn b { font-weight: 500; font-size: 14px; color: var(--ink); }
  .pn span { font-size: 12.5px; color: var(--mut); }
  .pr { display: flex; flex-direction: column; align-items: flex-end; gap: 2px; }
  .pd { font-size: 12px; color: var(--mut); white-space: nowrap; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 8px; }
  .chip { padding: 3px 10px; border-radius: 999px; background: var(--brand-light); color: var(--brand); font-size: 13px; }
  .stp.s-acknowledged { background: #E5F5EC; color: var(--ok); }
  .stp.s-superseded { background: var(--canvas); color: var(--faint); }
  @media (max-width: 760px) {
    .c-act { grid-column: 1 / 3; text-align: left; margin-top: 6px; }
    .c-act .btn-pri.sm { width: 100%; justify-content: center; padding: 10px 12px; }
    .csv { flex: 0 0 auto; }
  }
</style>
