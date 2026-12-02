<script>
  // หน้าแรก "งานของฉัน" — เปิดมาเห็นทันทีว่าต้องทำอะไร (ข้อมูลชุดเดียวกับกระดิ่ง /api/notify) + ปุ่มลัดตามบทบาท
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import Icon from './Icon.svelte'
  export let me = null
  export let refresh = 0
  export let pendingAcks = 0
  const dispatch = createEventDispatcher()

  const KIND = { dcr: 'DCR', form: 'แบบฟอร์ม', ack: 'รับทราบ', capa: 'CAR/PAR', mr: 'ทบทวนฯ', ia: 'ตรวจติดตาม', kpi: 'KPI', risk: 'ความเสี่ยง', cal: 'สอบเทียบ', sup: 'ผู้ขาย', qc: 'QC', copy: 'สำเนาเอกสาร', train: 'อบรม', ai: 'ผู้ช่วย AI' }
  const LEVEL = { overdue: 'เลยกำหนด', soon: 'ใกล้ครบกำหนด', todo: 'รอดำเนินการ' }

  let data = null, err = ''
  async function load() {
    try {
      data = await api.notify(); if (data.error) throw new Error(data.error); err = ''
      if (data.items.some((x) => !x.seen)) { data = { ...data, items: data.items.map((x) => ({ ...x, fresh: !x.seen })) }; api.notifySeen().then(() => dispatch('seen')).catch(() => {}) }
    }
    catch (e) { err = 'โหลดงานไม่สำเร็จ: ' + e.message }
  }
  onMount(load)
  $: refresh, load()

  $: items = data?.items || []
  $: groups = ['overdue', 'soon', 'todo'].map((l) => [l, items.filter((x) => x.level === l)]).filter(([, xs]) => xs.length)
  $: writer = me && me.role !== 'viewer'
  $: approver = ['approver', 'admin'].includes(me?.role)

  // ปุ่มลัด: งานที่ทำบ่อยที่สุดก่อน · ดูอย่างเดียวเห็นเฉพาะการค้น/อ่านเอกสาร
  $: quick = [
    writer && { tab: 'forms', icon: 'clipboard-list', label: 'กรอกแบบฟอร์ม', sub: 'ใบแจ้งซ่อม ใบสั่งผลิต ใบขอซื้อ ฯลฯ' },
    writer && { tab: 'qc', icon: 'badge-check', label: 'ตรวจสอบคุณภาพ (QC)', sub: 'สร้างใบตรวจ บันทึกผลต่อ Lot' },
    writer && { tab: 'act', icon: 'flag', label: 'แจ้งปัญหา / CAR', sub: 'เปิดใบขอแก้ไขและป้องกัน' },
    { tab: 'ack', icon: 'circle-check', label: 'รับทราบเอกสาร', sub: pendingAcks ? `รอรับทราบ ${pendingAcks} ฉบับ` : 'ไม่มีค้าง' },
    { tab: 'proc', icon: 'book-open', label: 'อ่านวิธีปฏิบัติงาน', sub: 'QP · WI · เอกสารแนบ' },
    approver && { tab: 'dash', icon: 'dashboard', label: 'ภาพรวมระบบ', sub: 'ความพร้อมรับการตรวจ และสถิติเอกสาร' },
  ].filter(Boolean)

  function go(it) { dispatch('goto', { tab: it.tab, ref: it.ref, kind: it.kind }) }
  const hello = () => { const h = new Date().getHours(); return h < 12 ? 'สวัสดีตอนเช้า' : h < 17 ? 'สวัสดีตอนบ่าย' : 'สวัสดีตอนเย็น' }
</script>

<div class="cat-head">
  <h2 class="cat-title inline-flex items-center gap-2"><Icon name="bell" size={20} /> {hello()} คุณ{me?.name || ''}</h2>
  <p class="cat-desc">
    {#if !data}กำลังโหลดงาน…
    {:else if items.length}มีงานรอคุณ <b>{items.length}</b> รายการ{#if data.overdue} · <b class="text-danger">เลยกำหนด {data.overdue}</b>{/if} — คลิกเพื่อไปทำได้เลย
    {:else}ไม่มีงานค้าง 🎉{/if}
  </p>
</div>

<div class="home-quick">
  {#each quick as q}
    <button class="home-q" on:click={() => go(q)}>
      <span class="home-qi"><Icon name={q.icon} size={22} /></span>
      <span class="min-w-0"><b>{q.label}</b><small>{q.sub}</small></span>
    </button>
  {/each}
</div>

<section class="sec mt-4">
  <h2 class="!mb-2">งานของฉัน</h2>
  {#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>
  {:else if !data}<div class="loadwrap !py-6"><span class="spin"></span></div>
  {:else if !items.length}
    <div class="empty-state !py-8"><Icon name="circle-check" size={34} stroke={1.5} /><p>ไม่มีงานค้าง — งานใหม่จะขึ้นที่นี่และที่กระดิ่งด้านบน</p></div>
  {:else}
    {#each groups as [lvl, xs]}
      <div class="bell-sec l-{lvl}">{LEVEL[lvl]} ({xs.length})</div>
      {#each xs as it}
        <button class="bell-item home-item" on:click={() => go(it)}>
          <span class="bell-kind">{KIND[it.kind] || it.kind}</span>
          <span class="min-w-0 flex-1">
            <span class="block font-semibold text-[14px] leading-snug">{#if it.fresh}<span class="new-tag">ใหม่</span> {/if}{it.title}</span>
            <span class="block mut text-[12px]">{[it.ref, it.detail].filter(Boolean).join(' · ')}</span>
          </span>
          {#if it.due}<span class="text-[12px] whitespace-nowrap {lvl === 'overdue' ? 'text-danger font-bold' : 'mut'}">{it.due}</span>{/if}
          <Icon name="chevrons-right" size={16} />
        </button>
      {/each}
    {/each}
  {/if}
</section>
