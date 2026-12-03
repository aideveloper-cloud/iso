<script>
  // สถานะเอกสารแต่ละแผนก (อยู่บนแดชบอร์ด)
  //   เสร็จแล้ว = ขึ้นทะเบียน มีไฟล์ ไม่มีคำขอแก้ไขค้าง · ยังไม่เสร็จ = นอกทะเบียน/ไฟล์หาย/กำลังแก้ไข
  //   ยังไม่ได้เริ่ม = เอกสารที่ต้องทำ (/api/doc-plans) ที่ยังไม่ขึ้นทะเบียน — ขึ้นทะเบียนแล้วนับเป็นเอกสารจริงเอง
  //   เอกสารยกเลิกใช้ไม่นับ · ทะเบียนกรองตามสิทธิ์เห็นเอกสารของผู้ใช้
  import { createEventDispatcher, onMount } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, deptsOf, deptLabel } from './lib/const.js'
  import Icon from './Icon.svelte'
  export let docs = []
  export let me = null
  const dispatch = createEventDispatcher()

  $: canPlan = ['approver', 'admin'].includes(me?.role)
  let plans = [], planErr = ''
  async function loadPlans() {
    try { plans = (await api.docPlans()).items || [] } catch (e) { planErr = 'โหลดเอกสารที่ต้องทำไม่สำเร็จ' }
  }
  onMount(loadPlans)

  const TYPE_ORDER = { QM: 0, QP: 1, WI: 2, FM: 3 }
  function pending(d) {
    if (d.unreg) return 'นอกทะเบียน'
    if (d.missing) return 'ไฟล์หาย'
    if (d.openChange) return `กำลังแก้ไข${d.openChange.refNo ? ' (' + d.openChange.refNo + ')' : ''}`
    return ''
  }
  const typeOf = (code) => (code || '').split('-')[0]
  const sortDocs = (a, b) => (TYPE_ORDER[typeOf(a.code)] ?? 9) - (TYPE_ORDER[typeOf(b.code)] ?? 9) || (a.code || '~').localeCompare(b.code || '~', 'en', { numeric: true })

  $: active = docs.filter((d) => d.docStatus !== 'obsolete')
  $: known = new Set(docs.map((d) => d.code))
  $: openPlans = plans.filter((p) => !p.code || !known.has(p.code))
  $: deptList = [...new Set([...deptsOf(active), ...openPlans.map((p) => p.dept)])]
  $: rows = deptList
    .map((dp) => {
      const list = active.filter((d) => d.dept === dp).sort(sortDocs)
      const done = list.filter((d) => !pending(d))
      const todo = list.filter((d) => pending(d))
      const notStarted = openPlans.filter((p) => p.dept === dp).sort(sortDocs)
      const total = list.length + notStarted.length
      return { dp, name: deptLabel(dp, docs), total, done, todo, notStarted, left: todo.length + notStarted.length, pct: total ? Math.round((done.length / total) * 100) : 0 }
    })
    .filter((r) => r.total)
  $: allDone = rows.reduce((a, r) => a + r.done.length, 0)
  $: allTotal = rows.reduce((a, r) => a + r.total, 0)
  $: allNotStarted = rows.reduce((a, r) => a + r.notStarted.length, 0)

  let openDept = {}
  const toggle = (dp) => (openDept = { ...openDept, [dp]: !openDept[dp] })
  const expandAll = (v) => (openDept = Object.fromEntries(rows.map((r) => [r.dp, v])))
  $: anyOpen = rows.some((r) => openDept[r.dp])

  // ---- เพิ่มเอกสารที่ต้องทำ ----
  let adding = false, fDept = '', fCode = '', fName = '', busy = false, msg = ''
  function startAdd(dp = '') { adding = true; fDept = dp || fDept || DEPTS[0]; fCode = ''; fName = ''; msg = '' }
  async function savePlan() {
    busy = true; msg = ''
    const { ok, body } = await api.docPlanAdd({ dept: fDept, code: fCode, name: fName })
    busy = false
    if (!ok) { msg = body.error || 'บันทึกไม่สำเร็จ'; return }
    msg = `เพิ่ม “${fName}” แล้ว`
    fCode = ''; fName = ''
    openDept = { ...openDept, [fDept]: true }
    loadPlans()
  }
  async function removePlan(p) {
    if (!confirm(`ลบ “${p.code ? p.code + ' ' : ''}${p.name}” ออกจากรายการที่ต้องทำ?`)) return
    const { ok, body } = await api.docPlanRemove(p.id)
    if (!ok) { alert(body.error || 'ลบไม่สำเร็จ'); return }
    loadPlans()
  }
</script>

<div class="sec ds-sec">
  <div class="ds-top">
    <h2 class="!m-0">สถานะเอกสารแต่ละแผนก</h2>
    <span class="flex-1"></span>
    {#if canPlan}<button class="mbtn gh inline-flex items-center gap-1.5" on:click={() => (adding ? (adding = false) : startAdd())}><Icon name={adding ? 'x' : 'plus'} size={14} /> {adding ? 'ปิด' : 'เพิ่มเอกสารที่ต้องทำ'}</button>{/if}
    {#if rows.length}<button class="mbtn gh" on:click={() => expandAll(!anyOpen)}>{anyOpen ? 'ย่อทั้งหมด' : 'ดูรายการทุกแผนก'}</button>{/if}
  </div>
  <p class="mnote !mt-1 !mb-3">
    <b>เสร็จแล้ว</b> = ขึ้นทะเบียน มีไฟล์ ไม่มีคำขอแก้ไขค้าง · <b>ยังไม่ได้เริ่ม</b> = เอกสารที่ต้องทำแต่ยังไม่ขึ้นทะเบียน (ขึ้นทะเบียนแล้วย้ายไปนับเอง)
  </p>

  {#if adding}
    <div class="ds-add">
      <select bind:value={fDept} aria-label="แผนก">
        {#each [...new Set([...DEPTS, ...deptList])] as dp}<option value={dp}>{deptLabel(dp, docs)}</option>{/each}
      </select>
      <input class="ds-code" placeholder="รหัส (ถ้ามี) เช่น WI-PD-07" maxlength="40" bind:value={fCode} />
      <input class="ds-nm" placeholder="ชื่อเอกสาร" maxlength="200" bind:value={fName} on:keydown={(e) => e.key === 'Enter' && fName.trim() && savePlan()} />
      <button class="mbtn inline-flex items-center gap-1.5" disabled={busy || !fName.trim()} on:click={savePlan}><Icon name="save" size={14} /> เพิ่ม</button>
    </div>
    {#if msg}<div class="ov-msg">{msg}</div>{/if}
  {/if}
  {#if planErr}<div class="merr"><span>{planErr}</span></div>{/if}

  {#if !rows.length}
    <div class="empty-state !py-6"><Icon name="files" size={34} stroke={1.5} /><p>ยังไม่มีเอกสารในระบบ</p></div>
  {:else}
    <div class="ds-sum">
      <b>เสร็จแล้ว {allDone} / {allTotal}</b> <span class="mut">ฉบับ ({allTotal ? Math.round((allDone / allTotal) * 100) : 0}%){#if allNotStarted}{' · '}ยังไม่ได้เริ่ม {allNotStarted}{/if}</span>
    </div>
    <div class="ds-list">
      {#each rows as r (r.dp)}
        <div class="ds-card {r.pct === 100 ? 'full' : ''}">
          <button type="button" class="ds-head" aria-expanded={!!openDept[r.dp]} on:click={() => toggle(r.dp)}>
            <span class="ds-name">{r.name}</span>
            <span class="ds-bar" aria-hidden="true"><span style="width:{r.pct}%"></span></span>
            <span class="ds-num"><b>{r.done.length}</b>/{r.total}</span>
            <span class="ds-state">{#if r.pct === 100}<Icon name="circle-check" size={16} /> ครบ{:else}เหลือ {r.left}{/if}</span>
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
                {:else}<p class="mut text-[12px] m-0">— ไม่มี —</p>{/each}
                <div class="ds-sub todo">ยังไม่ได้เริ่ม ({r.notStarted.length})</div>
                {#each r.notStarted as p (p.id)}
                  <div class="ds-doc ds-plan"><span class="todo"><Icon name="minus" size={14} /></span>{#if p.code}<b>{p.code}</b>{/if} {p.name}
                    {#if canPlan}<button class="ov-mini danger ds-del" title="ลบออกจากรายการที่ต้องทำ" on:click={() => removePlan(p)}><Icon name="x" size={12} /></button>{/if}
                  </div>
                {:else}<p class="mut text-[12px] m-0">— ไม่มี —</p>{/each}
                {#if canPlan}<button class="ds-addlink" on:click={() => startAdd(r.dp)}><Icon name="plus" size={12} /> เพิ่มเอกสารที่ต้องทำของ {r.name}</button>{/if}
              </div>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .ds-top { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .ds-sum { margin-bottom: 10px; }
  .ds-add { display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 8px; }
  .ds-add select, .ds-add input { padding: 8px 10px; border: 1px solid #d8dde7; border-radius: 8px; font: inherit; font-size: 13px; min-width: 0; background: #fff; }
  .ds-code { flex: 0 0 200px; }
  .ds-nm { flex: 1 1 220px; }
  .ds-list { display: flex; flex-direction: column; gap: 8px; }
  .ds-card { background: #fff; border: 1px solid #e5e8ef; border-radius: 12px; overflow: hidden; }
  .ds-head { width: 100%; display: grid; grid-template-columns: minmax(120px, 200px) 1fr auto 74px 16px; align-items: center; gap: 12px; padding: 12px 14px; background: none; border: 0; cursor: pointer; text-align: left; font: inherit; color: inherit; }
  .ds-head:hover { background: #f6f8fc; }
  .ds-name { font-weight: 600; }
  .ds-bar { height: 10px; border-radius: 99px; background: #eef1f6; overflow: hidden; }
  .ds-bar span { display: block; height: 100%; background: #f0a63a; border-radius: 99px; }
  .full .ds-bar span { background: #2f9e5b; }
  .ds-num { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .ds-state { font-size: 12px; color: #b26a00; white-space: nowrap; display: inline-flex; align-items: center; gap: 4px; }
  .full .ds-state { color: #2f9e5b; }
  .ds-body { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; padding: 4px 14px 14px; border-top: 1px solid #e5e8ef; }
  .ds-sub { font-size: 12px; font-weight: 600; margin: 10px 0 6px; }
  .ds-sub.ok, .ds-doc .ok { color: #2f9e5b; }
  .ds-sub.warn, .ds-doc .warn { color: #b26a00; }
  .ds-sub.todo, .ds-doc .todo { color: #6b7488; }
  .ds-doc { display: flex; align-items: baseline; gap: 6px; width: 100%; text-align: left; background: none; border: 0; padding: 4px 6px; border-radius: 6px; cursor: pointer; font: inherit; font-size: 13px; color: inherit; }
  .ds-doc:hover { background: #f1f4fa; }
  .ds-plan { cursor: default; color: #4a5368; }
  .ds-plan:hover { background: none; }
  .ds-doc b { white-space: nowrap; }
  .ds-del { margin-left: auto; align-self: center; }
  .ds-why { margin-left: auto; font-size: 11px; color: #b26a00; background: #fff4e0; border-radius: 99px; padding: 1px 8px; white-space: nowrap; }
  .ds-addlink { margin-top: 6px; background: none; border: 0; color: #1d3f7a; font: inherit; font-size: 12px; cursor: pointer; display: inline-flex; align-items: center; gap: 4px; padding: 2px 6px; }
  .ds-addlink:hover { text-decoration: underline; }
  @media (max-width: 860px) {
    .ds-head { grid-template-columns: 1fr auto 16px; row-gap: 6px; }
    .ds-bar { grid-column: 1 / -1; grid-row: 2; }
    .ds-state { display: none; }
    .ds-body { grid-template-columns: 1fr; gap: 0; }
    .ds-code { flex: 1 1 100%; }
  }
</style>
