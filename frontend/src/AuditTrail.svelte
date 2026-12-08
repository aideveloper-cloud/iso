<script>
  // บันทึกการใช้งาน (audit trail) — ใคร ทำอะไร เมื่อไร กับรายการใด · สำหรับผู้ตรวจสอบ/Auditor (ISO 9001 ข้อ 7.5.3)
  //   ตารางเหตุการณ์ล่าสุดก่อน + แท็บตามชนิดการกระทำ + ค้นหา/หมวด/ช่วงเวลา · แถว → แผงขวาแสดงรายละเอียดเต็ม (ค่าเดิม → ค่าใหม่)
  import { onMount } from 'svelte'
  import { api } from './lib/api.js'
  import Icon from './Icon.svelte'

  export let me = null

  // หมวด: prefix = ส่งให้ server กรองตามชื่อการกระทำ (ค้นย้อนหลังได้ลึก) · entities = กรองฝั่งหน้าเว็บตามประเภทรายการ
  const MODULES = {
    '': { label: 'ทุกหมวด' },
    login: { label: 'เข้าสู่ระบบ', prefix: 'login' },
    doc: { label: 'เอกสาร (ลงทะเบียน แก้ไข ยกเลิกใช้ รับทราบ)', entities: ['document', 'doc_copy', 'doc_plan', 'ai_suggestion'] },
    dcr: { label: 'คำขอเปลี่ยนแปลงเอกสาร (DCR)', prefix: 'dcr' },
    form: { label: 'บันทึกแบบฟอร์ม (FM)', entities: ['form_record', 'form_list', 'form_schema', 'schema'] },
    capa: { label: 'CAR / DAR / PAR', prefix: 'capa' },
    qc: { label: 'ตรวจคุณภาพ (QC)', prefix: 'qc' },
    ia: { label: 'ตรวจติดตามภายใน', prefix: 'ia_' },
    mr: { label: 'ทบทวนฝ่ายบริหาร', prefix: 'mr_' },
    kpi: { label: 'วัตถุประสงค์คุณภาพ (KPI)', prefix: 'kpi' },
    risk: { label: 'ความเสี่ยงและโอกาส', prefix: 'risk' },
    supplier: { label: 'ผู้ขาย / ผู้ให้บริการ', prefix: 'supplier' },
    equipment: { label: 'เครื่องมือวัดและสอบเทียบ', entities: ['equipment'] },
    training: { label: 'ฝึกอบรม', prefix: 'training' },
    readiness: { label: 'ผลความพร้อม Audit', prefix: 'readiness' },
    overview: { label: 'ไฟล์ภาพรวมองค์กร / คลังไฟล์', entities: ['overview_file', 'store_file'] },
    employee: { label: 'ผู้ใช้และสิทธิ์', entities: ['employee', 'oauth', 'app_links'] },
  }
  const ENTITY = {
    session: 'การเข้าระบบ', document: 'เอกสาร', doc_change: 'คำขอเปลี่ยนแปลง (DCR)', doc_copy: 'สำเนาควบคุม', doc_plan: 'แผนเอกสาร', form_record: 'บันทึกแบบฟอร์ม',
    form_list: 'รายการตัวเลือกแบบฟอร์ม', form_schema: 'แบบฟอร์ม', schema: 'แบบฟอร์ม', action: 'CAR/DAR/PAR', capa: 'CAR/DAR/PAR', qc_inspection: 'ใบตรวจคุณภาพ', qc_source: 'แหล่งตรวจ QC',
    qc_settings: 'ตั้งค่า QC', internal_audit: 'ตรวจติดตามภายใน', mr_meeting: 'การประชุมทบทวน', mr_action: 'งานติดตาม (MR)', kpi: 'KPI', risk: 'ความเสี่ยง', supplier: 'ผู้ขาย',
    equipment: 'เครื่องมือวัด', training: 'การฝึกอบรม', training_req: 'ความต้องการฝึกอบรม', readiness: 'ความพร้อม Audit', overview_file: 'ไฟล์ภาพรวม', store_file: 'คลังไฟล์',
    employee: 'ผู้ใช้', oauth: 'การเชื่อมต่อภายนอก', app_links: 'ลิงก์ภายนอก', ai_suggestion: 'ข้อแนะนำ AI',
  }
  const LABEL = {
    login: 'เข้าสู่ระบบ', ai_change: 'แก้ไขผ่านผู้ช่วย AI', ai_change_failed: 'สั่งผ่านผู้ช่วย AI (ไม่สำเร็จ)', ai_apply: 'ใช้ข้อแนะนำ AI', ai_decide: 'ตัดสินข้อแนะนำ AI', ai_review: 'ให้ AI ตรวจทาน',
    dcr_submit: 'ส่ง DCR', dcr_resubmit: 'ส่ง DCR ใหม่', dcr_review_pass: 'ตรวจสอบ DCR ผ่าน', dcr_review_return: 'ตีกลับ DCR (ตรวจสอบ)', dcr_approve_pass: 'อนุมัติ DCR', dcr_approve_return: 'ตีกลับ DCR (อนุมัติ)',
    dcr_cancel: 'ยกเลิก DCR', dcr_self_approve: 'อนุมัติ DCR (ผู้อนุมัติจัดทำเอง)',
    doc_obsolete: 'ยกเลิกใช้เอกสาร', doc_reinstate: 'นำเอกสารกลับมาใช้', doc_register: 'ลงทะเบียนเอกสาร', doc_unregister: 'ถอดเอกสารจากทะเบียน', doc_delete: 'ลบเอกสาร (ผู้ดูแลระบบ)', record_delete: 'ลบบันทึก (ผู้ดูแลระบบ)', version_delete: 'ลบเวอร์ชันเอกสาร (ผู้ดูแลระบบ)', version_amend: 'แก้ไขเวอร์ชันเอกสาร (ผู้ดูแลระบบ)', edit_start: 'เริ่มแก้ไขเอกสาร', edit_cancel: 'ยกเลิกการแก้ไขเอกสาร',
    ack_request: 'ขอให้รับทราบ', ack_sign: 'ลงนามรับทราบ', ack_distribution: 'แก้รายชื่อแจกจ่าย', copy_issue: 'ออกสำเนาควบคุม', copy_close: 'เรียกคืนสำเนา', copy_print: 'พิมพ์สำเนา',
    plan_add: 'เพิ่มในแผนเอกสาร', plan_remove: 'ถอดจากแผนเอกสาร',
    create: 'สร้างบันทึก', submit: 'ส่งบันทึก', pass: 'ตรวจผ่าน/อนุมัติบันทึก', discard: 'ทิ้งฉบับร่าง', import: 'นำเข้าบันทึก', amend: 'แก้ไขบันทึก', cancel: 'ยกเลิกบันทึก',
    form_list_save: 'แก้รายการตัวเลือก', form_template_accept: 'รับแม่แบบแบบฟอร์ม', schema_save: 'แก้แบบฟอร์ม',
    capa_open: 'เปิดใบ', capa_edit: 'แก้ไขใบ', capa_start: 'เริ่มดำเนินการ', capa_submit: 'ส่งทวนสอบ', capa_verify_effective: 'ทวนสอบ: มีประสิทธิผล', capa_verify_not_effective: 'ทวนสอบ: ไม่มีประสิทธิผล', capa_cancel: 'ยกเลิกใบ',
    qc_create: 'สร้างใบตรวจ QC', qc_save: 'บันทึกผลตรวจ QC', qc_submit: 'ส่งอนุมัติ QC', qc_approve: 'อนุมัติ QC', qc_return: 'ตีกลับ QC', qc_cancel: 'ยกเลิกใบตรวจ QC', qc_retest: 'ตรวจซ้ำ QC',
    qc_file_add: 'แนบไฟล์ QC', qc_file_delete: 'ลบไฟล์ QC', qc_settings: 'ตั้งค่า QC', qc_source_create: 'เพิ่มแหล่งตรวจ QC', qc_source_update: 'แก้แหล่งตรวจ QC',
    ia_plan: 'วางแผนตรวจติดตาม', ia_plan_edit: 'แก้แผนตรวจติดตาม', ia_start: 'เริ่มตรวจติดตาม', ia_raise_car: 'เปิด CAR จากการตรวจ', ia_report: 'ออกรายงานตรวจติดตาม', ia_cancel: 'ยกเลิกการตรวจติดตาม', ia_auditor: 'ทะเบียนผู้ตรวจภายใน',
    mr_create: 'สร้างการประชุมทบทวน', mr_submit: 'ส่งตรวจสอบ (MR)', mr_pass: 'ตรวจสอบผ่าน (MR)', mr_return: 'ตีกลับ (MR)', mr_approve: 'อนุมัติ (MR)', mr_close: 'ปิดการประชุม',
    mr_revise: 'ฉบับแก้ไข (MR)', mr_action_create: 'เพิ่มงาน (MR)', mr_action_update: 'อัปเดตงาน (MR)', mr_export: 'ส่งออก (MR)',
    kpi_create: 'สร้าง KPI', kpi_edit: 'แก้ KPI', kpi_result: 'บันทึกผล KPI', kpi_retire: 'เลิกใช้ KPI', kpi_car: 'เปิด CAR จาก KPI',
    risk_create: 'เพิ่มความเสี่ยง', risk_edit: 'แก้ความเสี่ยง', risk_review: 'ทบทวนความเสี่ยง', risk_close: 'ปิดความเสี่ยง', risk_par: 'เปิด PAR จากความเสี่ยง',
    supplier_create: 'เพิ่มผู้ขาย', supplier_edit: 'แก้ผู้ขาย', supplier_evaluate: 'ประเมินผู้ขาย', supplier_status: 'เปลี่ยนสถานะผู้ขาย', supplier_car: 'เปิด CAR ผู้ขาย',
    equipment_create: 'เพิ่มเครื่องมือวัด', equipment_edit: 'แก้เครื่องมือวัด', equipment_retire: 'เลิกใช้เครื่องมือวัด', calibration_fail: 'สอบเทียบไม่ผ่าน', calibration_impact: 'ประเมินผลกระทบสอบเทียบ', calibration_car: 'เปิด CAR สอบเทียบ',
    training_record: 'บันทึกการฝึกอบรม', training_req: 'กำหนดความต้องการฝึกอบรม', training_req_off: 'ยกเลิกความต้องการฝึกอบรม', training_req_edit: 'แก้ความต้องการฝึกอบรม',
    readiness_run: 'บันทึกผลความพร้อม', overview_save: 'แก้ไฟล์ภาพรวม', overview_add: 'เพิ่มไฟล์ภาพรวม', overview_remove: 'ลบไฟล์ภาพรวม', overview_rename: 'เปลี่ยนชื่อไฟล์ภาพรวม', overview_upload: 'อัปโหลดไฟล์ภาพรวม',
    store_add: 'เพิ่มไฟล์ในคลัง', store_remove: 'ลบไฟล์ในคลัง', store_rename: 'เปลี่ยนชื่อไฟล์ในคลัง',
    employee_save: 'แก้ไขผู้ใช้/สิทธิ์', doc_scope: 'แก้สิทธิ์เห็นเอกสาร', pin_change: 'เปลี่ยน PIN', name_change: 'เปลี่ยนชื่อผู้ใช้', dept_add: 'เพิ่มแผนก', dept_rename: 'เปลี่ยนชื่อแผนก', prodsheet_access: 'สิทธิ์เห็นสต็อก/สั่งผลิต', signature: 'ตั้ง/ลบลายเซ็น', signature_use: 'ใช้ลายเซ็นใส่เอกสาร', signature_pending_add: 'อัปโหลดลายเซ็น (ยังไม่มีบัญชี)', signature_pending_delete: 'ลบลายเซ็น (ยังไม่มีบัญชี)', signature_auto_apply: 'ผูกลายเซ็นกับบัญชี', notify_settings: 'ตั้งค่าการแจ้งเตือน', menu_vis: 'ตั้งค่าเมนู',
    links_save: 'แก้ลิงก์ภายนอก', mcp_connect: 'เชื่อมต่อผู้ช่วยภายนอก', mcp_revoke: 'ยกเลิกการเชื่อมต่อภายนอก',
  }
  const labelOf = (r) => LABEL[r.action] || r.action

  // แท็บ: แยกชนิดการกระทำฝั่งหน้าเว็บ
  const ACCOUNT = /^(employee_save|doc_scope|pin_change|signature(?!_use)|ia_auditor|notify_settings|menu_vis|links_save|mcp_)/
  const SIGN = /(signature_use|approve|pass|return|verify|submit|close|cancel|retire|discard|obsolete|reinstate|ack_sign|unregister|delete|fail)/
  const kindOf = (r) => (r.action === 'login' ? 'login' : ACCOUNT.test(r.action) ? 'account' : SIGN.test(r.action) ? 'sign' : 'edit')
  const KIND_LABEL = { sign: 'ลงนาม/อนุมัติ', edit: 'สร้าง/แก้ไข', account: 'บัญชีและสิทธิ์', login: 'เข้าสู่ระบบ' }
  const TABS = [['all', 'ทั้งหมด'], ['sign', 'ลงนาม/อนุมัติ'], ['edit', 'สร้าง/แก้ไข'], ['account', 'บัญชีและสิทธิ์'], ['login', 'เข้าสู่ระบบ']]

  const LIMIT = 5000
  const plus7 = (dt) => new Date(dt.getTime() + 7 * 3600e3).toISOString().slice(0, 10)
  const daysAgo = (n) => plus7(new Date(Date.now() - n * 86400e3))
  const PERIODS = [['1', 'วันนี้'], ['7', '7 วันล่าสุด'], ['30', '30 วันล่าสุด'], ['90', '3 เดือนล่าสุด'], ['365', '1 ปีล่าสุด'], ['custom', 'กำหนดช่วงวันที่…']]
  let q = '', mod = '', period = '30', from = daysAgo(30), to = plus7(new Date()), actor = null
  let tabF = 'all'
  let list = [], loading = false, err = '', sel = null, show = 300

  $: if (period !== 'custom') { from = daysAgo(Number(period) - (period === '1' ? 1 : 0)); to = plus7(new Date()) }
  async function load() {
    loading = true; err = ''
    const m = MODULES[mod] || {}
    try {
      const r = await api.auditLog({ q: q.trim(), action: m.prefix || '', ...(actor ? { actor: actor.code } : {}), from, to, limit: LIMIT })
      if (r.error) throw new Error(r.error)
      list = r
    } catch (x) { err = 'โหลดไม่สำเร็จ: ' + x.message; list = [] }
    loading = false
  }
  onMount(load)
  // เปลี่ยนตัวกรอง → โหลดใหม่ (ค้นหาหน่วงเล็กน้อยระหว่างพิมพ์)
  let timer, ready = false
  $: key = [q, mod, from, to, actor?.code].join('|')
  $: if (key) { if (ready) { clearTimeout(timer); timer = setTimeout(load, 350) } else ready = true }

  $: ents = MODULES[mod]?.entities
  $: base = ents ? list.filter((r) => ents.includes(r.entity)) : list
  $: counts = Object.fromEntries(TABS.map(([k]) => [k, k === 'all' ? base.length : base.filter((r) => kindOf(r) === k).length]))
  $: rows = tabF === 'all' ? base : base.filter((r) => kindOf(r) === tabF)
  $: shown = rows.slice(0, show)
  $: if (key || tabF) show = 300

  // ---- เวลา ----
  const TZ = { timeZone: 'Asia/Bangkok' }
  const fmtShort = (iso) => { try { return new Date(iso).toLocaleString('th-TH', { ...TZ, day: 'numeric', month: 'short', year: '2-digit', hour: '2-digit', minute: '2-digit' }) } catch { return iso } }
  const fmtFull = (iso) => { try { return new Date(iso).toLocaleString('th-TH', { ...TZ, dateStyle: 'full', timeStyle: 'medium' }) } catch { return iso } }

  // ---- รายละเอียด: แยกข้อความเป็นบรรทัด และดึง "หัวข้อ: ค่าเดิม → ค่าใหม่" ----
  function parseDetail(s) {
    const parts = (s || '').split(' · ').map((x) => x.trim()).filter(Boolean)
    return parts.map((p) => {
      const i = p.indexOf(' → ')
      if (i < 0) return { text: p }
      const left = p.slice(0, i), right = p.slice(i + 3)
      const c = left.lastIndexOf(': ')
      return c >= 0 ? { field: left.slice(0, c), old: left.slice(c + 2), new: right } : { old: left, new: right }
    })
  }
  $: lines = sel ? parseDetail(sel.detail) : []
  $: changes = lines.filter((l) => 'new' in l)
  $: notes = lines.filter((l) => !('new' in l))

  function openDetail(r) { sel = r }
  function closePanel() { sel = null }
  function byActor(r) { actor = { code: r.actorCode, name: r.actorName }; tabF = 'all'; sel = null }
  function byItem(r) { q = r.entityId; sel = null }
  function clearAll() { q = ''; mod = ''; actor = null; tabF = 'all'; period = '30' }

  function exportCsv() {
    const cell = (v) => { let x = String(v ?? ''); if (/^[\s]*[=+\-@\t\r]/.test(x)) x = "'" + x; return '"' + x.replace(/"/g, '""') + '"' }
    const lines = [['วันเวลา', 'รหัสผู้ใช้', 'ชื่อ', 'การกระทำ', 'ประเภท', 'รายการ', 'รายละเอียด'], ...rows.map((r) => [fmtFull(r.at), r.actorCode, r.actorName, labelOf(r), ENTITY[r.entity] || r.entity, r.entityId, r.detail])]
    const url = URL.createObjectURL(new Blob(['﻿' + lines.map((l) => l.map(cell).join(',')).join('\r\n')], { type: 'text/csv;charset=utf-8' }))
    const a = document.createElement('a'); a.href = url; a.download = `audit-trail-${from}_${to}.csv`; a.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }

  function onKey(k) { if (k.key === 'Escape' && sel) closePanel() }
  $: allowed = ['approver', 'admin'].includes(me?.role)
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">บันทึกการใช้งาน</h1>
      <p class="pg-sub pg-flow">ใคร ทำอะไร เมื่อไร — ระบบบันทึกเอง แก้หรือลบจากหน้าเว็บไม่ได้ ใช้แสดงต่อ Auditor ได้</p>
    </div>
    {#if allowed}<div class="pg-act"><button class="btn-sec" disabled={!rows.length} on:click={exportCsv}><Icon name="download" size={16} /> ส่งออก CSV</button></div>{/if}
  </div>

  {#if !allowed}
    <div class="merr">หน้านี้สำหรับผู้อนุมัติและผู้ดูแลระบบ</div>
  {:else}
    <div class="split {sel ? 'has-panel' : ''}">
      <section class="bx list-bx">
        <div class="ltabs" role="tablist">
          {#each TABS as [k, label]}
            <button role="tab" aria-selected={tabF === k} class:on={tabF === k} on:click={() => (tabF = k)}>{label} <span class="lt-n">{counts[k]}</span></button>
          {/each}
        </div>
        <div class="ltools">
          <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาชื่อผู้ใช้ เลขที่ รายละเอียด" aria-label="ค้นหาบันทึก" /></label>
          <select class="lsel" bind:value={mod} aria-label="หมวด">
            {#each Object.entries(MODULES) as [k, m]}<option value={k}>{m.label}</option>{/each}
          </select>
          <select class="lsel per" bind:value={period} aria-label="ช่วงเวลา">
            {#each PERIODS as [k, l]}<option value={k}>{l}</option>{/each}
          </select>
          {#if period === 'custom' || actor}
            <div class="ext">
              {#if period === 'custom'}
                <label class="dt"><span>ตั้งแต่</span><input type="date" bind:value={from} max={to} /></label>
                <label class="dt"><span>ถึง</span><input type="date" bind:value={to} min={from} /></label>
              {/if}
              {#if actor}<button class="chip" title="เลิกกรองผู้ใช้" on:click={() => (actor = null)}><Icon name="user" size={13} /> {actor.name} ({actor.code}) <Icon name="x" size={13} /></button>{/if}
            </div>
          {/if}
        </div>

        {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}
        {#if loading && !list.length}
          <div class="loadwrap !py-10"><span class="spin"></span></div>
        {:else if !rows.length}
          <div class="empty-state !py-12"><Icon name="list-checks" size={38} stroke={1.5} /><p>ไม่พบบันทึกในช่วงนี้</p>{#if q || mod || actor || tabF !== 'all'}<button class="more-tg" on:click={clearAll}>ล้างตัวกรองทั้งหมด</button>{/if}</div>
        {:else}
          <div class="lnote" class:busy={loading}>
            {rows.length.toLocaleString()} รายการ · {from === to ? from : `${from} ถึง ${to}`} · ล่าสุดอยู่บนสุด
            {#if list.length >= LIMIT}<span class="warn"> · ดึงได้สูงสุด {LIMIT.toLocaleString()} รายการ — แคบช่วงวันที่หรือเลือกหมวดเพื่อดูย้อนหลัง</span>{/if}

          </div>
          <table class="dtable">
            <thead><tr><th>วันเวลา</th><th>การกระทำ</th><th class="c-who">ผู้ใช้</th><th class="c-due">รายการ</th><th>ชนิด</th></tr></thead>
            <tbody>
              {#each shown as r (r.id)}
                {@const kd = kindOf(r)}
                <tr class:sel={sel?.id === r.id} tabindex="0" on:click={() => openDetail(r)} on:keydown={(k) => k.key === 'Enter' && openDetail(r)}>
                  <td class="c-ref"><span class="when">{fmtShort(r.at)}</span></td>
                  <td class="c-title"><span class="t">{labelOf(r)}</span>{#if r.detail}<span class="s clip">{r.detail}</span>{/if}</td>
                  <td class="c-who">{r.actorName}</td>
                  <td class="c-due">{r.entityId || '—'}</td>
                  <td class="c-st"><span class="stp k-{kd}">{KIND_LABEL[kd]}</span></td>
                </tr>
              {/each}
            </tbody>
          </table>
          {#if rows.length > shown.length}<div class="lmore"><button class="btn-sec" on:click={() => (show += 300)}>แสดงเพิ่ม ({(rows.length - shown.length).toLocaleString()} รายการที่เหลือ)</button></div>{/if}
        {/if}
      </section>

      {#if sel}
        <aside class="dpanel" aria-label="รายละเอียดบันทึก #{sel.id}">
          <header class="dp-h">
            <div class="min-w-0 flex-1">
              <div class="dp-ref">{sel.entityId || ENTITY[sel.entity] || sel.entity} <span class="stp k-{kindOf(sel)}">{KIND_LABEL[kindOf(sel)]}</span></div>
              <h2>{labelOf(sel)}</h2>
              <p>{sel.actorName} · {fmtShort(sel.at)}</p>
            </div>
            <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
          </header>
          <div class="dp-body">
            {#if changes.length}
              <details class="dsec" open>
                <summary>สิ่งที่เปลี่ยน</summary>
                <ul class="chg">
                  {#each changes as c}
                    <li>
                      {#if c.field}<span class="cf">{c.field}</span>{/if}
                      <span class="cv"><span class="old">{c.old || '—'}</span><Icon name="arrow-right" size={14} /><span class="new">{c.new || '—'}</span></span>
                    </li>
                  {/each}
                </ul>
              </details>
            {/if}

            <details class="dsec" open>
              <summary>รายละเอียด</summary>
              {#if notes.length}
                {#each notes as n}<p class="dtext">{n.text}</p>{/each}
              {:else if !changes.length}
                <p class="dtext mut">ไม่มีข้อความเพิ่มเติม</p>
              {/if}
              <dl class="kv">
                <dt>ผู้ใช้</dt><dd>{sel.actorName} <span class="mut">({sel.actorCode})</span></dd>
                <dt>วันเวลา</dt><dd>{fmtFull(sel.at)}</dd>
                <dt>การกระทำ</dt><dd>{labelOf(sel)} <span class="mut code">{sel.action}</span></dd>
                <dt>ประเภทรายการ</dt><dd>{ENTITY[sel.entity] || sel.entity || '—'}</dd>
                <dt>รายการ</dt><dd>{sel.entityId || '—'}</dd>
                <dt>เลขบันทึก</dt><dd>#{sel.id}</dd>
              </dl>
            </details>

            <div class="links">
              <button class="btn-sec" on:click={() => byActor(sel)}><Icon name="user" size={15} /> ดูทุกอย่างที่ {sel.actorName} ทำ</button>
              {#if sel.entityId && sel.entity !== 'session'}<button class="btn-sec" on:click={() => byItem(sel)}><Icon name="clock" size={15} /> ดูประวัติของ {sel.entityId}</button>{/if}
            </div>
            <p class="fh">บันทึกนี้สร้างโดยระบบ แก้ไขหรือลบไม่ได้</p>
          </div>
        </aside>
      {/if}
    </div>
  {/if}
</div>
{#if sel}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

<style>
  .stp.k-sign { background: #EEE9FB; color: #5B3FB0; }
  .stp.k-edit { background: #E8EEF8; color: var(--brand); }
  .stp.k-account { background: #FDF3E1; color: var(--warn); }
  .stp.k-login { background: var(--canvas); color: var(--mut); }
  .when { font-size: 13px; color: var(--mut); white-space: nowrap; }
  .clip { display: -webkit-box !important; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .lnote { padding: 8px 14px; font-size: 12.5px; color: var(--mut); border-bottom: 1px solid var(--line); }
  .lnote.busy { opacity: .55; }
  .lmore { display: flex; justify-content: center; padding: 12px; border-top: 1px solid var(--line); }
  .lnote .warn { color: var(--warn); }
  .per { flex-basis: 170px; }
  .ext { flex: 1 1 100%; display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .dt { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; color: var(--mut); }
  .dt input { height: 36px; padding: 0 8px; border: 1px solid var(--line); border-radius: 10px; font: inherit; font-size: 14px; color: var(--ink); background: #fff; }
  .chip { display: inline-flex; align-items: center; gap: 5px; height: 32px; padding: 0 10px; border: 1px solid #C9DAF4; border-radius: 999px; background: #EEF4FD; color: var(--brand); font: inherit; font-size: 13px; cursor: pointer; }
  .chg { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px; }
  .chg li { display: flex; flex-direction: column; gap: 4px; }
  .cf { font-size: 12.5px; font-weight: 600; color: var(--mut); }
  .cv { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 14px; color: var(--faint); }
  .old { color: var(--mut); text-decoration: line-through; text-decoration-color: rgba(0,0,0,.25); overflow-wrap: anywhere; }
  .new { color: var(--ink); font-weight: 600; background: #E5F5EC; padding: 1px 6px; border-radius: 6px; overflow-wrap: anywhere; }
  .kv { display: grid; grid-template-columns: 110px minmax(0, 1fr); gap: 6px 10px; margin: 8px 0 0; font-size: 13.5px; }
  .kv dt { color: var(--mut); }
  .kv dd { margin: 0; color: var(--ink); overflow-wrap: anywhere; }
  .code { font-family: ui-monospace, monospace; font-size: 12px; }
  .mut { color: var(--mut); }
  .links { display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .links .btn-sec { max-width: 100%; text-align: left; }
</style>
