<script>
  // ควบคุมฉบับ / สำเนาเอกสาร (ISO 9001:2015 ข้อ 7.5.3.2 c–d)
  //   ตารางเดียว + แท็บตามสถานะ + แผงขวาบอก "ขั้นถัดไป" อย่างเดียว
  //   ผู้ควบคุมเอกสาร: สำเนาฉบับเก่าที่ต้องเรียกคืน · สำเนาที่ใช้งาน · ทะเบียนสำเนาทั้งหมด (CSV) · ตรวจเลขฉบับในไฟล์/แบบฟอร์มออนไลน์
  //   ทุกคน: สำเนาที่ตนถือ (ไฟล์ที่ดาวน์โหลด/สำเนาพิมพ์) และบันทึกคืน/ทำลาย
  import { onMount, createEventDispatcher } from 'svelte'
  import { api, copyPdfUrl } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import { COPY_KIND, COPY_STATUS } from './lib/copies.js'
  import CopyCloseDialog from './CopyCloseDialog.svelte'
  import Icon from './Icon.svelte'

  export let me = null
  export let refresh = 0
  const dispatch = createEventDispatcher()

  $: approver = ['approver', 'admin'].includes(me?.role)
  const ISSUE_KIND = {
    rev: 'เลขฉบับในไฟล์', sheetname: 'ชื่อชีต', filename: 'ชื่อไฟล์', ref: 'อ้างถึงเอกสาร', norev: 'ไม่ระบุเลขฉบับ',
    unreadable: 'อ่านไฟล์ไม่ได้', eform: 'แบบฟอร์มออนไลน์', 'eform-draft': 'ร่างแบบฟอร์ม',
  }
  const LEVEL = { bad: ['ไม่ตรงทะเบียน', 's-overdue'], warn: ['ควรแก้ไข', 's-in_progress'], info: ['ข้อสังเกต', 's-open'] }
  const CLOSED = ['returned', 'destroyed', 'lost']
  const SHOW_MAX = 500

  let rep = null, all = [], mine = [], err = '', loading = true
  let tab = '', q = '', kind = '', level = ''
  let selKey = null // 'c:<id>' สำเนา | 'i:<index>' ประเด็นเลขฉบับ
  let closing = null, msg = ''

  async function load() {
    loading = true; err = ''
    try {
      const jobs = [api.copies({ mine: '1' }).then((r) => (mine = Array.isArray(r) ? r : []))]
      if (approver) jobs.push(api.revControl().then((r) => (rep = r)), api.copies().then((r) => (all = Array.isArray(r) ? r : [])))
      await Promise.all(jobs)
    } catch (x) { err = 'โหลดไม่สำเร็จ: ' + x.message }
    loading = false
  }
  onMount(load)
  let seenRefresh = refresh
  $: if (refresh !== seenRefresh) { seenRefresh = refresh; load() }

  $: sm = rep?.summary || {}
  // สำเนาที่ต้องเรียกคืนจากรายงานมีฉบับปัจจุบัน/จำนวนวันเพิ่มมา → ใช้ข้อมูลนั้นแทนในทะเบียน
  $: recallById = Object.fromEntries((rep?.recall || []).map((c) => [c.id, c]))
  $: copies = approver ? all.map((c) => recallById[c.id] || c) : mine
  $: issues = (rep?.issues || []).map((x, i) => ({ ...x, _i: i }))

  $: TABS = approver
    ? [
      ['recall', 'ต้องเรียกคืน', (c) => c.status === 'recall'],
      ['active', 'ใช้งานอยู่', (c) => c.status === 'active'],
      ['closed', 'ปิดแล้ว', (c) => CLOSED.includes(c.status)],
      ['all', 'ทั้งหมด', () => true],
      ['mine', 'ที่ฉันถือ', (c) => c.holderCode && c.holderCode === me?.empCode],
      ['check', 'ตรวจเลขฉบับ', null],
    ]
    : [
      ['open', 'ที่ฉันถืออยู่', (c) => ['active', 'recall'].includes(c.status)],
      ['closed', 'คืน/ทำลายแล้ว', (c) => CLOSED.includes(c.status)],
    ]
  $: if (!TABS.some(([k]) => k === tab)) tab = TABS[0][0]
  $: isCheck = tab === 'check'

  $: needle = q.trim().toLowerCase()
  $: cBase = copies.filter((c) => (!kind || c.kind === kind)
    && (!needle || `${c.copyNo} ${c.docCode} ${c.docName} ${c.holderName} ${c.location}`.toLowerCase().includes(needle)))
  $: iBase = issues.filter((i) => (!level || i.level === level) && (!needle || `${i.docCode} ${i.docName} ${i.detail}`.toLowerCase().includes(needle)))
  $: counts = Object.fromEntries(TABS.map(([k, , fn]) => [k, fn ? cBase.filter(fn).length : issues.filter((i) => i.level !== 'info').length]))
  $: tabFn = (TABS.find(([k]) => k === tab) || TABS[0])[2]
  const LORD = { bad: 0, warn: 1, info: 2 }
  $: cRows = isCheck ? [] : cBase.filter(tabFn).slice().sort((a, b) =>
    tab === 'recall' ? Number(!!b.overdue) - Number(!!a.overdue) || (a.recallAt || '').localeCompare(b.recallAt || '')
      : Number(b.status === 'recall') - Number(a.status === 'recall') || b.id - a.id)
  $: iRows = isCheck ? iBase.slice().sort((a, b) => LORD[a.level] - LORD[b.level] || (a.docCode || '').localeCompare(b.docCode || '', 'en', { numeric: true })) : []
  $: shownRows = cRows.slice(0, SHOW_MAX)

  function setTab(k) { tab = k; selKey = null; kind = ''; level = k === 'check' ? 'bad' : '' }

  // ---- สถานะ ----
  function stOf(c) {
    if (c.status === 'recall') return { k: c.overdue ? 'overdue' : 'verify', l: c.overdue ? 'เลยกำหนดเรียกคืน' : 'ต้องเรียกคืน' }
    if (c.status === 'active') return { k: 'closed', l: 'ใช้งาน' }
    if (c.status === 'lost') return { k: 'overdue', l: 'สูญหาย' }
    return { k: 'done', l: COPY_STATUS[c.status] || c.status }
  }
  const mineOf = (c) => c.holderCode && c.holderCode === me?.empCode
  const canClose = (c) => ['active', 'recall'].includes(c.status) && (approver || mineOf(c))
  const canPrint = (c) => c.kind === 'print' && c.status === 'active' && (approver || mineOf(c))

  // ---- แผงขวา ----
  $: selCopy = selKey?.startsWith('c:') ? copies.find((c) => 'c:' + c.id === selKey) || null : null
  $: selIssue = selKey?.startsWith('i:') ? issues[Number(selKey.slice(2))] || null : null
  function openCopy(c) { msg = ''; selKey = 'c:' + c.id }
  function openIssue(i) { msg = ''; selKey = 'i:' + i._i }
  function closePanel() { selKey = null }
  function openDoc(code) { dispatch('open', code) }
  async function onClosed() {
    const c = closing
    closing = null
    msg = `บันทึกปิดสำเนา ${c.copyNo} แล้ว`
    await load()
  }

  $: next = selCopy ? nextOf(selCopy) : null
  function nextOf(c) {
    if (c.status === 'recall') {
      const why = `ฉบับ ${c.rev || '—'} ถูกแทนที่แล้ว${c.currentRev ? ` (ปัจจุบัน ${c.currentRev})` : ''}${c.recallReason ? ' · ' + c.recallReason : ''}`
      if (canClose(c)) return { tone: 'act', label: 'ขั้นถัดไปของคุณ', text: `${why} — ${c.kind === 'file' ? 'ให้ผู้ถือลบไฟล์ในเครื่อง' : 'เก็บสำเนาคืนหรือทำลาย'} แล้วกด “บันทึกเรียกคืน”`, close: 'บันทึกเรียกคืน', warn: c.overdue ? `เลยกำหนดเรียกคืน ${sm.recallDays || 14} วันแล้ว${c.days != null ? ` (ผ่านมา ${c.days} วัน)` : ''}` : '' }
      return { tone: 'wait', label: 'สถานะ', text: `${why} — รอผู้ควบคุมเอกสารบันทึกเรียกคืน` }
    }
    if (c.status === 'active') {
      return { tone: 'ok', label: 'ใช้งานอยู่', text: `ฉบับ ${c.rev || '—'}${c.location ? ' · ' + c.location : ''} — เมื่อออกฉบับใหม่ ระบบจะแจ้งให้เรียกคืนเอง`, close: canClose(c) ? 'ปิดสำเนา' : '', print: canPrint(c) }
    }
    return { tone: 'mut', label: 'ปิดแล้ว', text: `${COPY_STATUS[c.status] || c.status}${c.closedName ? ' · ' + c.closedName : ''}${c.closedAt ? ' · ' + fmtWhen(c.closedAt) : ''}${c.closedNote ? ' — ' + c.closedNote : ''}` }
  }

  function exportCsv() {
    const list = cRows
    const cell = (v) => { let x = String(v ?? ''); if (/^[\s]*[=+\-@\t\r]/.test(x)) x = "'" + x; return '"' + x.replace(/"/g, '""') + '"' }
    const rows = [['เลขสำเนา', 'เอกสาร', 'ชื่อเอกสาร', 'ฉบับ', 'ประเภท', 'ผู้ถือ', 'รหัสผู้ถือ', 'จุดใช้งาน', 'สถานะ', 'ออกเมื่อ', 'ออกโดย', 'เหตุผลเรียกคืน', 'ปิดเมื่อ', 'ปิดโดย', 'หมายเหตุการปิด'],
      ...list.map((c) => [c.copyNo, c.docCode, c.docName, c.rev, COPY_KIND[c.kind], c.holderName, c.holderCode, c.location, COPY_STATUS[c.status],
        fmtWhen(c.issuedAt), c.issuedName, c.recallReason, c.closedAt ? fmtWhen(c.closedAt) : '', c.closedName, c.closedNote])]
    const url = URL.createObjectURL(new Blob(['﻿' + rows.map((r) => r.map(cell).join(',')).join('\r\n')], { type: 'text/csv;charset=utf-8' }))
    const el = document.createElement('a'); el.href = url; el.download = 'document-copies.csv'; el.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }

  function onKey(k) { if (k.key === 'Escape' && !closing && selKey) closePanel() }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ควบคุมฉบับ / สำเนา</h1>
      <p class="pg-sub">{#if approver}ออกฉบับใหม่หรือยกเลิกใช้ → สำเนาฉบับเก่าต้องเรียกคืนภายใน {sm.recallDays || 14} วัน{#if sm.recallOverdue} · <b class="rv-late">เลยกำหนด {sm.recallOverdue} รายการ</b>{/if}{:else}สำเนาเอกสารที่คุณถือ — เมื่อมีฉบับใหม่ ให้คืน/ลบฉบับเก่าแล้วบันทึก{/if}</p>
    </div>
  </div>

  <div class="split {selCopy || selIssue ? 'has-panel' : ''}">
    <section class="bx list-bx">
      <div class="ltabs" role="tablist">
        {#each TABS as [k, label]}
          <button role="tab" aria-selected={tab === k} class:on={tab === k} class:warn={k === 'recall' && counts[k]} on:click={() => setTab(k)}>{label} <span class="lt-n">{counts[k] ?? 0}</span></button>
        {/each}
      </div>
      <div class="ltools">
        <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder={isCheck ? 'ค้นหารหัสหรือชื่อเอกสาร' : 'ค้นหาเลขสำเนา เอกสาร ผู้ถือ จุดใช้งาน'} aria-label="ค้นหา" /></label>
        {#if isCheck}
          <select class="lsel" bind:value={level} aria-label="ระดับ">
            <option value="">ทุกระดับ ({issues.length})</option>
            {#each Object.entries(LEVEL) as [k, [l]]}<option value={k}>{l} ({sm[k] ?? 0})</option>{/each}
          </select>
        {:else}
          <select class="lsel" bind:value={kind} aria-label="ประเภทสำเนา">
            <option value="">ทุกประเภท</option>
            {#each Object.entries(COPY_KIND) as [k, l]}<option value={k}>{l}</option>{/each}
          </select>
          {#if approver}<button class="btn-sec rv-csv" disabled={!cRows.length} on:click={exportCsv} title="ส่งออกรายการในแท็บนี้"><Icon name="download" size={15} /> CSV</button>{/if}
        {/if}
      </div>
      {#if msg && !selKey}<div class="save-ok rv-msg">{msg}</div>{/if}

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
      {#if loading}
        <div class="loadwrap !py-10"><span class="spin"></span>{#if approver}<p class="fh m-0">กำลังตรวจเอกสารทั้งทะเบียน…</p>{/if}</div>
      {:else if isCheck}
        {#if !iRows.length}
          <div class="empty-state !py-12"><Icon name="circle-check" size={38} stroke={1.5} /><p>{needle ? 'ไม่พบประเด็นที่ตรงกับคำค้น' : 'ไม่พบประเด็นในระดับนี้'}</p></div>
        {:else}
          <table class="dtable">
            <thead><tr><th>เอกสาร</th><th>ประเด็น</th><th class="c-who">เรื่อง</th><th>ระดับ</th></tr></thead>
            <tbody>
              {#each iRows as i (i._i)}
                <tr class:sel={selKey === 'i:' + i._i} tabindex="0" on:click={() => openIssue(i)} on:keydown={(e) => e.key === 'Enter' && openIssue(i)}>
                  <td class="c-ref"><span class="ref">{i.docCode}</span></td>
                  <td class="c-title"><span class="t">{i.detail}</span><span class="s">{i.docName}</span></td>
                  <td class="c-who">{ISSUE_KIND[i.kind] || i.kind}</td>
                  <td class="c-st"><span class="stp {LEVEL[i.level]?.[1] || ''}">{LEVEL[i.level]?.[0] || i.level}</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
        <div class="rv-foot">อ่านเลขฉบับจากหัว/ท้ายกระดาษ เนื้อหา เซลล์ และชื่อชีต ของ {sm.scanned ?? 0} ฉบับ · ตรวจไม่ได้ {sm.unscannable ?? 0} ฉบับ (.doc/.pdf) · เป็นการคัดกรอง ต้องเปิดตรวจยืนยัน</div>
      {:else if !cRows.length}
        <div class="empty-state !py-12"><Icon name={needle || kind ? 'search' : 'circle-check'} size={38} stroke={1.5} />
          <p>{needle || kind ? 'ไม่พบสำเนาที่ตรงกับตัวกรอง'
            : tab === 'recall' ? 'ไม่มีสำเนาฉบับเก่าค้างอยู่ — ทุกจุดใช้งานใช้ฉบับปัจจุบัน'
            : tab === 'open' || tab === 'mine' ? 'คุณยังไม่มีสำเนาเอกสารที่ต้องติดตาม'
            : tab === 'all' || tab === 'active' ? 'ยังไม่มีสำเนาในทะเบียน — ออกสำเนาควบคุมได้จากหน้าเอกสาร (ปุ่ม “พิมพ์สำเนาควบคุม”)'
            : 'ไม่มีรายการในแท็บนี้'}</p>
        </div>
      {:else}
        <table class="dtable">
          <thead><tr><th>เลขสำเนา</th><th>เอกสาร</th><th class="c-who">ผู้ถือ / จุดใช้งาน</th><th class="c-due">ฉบับ</th><th>สถานะ</th></tr></thead>
          <tbody>
            {#each shownRows as c (c.id)}
              {@const st = stOf(c)}
              <tr class:sel={selKey === 'c:' + c.id} tabindex="0" on:click={() => openCopy(c)} on:keydown={(e) => e.key === 'Enter' && openCopy(c)}>
                <td class="c-ref"><span class="ref">{c.copyNo}</span><span class="rv-k">{c.kind === 'print' ? 'พิมพ์' : 'ไฟล์'}</span></td>
                <td class="c-title"><span class="t">{c.docCode} {c.docName}</span>{#if c.status === 'recall' && c.recallReason}<span class="s">{c.recallReason}{#if c.days != null} · {c.days} วัน{/if}</span>{/if}</td>
                <td class="c-who">{c.holderName || c.location || '—'}{#if c.holderName && c.location}<span class="rv-sub">{c.location}</span>{/if}</td>
                <td class="c-due">{c.rev || '—'}{#if c.currentRev && c.currentRev !== c.rev} → {c.currentRev}{/if}</td>
                <td class="c-st"><span class="stp s-{st.k}">{st.l}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if cRows.length > SHOW_MAX}<div class="rv-foot">แสดง {SHOW_MAX} รายการแรกจาก {cRows.length} — พิมพ์ค้นหาเพื่อกรอง (CSV ส่งออกครบทุกรายการ)</div>{/if}
      {/if}
    </section>

    {#if selCopy}
      {@const c = selCopy}
      {@const st = stOf(c)}
      <aside class="dpanel" aria-label="สำเนา {c.copyNo}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{c.copyNo} <span class="stp s-{st.k}">{st.l}</span></div>
            <h2>{c.docCode} {c.docName}</h2>
            <p>{COPY_KIND[c.kind] || c.kind} · ออกเมื่อ {fmtWhen(c.issuedAt)}{c.issuedName ? ' โดย ' + c.issuedName : ''}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          {#if msg}<div class="save-ok">{msg}</div>{/if}
          <div class="nextbox t-{next.tone}">
            <div class="nb-l">{next.label}</div>
            <div class="nb-t">{next.text}</div>
            {#if next.warn}<div class="nb-warn">{next.warn}</div>{/if}
            {#if next.close || next.print}
              <div class="flex gap-2 flex-wrap">
                {#if next.close === 'บันทึกเรียกคืน'}<button class="btn-pri" on:click={() => (closing = c)}><Icon name="rotate-ccw" size={15} /> บันทึกเรียกคืน</button>{/if}
                {#if next.print}<a class="btn-pri rv-a" href={copyPdfUrl(c.id)} target="_blank" rel="noopener" title="พิมพ์ซ้ำ (นับจำนวนครั้ง)"><Icon name="printer" size={15} /> พิมพ์ซ้ำ</a>{/if}
                {#if next.close === 'ปิดสำเนา'}<button class="btn-sec" on:click={() => (closing = c)}>ปิดสำเนา (คืน/ทำลาย)</button>{/if}
              </div>
            {/if}
          </div>

          <div class="rv-facts">
            <div class="fld"><span class="fl">ฉบับของสำเนา</span><span class="rv-v">{c.rev || '—'}</span></div>
            {#if c.currentRev}<div class="fld"><span class="fl">ฉบับปัจจุบัน</span><span class="rv-v">{c.currentRev}</span></div>{/if}
            <div class="fld"><span class="fl">ผู้ถือ</span><span class="rv-v">{c.holderName || '—'}{c.holderCode ? ` (${c.holderCode})` : ''}</span></div>
            <div class="fld"><span class="fl">จุดใช้งาน</span><span class="rv-v">{c.location || '—'}</span></div>
            {#if c.prints > 1}<div class="fld"><span class="fl">พิมพ์/ดาวน์โหลด</span><span class="rv-v">{c.prints} ครั้ง</span></div>{/if}
            {#if c.note}<div class="fld rv-wide"><span class="fl">หมายเหตุ</span><span class="rv-v">{c.note}</span></div>{/if}
          </div>

          {#if c.status === 'recall' || c.closedAt}
            <details class="dsec">
              <summary>ประวัติการเรียกคืน</summary>
              <ul class="hist">
                <li><span class="h-when">{fmtWhen(c.issuedAt)}</span><span><b>{c.issuedName || '—'}</b> ออก{COPY_KIND[c.kind] || 'สำเนา'} ฉบับ {c.rev}</span></li>
                {#if c.recallAt}<li><span class="h-when">{fmtWhen(c.recallAt)}</span><span>ต้องเรียกคืน{#if c.recallReason} · {c.recallReason}{/if}</span></li>{/if}
                {#if c.closedAt}<li><span class="h-when">{fmtWhen(c.closedAt)}</span><span><b>{c.closedName}</b> {COPY_STATUS[c.status]}{#if c.closedNote} · {c.closedNote}{/if}</span></li>{/if}
              </ul>
            </details>
          {/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" on:click={closePanel}>ปิด</button>
          <button class="btn-sec" on:click={() => openDoc(c.docCode)}><Icon name="file-text" size={16} /> เปิดเอกสาร</button>
        </footer>
      </aside>
    {:else if selIssue}
      {@const i = selIssue}
      <aside class="dpanel" aria-label="ประเด็น {i.docCode}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">{i.docCode} <span class="stp {LEVEL[i.level]?.[1] || ''}">{LEVEL[i.level]?.[0] || i.level}</span></div>
            <h2>{i.docName || i.docCode}</h2>
            <p>ประเด็น: {ISSUE_KIND[i.kind] || i.kind}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="fld"><span class="fl">สิ่งที่พบ</span><p class="dtext">{i.detail}</p></div>
          <div class="nextbox t-act">
            <div class="nb-l">ขั้นถัดไปของคุณ</div>
            <div class="nb-t">{i.kind === 'eform' || i.kind === 'eform-draft' ? 'ตรวจแบบฟอร์มออนไลน์ให้ใช้ฉบับเดียวกับทะเบียน' : 'เปิดเอกสารตรวจยืนยัน แล้วส่งคำขอแก้ไข (DCR) ให้เลขฉบับในไฟล์ตรงกับฉบับที่จะอนุมัติ'}</div>
            <button class="btn-pri" on:click={() => openDoc(i.docCode)}><Icon name="file-text" size={15} /> เปิดเอกสาร</button>
          </div>
          <p class="fh">ระบบไม่แก้เนื้อหาไฟล์ให้อัตโนมัติ · ผลนี้เป็นการคัดกรอง ผู้ควบคุมเอกสารต้องเปิดตรวจยืนยัน</p>
        </div>
        <footer class="dp-f"><button class="btn-sec" on:click={closePanel}>ปิด</button></footer>
      </aside>
    {/if}
  </div>
</div>
{#if selCopy || selIssue}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if closing}
  <CopyCloseDialog copy={closing} on:cancel={() => (closing = null)} on:done={onClosed} />
{/if}

<style>
  .ltabs button.warn { color: var(--warn); }
  .ltabs button.warn.on::after { background: var(--warn); }
  .rv-late { color: var(--danger); font-weight: 600; }
  .rv-csv { height: 38px; display: inline-flex; align-items: center; gap: 6px; }
  .rv-msg { margin: 12px 12px 0; }
  .rv-k { display: block; font-size: 12px; color: var(--faint); margin-top: 2px; }
  .rv-sub { display: block; font-size: 12.5px; color: var(--mut); margin-top: 2px; }
  .rv-foot { padding: 10px 14px; font-size: 12.5px; color: var(--faint); border-top: 1px solid var(--line); }
  .stp.s-done { background: #EEF0F3; color: var(--mut); }
  .rv-facts { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
  .rv-wide { grid-column: 1 / -1; }
  .rv-v { font-size: 14px; color: var(--ink); overflow-wrap: anywhere; }
  .rv-a { text-decoration: none; }
  @media (max-width: 760px) {
    .rv-k { display: inline; margin-left: 6px; }
  }
</style>
