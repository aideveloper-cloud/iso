<script>
  // หน้าหลัก (แดชบอร์ด): ตัวเลขสรุป 4 ใบ → งานของฉัน (ตารางเดียว เรียงด่วนก่อน) → ลิงก์ที่ใช้บ่อย
  // ข้อมูลงานชุดเดียวกับกระดิ่ง (/api/notify)
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import Icon from './Icon.svelte'
  export let me = null
  export let refresh = 0
  export let pendingAcks = 0
  export let links = []
  const dispatch = createEventDispatcher()

  const KIND = {
    form: ['แบบฟอร์ม', 'clipboard-list'], ack: ['รับทราบเอกสาร', 'circle-check'], dcr: ['คำขอแก้ไขเอกสาร', 'file-text'],
    capa: ['CAR / PAR', 'flag'], qc: ['ตรวจ QC', 'badge-check'], kpi: ['KPI', 'target'], risk: ['ความเสี่ยง', 'shield-alert'],
    cal: ['สอบเทียบ', 'gauge'], sup: ['ผู้ขาย', 'truck'], train: ['อบรม', 'graduation-cap'], ia: ['ตรวจติดตามภายใน', 'list-checks'],
    mr: ['ทบทวนฝ่ายบริหาร', 'building'], copy: ['สำเนาเอกสาร', 'files'], ai: ['ผู้ช่วย AI', 'message'],
  }
  const LV = { overdue: 0, soon: 1, todo: 2 }
  const LV_LABEL = { overdue: 'เลยกำหนด', soon: 'ใกล้ครบกำหนด', todo: 'รอดำเนินการ' }
  const PAGE = 10

  let data = null, err = ''
  let carOpen = null // จำนวน CAR/PAR ที่ยังไม่ปิด (ทั้งระบบ)
  async function load() {
    try {
      data = await api.notify(); if (data.error) throw new Error(data.error); err = ''
      if (data.items.some((x) => !x.seen)) { data = { ...data, items: data.items.map((x) => ({ ...x, fresh: !x.seen })) }; api.notifySeen().then(() => dispatch('seen')).catch(() => {}) }
    }
    catch (e) { err = 'โหลดงานไม่สำเร็จ: ' + e.message }
    try { const xs = await api.actions(); carOpen = Array.isArray(xs) ? xs.filter((a) => ['open', 'in_progress', 'verify'].includes(a.status)).length : null } catch (e) { carOpen = null }
  }
  onMount(load)
  $: refresh, load()

  let level = ''
  let all = false
  $: items = (data?.items || []).slice().sort((a, b) => LV[a.level] - LV[b.level] || (a.due || '9').localeCompare(b.due || '9'))
  $: count = { overdue: items.filter((x) => x.level === 'overdue').length, soon: items.filter((x) => x.level === 'soon').length, todo: items.filter((x) => x.level === 'todo').length }
  $: acks = Math.max(pendingAcks || 0, items.filter((x) => x.kind === 'ack').length)
  $: shown = level ? items.filter((x) => x.level === level) : items
  $: visible = all ? shown : shown.slice(0, PAGE)

  function go(it) { dispatch('goto', { tab: it.tab, ref: it.ref, kind: it.kind }) }
  function pick(l) { level = level === l ? '' : l; all = false; document.querySelector('.my-tasks')?.scrollIntoView({ behavior: 'smooth', block: 'start' }) }
  const hello = () => { const h = new Date().getHours(); return h < 12 ? 'สวัสดีตอนเช้า' : h < 17 ? 'สวัสดีตอนบ่าย' : 'สวัสดีตอนเย็น' }
  const thDate = (d) => { if (!d) return ''; const t = new Date(d); return isNaN(t) ? d : t.toLocaleDateString('th-TH', { day: 'numeric', month: 'short' }) }
</script>

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">{hello()} คุณ{me?.name || ''}</h1>
      <p class="pg-sub">
        {#if !data && !err}กำลังโหลดงาน…
        {:else if items.length}มีงานรอคุณ <b>{items.length}</b> รายการ{#if count.overdue} · เลยกำหนด <b class="text-danger">{count.overdue}</b>{/if}
        {:else}ไม่มีงานค้าง{/if}
      </p>
    </div>
  </div>

  <div class="kcards">
    <button class="kcard k-red {level === 'overdue' ? 'on' : ''}" on:click={() => pick('overdue')} disabled={!data}>
      <span class="kc-ic"><Icon name="alert-triangle" size={18} /></span><b>{data ? count.overdue : '–'}</b><span>งานเลยกำหนด</span>
    </button>
    <button class="kcard k-amber {level === 'soon' ? 'on' : ''}" on:click={() => pick('soon')} disabled={!data}>
      <span class="kc-ic"><Icon name="clock" size={18} /></span><b>{data ? count.soon : '–'}</b><span>ใกล้ครบกำหนด</span>
    </button>
    <button class="kcard" on:click={() => dispatch('goto', { tab: 'act' })}>
      <span class="kc-ic"><Icon name="flag" size={18} /></span><b>{carOpen ?? '–'}</b><span>CAR / PAR ยังไม่ปิด</span>
    </button>
    <button class="kcard" on:click={() => dispatch('goto', { tab: 'ack' })}>
      <span class="kc-ic"><Icon name="circle-check" size={18} /></span><b>{data ? acks : '–'}</b><span>เอกสารรอรับทราบ</span>
    </button>
  </div>

  <div class="dash-cols {links?.length ? '' : 'one'}">
    <section class="bx my-tasks">
      <header class="bx-h">
        <h2>งานของฉัน</h2>
        {#if items.length}
          <div class="seg" role="tablist" aria-label="กรองตามความด่วน">
            <button role="tab" aria-selected={level === ''} class:on={level === ''} on:click={() => { level = ''; all = false }}>ทั้งหมด {items.length}</button>
            {#each ['overdue', 'soon', 'todo'] as l}
              {#if count[l]}<button role="tab" aria-selected={level === l} class:on={level === l} on:click={() => { level = l; all = false }}>{LV_LABEL[l]} {count[l]}</button>{/if}
            {/each}
          </div>
        {/if}
      </header>

      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>
      {:else if !data}<div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !shown.length}
        <div class="empty-state !py-12"><Icon name="circle-check" size={40} stroke={1.5} /><p>{level ? 'ไม่มีงานในกลุ่มนี้' : 'ไม่มีงานค้าง งานใหม่จะขึ้นที่นี่และที่กระดิ่ง'}</p></div>
      {:else}
        <ul class="tlist">
          {#each visible as it}
            <li>
              <button class="trow l-{it.level}" on:click={() => go(it)}>
                <span class="tr-ic"><Icon name={(KIND[it.kind] || [])[1] || 'file-text'} size={17} /></span>
                <span class="tr-main">
                  <span class="tr-t">{#if it.fresh}<span class="new-tag">ใหม่</span> {/if}{it.title}</span>
                  <span class="tr-d">{(KIND[it.kind] || [it.kind])[0]}{#if it.ref} · {it.ref}{/if}{#if it.detail} · {it.detail}{/if}</span>
                </span>
                <span class="tr-due">
                  {#if it.due}<span class="due-pill d-{it.level}">{it.level === 'overdue' ? 'เลย ' : ''}{thDate(it.due)}</span>
                  {:else}<span class="due-pill d-{it.level}">{LV_LABEL[it.level] || ''}</span>{/if}
                </span>
                <Icon name="chevron-right" size={16} />
              </button>
            </li>
          {/each}
        </ul>
        {#if shown.length > PAGE}
          <button class="bx-more" on:click={() => (all = !all)}>{all ? 'แสดงน้อยลง' : `ดูทั้งหมด ${shown.length} รายการ`}</button>
        {/if}
      {/if}
    </section>

    {#if links?.length}
      <aside class="bx side-card">
        <header class="bx-h"><h2>ลิงก์ที่ใช้บ่อย</h2></header>
        <ul class="llist">
          {#each links as l}
            <li><a href={l.url} target="_blank" rel="noopener noreferrer"><Icon name="file-spreadsheet" size={16} /><span>{l.title}</span><Icon name="external-link" size={13} /></a></li>
          {/each}
        </ul>
      </aside>
    {/if}
  </div>
</div>
