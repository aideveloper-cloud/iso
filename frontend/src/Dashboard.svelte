<script>
  // แดชบอร์ดผู้บริหาร (ระบบคุณภาพ): ตัวเลขสำคัญ 6 ใบ → กล่องคำถามสั้น ๆ ทีละเรื่อง พร้อม "ดูทั้งหมด" ไปหน้าที่เกี่ยวข้อง
  //   ข้อมูล: เอกสาร (docs) · ภาพรวมองค์กร (overview) · /api/readiness · /api/actions
  //   สถานะเอกสารรายแผนกแบบเต็มอยู่ที่หน้า "สถานะแต่ละแผนก" (stat) — ที่นี่สรุปเป็นแถบต่อแผนก
  import { createEventDispatcher, onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { RD_STATUS, byStatus } from './lib/readiness.js'
  import { fmtWhen } from './lib/changeNote.js'
  import { DEPTNAME, deptsOf } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let docs = []
  export let overview = []
  export let me = null
  const dispatch = createEventDispatcher()

  let rd = null, actions = [], loading = true, err = ''
  async function load() {
    loading = true; err = ''
    const [a, b] = await Promise.allSettled([api.readiness(), api.actions()])
    rd = a.status === 'fulfilled' && a.value && !a.value.error ? a.value : null
    actions = b.status === 'fulfilled' && Array.isArray(b.value) ? b.value : []
    if (!rd && a.status === 'rejected') err = 'คำนวณความพร้อมไม่สำเร็จ'
    loading = false
  }
  onMount(load)

  const todayIso = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  const plusDays = (n) => new Date(Date.now() + 7 * 3600e3 + n * 864e5).toISOString().slice(0, 10)
  const thDate = (d) => { if (!d) return ''; const t = new Date(d); return isNaN(t) ? d : t.toLocaleDateString('th-TH', { day: 'numeric', month: 'short' }) }

  // ---- ตัวเลข ----
  $: active = docs.filter((d) => d.docStatus !== 'obsolete')
  $: missing = docs.filter((d) => d.missing)
  $: unreg = docs.filter((d) => d.unreg)
  $: pendingDcr = docs.filter((d) => d.openChange)
  $: openActs = actions.filter((a) => ['open', 'in_progress', 'verify'].includes(a.status))
  // นับแบบเดียวกับรายการตรวจ car-overdue ของ /api/readiness: ยังไม่ปิด (รวมรอทวนสอบ) และเลยกำหนดแก้เสร็จ
  $: isLate = (a) => ['open', 'in_progress', 'verify'].includes(a.status) && a.dueDate && a.dueDate < todayIso()
  $: lateActs = openActs.filter(isLate)
  $: kpiOff = rd?.controls?.find((c) => c.id === 'kpi-offtarget')
  $: kpiOffN = kpiOff ? kpiOff.evidence.length : null

  // ---- กล่อง ----
  $: carList = openActs.slice().sort((a, b) => Number(isLate(b)) - Number(isLate(a)) || (a.dueDate || '9').localeCompare(b.dueDate || '9')).slice(0, 6)
  $: attention = rd ? rd.controls.filter((c) => c.status !== 'pass').sort(byStatus) : []
  $: docIssues = docs.filter((d) => d.missing || d.unreg).sort((a, b) => Number(!!b.missing) - Number(!!a.missing) || a.code.localeCompare(b.code, 'en', { numeric: true }))
  $: revised = docs.filter((d) => (d.versionCount || 1) > 1).sort((a, b) => (b.lastAt || '').localeCompare(a.lastAt || ''))

  const HEAD = { 4: 'บริบทขององค์กร', 5: 'ภาวะผู้นำ', 6: 'การวางแผน', 7: 'การสนับสนุน', 8: 'การปฏิบัติการ', 9: 'การประเมินสมรรถนะ', 10: 'การปรับปรุง' }
  $: byClause = rd ? Object.keys(HEAD).map((h) => {
    const items = rd.controls.filter((c) => String(c.clause).split('.')[0] === h)
    const n = items.length
    const pass = items.filter((c) => c.status === 'pass').length
    const warn = items.filter((c) => c.status === 'warning').length
    const crit = n - pass - warn
    return { h, title: HEAD[h], n, pass, crit, pct: n ? Math.round(((pass + warn * 0.5) / n) * 100) : 0, tone: crit ? 'bad' : warn ? 'warn' : 'ok' }
  }) : []

  $: deptRows = deptsOf(active).map((dp) => {
    const list = active.filter((d) => d.dept === dp)
    const done = list.filter((d) => !d.unreg && !d.missing && !d.openChange).length
    return { dp, name: DEPTNAME[dp] || list[0]?.deptName || dp, n: list.length, done, pct: list.length ? Math.round((done / list.length) * 100) : 0 }
  }).filter((r) => r.n).sort((a, b) => a.pct - b.pct)

  function ovItemCount(key) {
    const s = overview.find((x) => x.key === key)
    return s ? (s.groups || []).reduce((a, g) => a + (g.items?.length || 0), 0) : 0
  }
  const byType = (t) => docs.filter((d) => d.type === t).length
  $: cats = [
    { label: 'คู่มือคุณภาพ (QM)', n: byType('QM'), icon: 'book-open', goto: { tab: 'reg', type: 'QM' } },
    { label: 'ระเบียบปฏิบัติ (QP)', n: byType('QP'), icon: 'book-open', goto: { tab: 'proc', type: 'QP' } },
    { label: 'วิธีปฏิบัติงาน (WI)', n: byType('WI'), icon: 'wrench', goto: { tab: 'proc', type: 'WI' } },
    { label: 'แบบฟอร์ม (FM)', n: byType('FM'), icon: 'layout-grid', goto: { tab: 'reg', type: 'FM' } },
    { label: 'เอกสารแผนก QC', n: docs.filter((d) => d.dept === 'QC').length, icon: 'clipboard-check', goto: { tab: 'proc', dept: 'QC' } },
    { label: 'นอกทะเบียน (รอขึ้นทะเบียน)', n: unreg.length, icon: 'alert-triangle', goto: { tab: 'reg', unreg: true } },
  ]
  $: ovCats = [
    { key: 'profile', label: 'Company Profile', icon: 'building' },
    { key: 'role', label: 'บทบาทหน้าที่', icon: 'user' },
    { key: 'swot', label: 'SWOT', icon: 'layout-grid' },
    { key: 'general', label: 'เอกสารทั่วไป', icon: 'folder' },
  ].map((g) => ({ ...g, n: ovItemCount(g.key) }))

  function go(detail) { dispatch('goto', detail) }
  const docWhy = (d) => (d.missing ? 'ไฟล์หาย ต้องอัปโหลดใหม่' : 'ยังไม่ขึ้นทะเบียน')
</script>

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">แดชบอร์ดระบบคุณภาพ</h1>
      <p class="pg-sub">
        {#if loading}กำลังรวบรวมข้อมูล…
        {:else}{#if me?.name}คุณ{me.name} · {/if}เอกสาร {docs.length} ฉบับ · CAR/PAR ยังไม่ปิด {openActs.length} ใบ{#if rd} · พร้อมรับการตรวจ {rd.score}%{/if}{/if}
      </p>
    </div>
  </div>

  <div class="kcards k6">
    <button class="kcard" on:click={() => go({ tab: 'reg' })}>
      <span class="kc-ic"><Icon name="files" size={18} /></span><b>{active.length - active.filter((d) => d.missing).length}</b><span>เอกสารใช้งาน</span>
    </button>
    <button class="kcard {missing.length ? 'k-red' : ''}" on:click={() => go({ tab: 'stat' })}>
      <span class="kc-ic"><Icon name="alert-triangle" size={18} /></span><b>{missing.length}</b><span>ไฟล์หาย</span>
    </button>
    <button class="kcard {openActs.length ? 'k-amber' : ''}" on:click={() => go({ tab: 'act' })}>
      <span class="kc-ic"><Icon name="flag" size={18} /></span><b>{loading ? '–' : openActs.length}</b><span>CAR/PAR ยังไม่ปิด</span>
    </button>
    <button class="kcard {lateActs.length ? 'k-red' : ''}" on:click={() => go({ tab: 'act' })}>
      <span class="kc-ic"><Icon name="clock" size={18} /></span><b>{loading ? '–' : lateActs.length}</b><span>CAR/PAR เลยกำหนด</span>
    </button>
    <button class="kcard {kpiOffN ? 'k-red' : ''}" on:click={() => go({ tab: 'kpi' })} title="KPI ที่ผลไม่ถึงเป้าแต่ยังไม่เปิด CAR">
      <span class="kc-ic"><Icon name="target" size={18} /></span><b>{kpiOffN ?? '–'}</b><span>KPI ไม่ถึงเป้า</span>
    </button>
    <button class="kcard {rd?.critical ? 'k-red' : rd?.warnings ? 'k-amber' : ''}" on:click={() => go({ tab: 'audit' })}>
      <span class="kc-ic"><Icon name="shield-check" size={18} /></span><b>{rd ? rd.score + '%' : '–'}</b><span>ความพร้อมรับตรวจ</span>
    </button>
  </div>

  {#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}

  <div class="dgrid">
    <!-- 1. CAR/PAR ที่ต้องเร่ง -->
    <section class="bx">
      <header class="bx-h"><h2>CAR / PAR ไหนต้องเร่ง?</h2>{#if lateActs.length}<span class="due-pill d-overdue">เลยกำหนด {lateActs.length}</span>{/if}</header>
      {#if loading}<div class="loadwrap !py-8"><span class="spin"></span></div>
      {:else if !carList.length}<div class="empty-state !py-8"><Icon name="circle-check" size={32} stroke={1.5} /><p>ไม่มี CAR/PAR ค้าง</p></div>
      {:else}
        <ul class="tlist">
          {#each carList as a (a.id)}
            {@const late = isLate(a)}
            <li>
              <button class="trow {late ? 'l-overdue' : ''}" on:click={() => go({ tab: 'act', ref: a.refNo })}>
                <span class="tr-ic"><Icon name="flag" size={16} /></span>
                <span class="tr-main"><span class="tr-t">{a.title}</span><span class="tr-d">{a.refNo} · {a.assignee || 'ยังไม่มีผู้รับผิดชอบ'}</span></span>
                <span class="tr-due">
                  {#if late}<span class="due-pill d-overdue">เลย {thDate(a.dueDate)}{a.status === 'verify' ? ' · รอทวนสอบ' : ''}</span>
                  {:else if a.status === 'verify'}<span class="due-pill">รอทวนสอบ</span>
                  {:else if a.dueDate}<span class="due-pill {late ? 'd-overdue' : a.dueDate <= plusDays(7) ? 'd-soon' : ''}">{late ? 'เลย ' : ''}{thDate(a.dueDate)}</span>
                  {:else}<span class="due-pill">ไม่มีกำหนด</span>{/if}
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="bx-more" on:click={() => go({ tab: 'act' })}>ดูทั้งหมด{openActs.length ? ` ${openActs.length} ใบ` : ''}</button>
    </section>

    <!-- 2. ต้องแก้ก่อน Audit -->
    <section class="bx">
      <header class="bx-h"><h2>ต้องแก้อะไรก่อน Audit?</h2>{#if rd}<span class="due-pill {rd.critical ? 'd-overdue' : attention.length ? 'd-soon' : ''}">วิกฤต {rd.critical} · ติดตาม {rd.warnings}</span>{/if}</header>
      {#if loading}<div class="loadwrap !py-8"><span class="spin"></span></div>
      {:else if !rd}<div class="empty-state !py-8"><Icon name="info" size={32} stroke={1.5} /><p>ยังคำนวณความพร้อมไม่ได้</p></div>
      {:else if !attention.length}<div class="empty-state !py-8"><Icon name="circle-check" size={32} stroke={1.5} /><p>หลักฐานครบทุกรายการตรวจ</p></div>
      {:else}
        <ul class="tlist">
          {#each attention.slice(0, 6) as c (c.id)}
            <li>
              <button class="trow {c.status === 'critical' ? 'l-overdue' : ''}" on:click={() => go({ tab: 'audit' })}>
                <span class="tr-main"><span class="tr-t">{c.title}</span><span class="tr-d">ข้อ {c.clause} · {c.detail}</span></span>
                <span class="stp s-{c.status}">{RD_STATUS[c.status]}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="bx-more" on:click={() => go({ tab: 'audit' })}>ดูทั้งหมด{attention.length ? ` ${attention.length} รายการ` : ''}</button>
    </section>

    <!-- 3. ความพร้อมตามข้อกำหนด -->
    <section class="bx">
      <header class="bx-h"><h2>พร้อมแค่ไหนในแต่ละข้อกำหนด?</h2></header>
      {#if loading}<div class="loadwrap !py-8"><span class="spin"></span></div>
      {:else if !byClause.length}<div class="empty-state !py-8"><Icon name="info" size={32} stroke={1.5} /><p>ยังไม่มีข้อมูล</p></div>
      {:else}
        <ul class="tlist">
          {#each byClause as g}
            <li>
              <button class="trow brow" on:click={() => go({ tab: 'audit' })} disabled={!g.n}>
                <span class="b-no">ข้อ {g.h}</span>
                <span class="tr-main">
                  <span class="b-t">{g.title}<small>{g.n ? `ผ่าน ${g.pass}/${g.n}${g.crit ? ` · วิกฤต ${g.crit}` : ''}` : 'ไม่มีรายการตรวจ'}</small></span>
                  <span class="bar"><i class="t-{g.tone}" style="width:{g.pct}%"></i></span>
                </span>
                <span class="b-pct t-{g.tone}">{g.n ? g.pct + '%' : '—'}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="bx-more" on:click={() => go({ tab: 'audit' })}>ดูทั้งหมด</button>
    </section>

    <!-- 4. คำขอแก้ไขรออนุมัติ -->
    <section class="bx">
      <header class="bx-h"><h2>คำขอแก้ไขเอกสารที่ยังค้าง</h2>{#if pendingDcr.length}<span class="due-pill d-soon">{pendingDcr.length}</span>{/if}</header>
      {#if !pendingDcr.length}<div class="empty-state !py-8"><Icon name="circle-check" size={32} stroke={1.5} /><p>ไม่มีคำขอค้าง</p></div>
      {:else}
        <ul class="tlist">
          {#each pendingDcr.slice(0, 6) as d (d.code)}
            <li>
              <button class="trow" on:click={() => go({ tab: 'dcr', ref: d.openChange.refNo })}>
                <span class="tr-ic"><Icon name="file-text" size={16} /></span>
                <span class="tr-main"><span class="tr-t">{d.code} {d.name}</span><span class="tr-d">{d.openChange.refNo}{#if d.openChange.newRev} · ฉบับใหม่ {d.openChange.newRev}{/if}{#if d.openChange.preparedName} · โดย {d.openChange.preparedName}{/if}</span></span>
                <span class="due-pill {d.openChange.status === 'returned' ? 'd-overdue' : 'd-soon'}">{d.openChange.status === 'returned' ? 'ถูกตีกลับ' : 'รออนุมัติ'}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="bx-more" on:click={() => go({ tab: 'dcr' })}>ดูทั้งหมด{pendingDcr.length ? ` ${pendingDcr.length} คำขอ` : ''}</button>
    </section>

    <!-- 5. เอกสารที่ต้องดำเนินการ -->
    <section class="bx">
      <header class="bx-h"><h2>เอกสารไหนต้องจัดการ?</h2>{#if docIssues.length}<span class="due-pill d-overdue">{docIssues.length}</span>{/if}</header>
      {#if !docIssues.length}<div class="empty-state !py-8"><Icon name="circle-check" size={32} stroke={1.5} /><p>ไฟล์ครบ ขึ้นทะเบียนครบ</p></div>
      {:else}
        <ul class="tlist">
          {#each docIssues.slice(0, 6) as d (d.code)}
            <li>
              <button class="trow {d.missing ? 'l-overdue' : ''}" on:click={() => dispatch('open', d.code)}>
                <span class="tr-ic"><Icon name={d.missing ? 'alert-triangle' : 'file-text'} size={16} /></span>
                <span class="tr-main"><span class="tr-t">{d.code} {d.name}</span><span class="tr-d">{d.deptName || d.dept || ''}</span></span>
                <span class="due-pill {d.missing ? 'd-overdue' : 'd-soon'}">{docWhy(d)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="bx-more" on:click={() => go({ tab: 'stat' })}>ดูทั้งหมด (สถานะแต่ละแผนก)</button>
    </section>

    <!-- 6. แก้ไขล่าสุด -->
    <section class="bx">
      <header class="bx-h"><h2>เอกสารที่แก้ไขล่าสุด</h2></header>
      {#if !revised.length}<div class="empty-state !py-8"><Icon name="files" size={32} stroke={1.5} /><p>ยังไม่มีการแก้ไขเอกสารในระบบ</p></div>
      {:else}
        <ul class="tlist">
          {#each revised.slice(0, 6) as d (d.code)}
            <li>
              <button class="trow" on:click={() => dispatch('open', d.code)}>
                <span class="tr-ic"><Icon name="file-text" size={16} /></span>
                <span class="tr-main"><span class="tr-t">{d.code} {d.name}</span><span class="tr-d">{d.versionCount} เวอร์ชัน{#if d.lastAt} · {fmtWhen(d.lastAt)}{/if}{#if d.lastBy} · {d.lastBy}{/if}</span></span>
                <span class="due-pill">#{d.latestVersion}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="bx-more" on:click={() => go({ tab: 'reg' })}>ดูทั้งหมด (ทะเบียนเอกสาร)</button>
    </section>

    <!-- 7. แต่ละแผนก -->
    <section class="bx">
      <header class="bx-h"><h2>เอกสารแต่ละแผนกเสร็จแค่ไหน?</h2></header>
      {#if !deptRows.length}<div class="empty-state !py-8"><Icon name="files" size={32} stroke={1.5} /><p>ยังไม่มีเอกสาร</p></div>
      {:else}
        <ul class="tlist">
          {#each deptRows.slice(0, 7) as r (r.dp)}
            <li>
              <button class="trow brow" on:click={() => go({ tab: 'stat' })}>
                <span class="tr-main">
                  <span class="b-t">{r.name}<small>เสร็จ {r.done}/{r.n}</small></span>
                  <span class="bar"><i class="t-{r.pct === 100 ? 'ok' : r.pct >= 70 ? 'warn' : 'bad'}" style="width:{r.pct}%"></i></span>
                </span>
                <span class="b-pct">{r.pct}%</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="bx-more" on:click={() => go({ tab: 'stat' })}>ดูทั้งหมด</button>
    </section>

    <!-- 8. เอกสารตามหมวด -->
    <section class="bx">
      <header class="bx-h"><h2>เอกสารแต่ละหมวดมีเท่าไร?</h2></header>
      <ul class="tlist">
        {#each cats as c}
          <li><button class="trow crow" on:click={() => go(c.goto)}><span class="tr-ic"><Icon name={c.icon} size={16} /></span><span class="tr-main"><span class="tr-t">{c.label}</span></span><b class="c-n">{c.n}</b></button></li>
        {/each}
        {#each ovCats as g}
          <li><button class="trow crow" on:click={() => go({ tab: 'ov', section: g.key })}><span class="tr-ic"><Icon name={g.icon} size={16} /></span><span class="tr-main"><span class="tr-t">{g.label}</span><span class="tr-d">ข้อมูลองค์กร</span></span><b class="c-n">{g.n}</b></button></li>
        {/each}
      </ul>
      <button class="bx-more" on:click={() => go({ tab: 'reg' })}>ดูทั้งหมด {docs.length} ฉบับ</button>
    </section>
  </div>
</div>

<style>
  .kcards.k6 { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  @media (min-width: 1700px) { .kcards.k6 { grid-template-columns: repeat(6, minmax(0, 1fr)); } }
  @media (max-width: 1100px) { .kcards.k6 { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  @media (max-width: 640px) { .kcards.k6 { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .dgrid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; align-items: start; }
  @media (max-width: 1000px) { .dgrid { grid-template-columns: minmax(0, 1fr); } }
  .dgrid .bx-h h2 { font-size: 15.5px; }
  .trow:disabled { cursor: default; opacity: .6; }
  .trow .stp { flex-shrink: 0; }
  .stp.s-critical { background: #FDECEA; color: var(--danger); }
  .stp.s-warning { background: #FDF3E1; color: var(--warn); }
  .stp.s-pass { background: #E5F5EC; color: var(--ok); }
  .b-no { flex-shrink: 0; width: 46px; font-size: 13px; font-weight: 600; color: var(--brand); }
  .b-t { display: flex; justify-content: space-between; gap: 8px; font-size: 14px; font-weight: 500; color: var(--ink); }
  .b-t small { font-size: 12.5px; font-weight: 400; color: var(--mut); white-space: nowrap; }
  .bar { display: block; height: 8px; border-radius: 999px; background: var(--canvas); overflow: hidden; margin-top: 6px; }
  .bar i { display: block; height: 100%; border-radius: 999px; background: var(--brand-600); }
  .bar i.t-ok { background: var(--ok); }
  .bar i.t-warn { background: var(--warn); }
  .bar i.t-bad { background: var(--danger); }
  .b-pct { flex-shrink: 0; width: 44px; text-align: right; font-size: 14px; font-weight: 600; color: var(--ink); }
  .b-pct.t-bad { color: var(--danger); }
  .c-n { flex-shrink: 0; font-size: 15px; font-weight: 600; color: var(--ink); }
  @media (max-width: 640px) { .b-t small { white-space: normal; text-align: right; } }
</style>
