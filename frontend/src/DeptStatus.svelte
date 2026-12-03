<script>
  // สถานะเอกสารแต่ละแผนก — แสดงว่าเอกสารไหนเสร็จแล้ว (ขึ้นทะเบียน มีไฟล์ ไม่มีคำขอแก้ไขค้าง) และไหนยังไม่เสร็จพร้อมเหตุผล
  // คำนวณจากทะเบียนเอกสารที่ผู้ใช้เห็น (/api/docs กรองสิทธิ์ตามแผนกแล้ว) · เอกสารยกเลิกใช้ไม่นับ
  import { createEventDispatcher } from 'svelte'
  import { deptsOf, deptLabel } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let docs = []
  const dispatch = createEventDispatcher()

  const TYPE_ORDER = { QM: 0, QP: 1, WI: 2, FM: 3 }
  function pending(d) {
    if (d.unreg) return 'นอกทะเบียน'
    if (d.missing) return 'ไฟล์หาย'
    if (d.openChange) return `กำลังแก้ไข${d.openChange.refNo ? ' (' + d.openChange.refNo + ')' : ''}`
    return ''
  }
  const sortDocs = (a, b) => (TYPE_ORDER[a.type] ?? 9) - (TYPE_ORDER[b.type] ?? 9) || a.code.localeCompare(b.code, 'en', { numeric: true })

  $: active = docs.filter((d) => d.docStatus !== 'obsolete')
  $: rows = deptsOf(active)
    .map((dp) => {
      const list = active.filter((d) => d.dept === dp).sort(sortDocs)
      const done = list.filter((d) => !pending(d))
      const todo = list.filter((d) => pending(d))
      return { dp, name: deptLabel(dp, docs), total: list.length, done, todo, pct: list.length ? Math.round((done.length / list.length) * 100) : 0 }
    })
    .filter((r) => r.total)
  $: allDone = rows.reduce((a, r) => a + r.done.length, 0)
  $: allTotal = rows.reduce((a, r) => a + r.total, 0)

  let openDept = {}
  const toggle = (dp) => (openDept = { ...openDept, [dp]: !openDept[dp] })
  const expandAll = (v) => (openDept = Object.fromEntries(rows.map((r) => [r.dp, v])))
  $: anyOpen = rows.some((r) => openDept[r.dp])
</script>

<div class="cat-head">
  <h2 class="cat-title inline-flex items-center gap-2"><Icon name="list-checks" size={20} /> สถานะเอกสารแต่ละแผนก</h2>
  <p class="cat-desc">เอกสารที่เสร็จแล้ว = ขึ้นทะเบียนแล้ว มีไฟล์ และไม่มีคำขอแก้ไขค้าง · คลิกแผนกเพื่อดูรายการ คลิกเอกสารเพื่อเปิด</p>
</div>

{#if !rows.length}
  <div class="empty-state"><Icon name="files" size={38} stroke={1.5} /><p>ยังไม่มีเอกสารที่คุณเห็นในระบบ</p></div>
{:else}
  <div class="ds-sum">
    <div><b>เสร็จแล้ว {allDone} / {allTotal}</b> <span class="mut">ฉบับ ({allTotal ? Math.round((allDone / allTotal) * 100) : 0}%)</span></div>
    <button class="mbtn gh" on:click={() => expandAll(!anyOpen)}>{anyOpen ? 'ย่อทั้งหมด' : 'ดูรายการทุกแผนก'}</button>
  </div>
  <div class="ds-list">
    {#each rows as r (r.dp)}
      <div class="ds-card {r.pct === 100 ? 'full' : ''}">
        <button type="button" class="ds-head" aria-expanded={!!openDept[r.dp]} on:click={() => toggle(r.dp)}>
          <span class="ds-name">{r.name}</span>
          <span class="ds-bar" aria-hidden="true"><span style="width:{r.pct}%"></span></span>
          <span class="ds-num"><b>{r.done.length}</b>/{r.total}</span>
          <span class="ds-state">{#if r.pct === 100}<Icon name="circle-check" size={16} /> ครบ{:else}ค้าง {r.todo.length}{/if}</span>
          <Icon name={openDept[r.dp] ? 'chevron-up' : 'chevron-down'} size={16} />
        </button>
        {#if openDept[r.dp]}
          <div class="ds-body">
            <div>
              <div class="ds-sub ok">เสร็จแล้ว ({r.done.length})</div>
              {#each r.done as d (d.code)}
                <button type="button" class="ds-doc" on:click={() => dispatch('open', d.code)}><span class="ok"><Icon name="check" size={14} /></span><b>{d.code}</b> {d.name}</button>
              {:else}<p class="mut text-[12px] m-0">— ยังไม่มี —</p>{/each}
            </div>
            <div>
              <div class="ds-sub warn">ยังไม่เสร็จ ({r.todo.length})</div>
              {#each r.todo as d (d.code)}
                <button type="button" class="ds-doc" on:click={() => dispatch('open', d.code)}><span class="warn"><Icon name="clock" size={14} /></span><b>{d.code}</b> {d.name} <span class="ds-why">{pending(d)}</span></button>
              {:else}<p class="mut text-[12px] m-0">— ไม่มี ครบทุกฉบับ —</p>{/each}
            </div>
          </div>
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .ds-sum { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 10px; flex-wrap: wrap; }
  .ds-list { display: flex; flex-direction: column; gap: 8px; }
  .ds-card { background: var(--card, #fff); border: 1px solid var(--line, #e5e8ef); border-radius: 12px; overflow: hidden; }
  .ds-head { width: 100%; display: grid; grid-template-columns: minmax(120px, 200px) 1fr auto 70px 16px; align-items: center; gap: 12px; padding: 12px 14px; background: none; border: 0; cursor: pointer; text-align: left; font: inherit; color: inherit; }
  .ds-head:hover { background: #f6f8fc; }
  .ds-name { font-weight: 600; }
  .ds-bar { height: 10px; border-radius: 99px; background: #eef1f6; overflow: hidden; }
  .ds-bar span { display: block; height: 100%; background: #f0a63a; border-radius: 99px; }
  .full .ds-bar span { background: #2f9e5b; }
  .ds-num { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .ds-state { font-size: 12px; color: #b26a00; white-space: nowrap; display: inline-flex; align-items: center; gap: 4px; }
  .full .ds-state { color: #2f9e5b; }
  .ds-body { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; padding: 4px 14px 14px; border-top: 1px solid var(--line, #e5e8ef); }
  .ds-sub { font-size: 12px; font-weight: 600; margin: 10px 0 6px; }
  .ds-sub.ok, .ds-doc .ok { color: #2f9e5b; }
  .ds-sub.warn, .ds-doc .warn { color: #b26a00; }
  .ds-doc { display: flex; align-items: baseline; gap: 6px; width: 100%; text-align: left; background: none; border: 0; padding: 4px 6px; border-radius: 6px; cursor: pointer; font: inherit; font-size: 13px; color: inherit; }
  .ds-doc:hover { background: #f1f4fa; }
  .ds-doc b { white-space: nowrap; }
  .ds-why { margin-left: auto; font-size: 11px; color: #b26a00; background: #fff4e0; border-radius: 99px; padding: 1px 8px; white-space: nowrap; }
  @media (max-width: 860px) {
    .ds-head { grid-template-columns: 1fr auto 16px; row-gap: 6px; }
    .ds-bar { grid-column: 1 / -1; grid-row: 2; }
    .ds-state { display: none; }
    .ds-body { grid-template-columns: 1fr; gap: 0; }
  }
</style>
