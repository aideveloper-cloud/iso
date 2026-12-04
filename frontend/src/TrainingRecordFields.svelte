<script>
  // ช่องกรอก "บันทึกการอบรม" (อบรมภายนอก, OJT, ใบรับรอง — นอก FM-HR-008) ใช้ทั้งในแผงพนักงาน (คนเดียว) และแผงบันทึกหลายคน
  //   เรียก save() จากผู้ใช้คอมโพเนนต์ (bind:this) → ส่ง event 'saved' พร้อมจำนวนคน
  import { createEventDispatcher, tick } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import Icon from './Icon.svelte'

  export let reqs = [] // ข้อกำหนดทั้งหมด (ใช้เฉพาะชนิดหลักสูตร)
  export let employees = [] // รายชื่อจาก matrix (มี cells)
  export let preset = {} // { reqId, empCodes }
  export let pick = true // false = บันทึกให้คนที่กำหนดไว้แล้ว (ไม่ต้องเลือกผู้เข้าอบรม)
  export let busy = false
  const dispatch = createEventDispatcher()

  const today = () => new Date(Date.now() + 7 * 3600e3).toISOString().slice(0, 10)
  let rec = { reqId: preset.reqId ?? '', course: '', date: today(), result: 'ผ่าน', refNo: '', note: '', empCodes: [...(preset.empCodes || [])] }
  let more = false, pq = '', pdept = '', err = {}, formErr = ''
  let courseEl, dateEl, pickEl

  $: courses = reqs.filter((r) => r.kind === 'course')
  $: needle = pq.trim().toLowerCase()
  $: shown = employees.filter((e) => (!pdept || e.dept === pdept) && (!needle || [e.name, e.code, e.position].some((s) => (s || '').toLowerCase().includes(needle))))
  $: missingFor = rec.reqId ? employees.filter((e) => { const c = e.cells[rec.reqId]; return c && c.status !== 'met' }) : []
  const nameOf = (code) => employees.find((e) => e.code === code)?.name || code

  function toggle(code) { rec.empCodes = rec.empCodes.includes(code) ? rec.empCodes.filter((c) => c !== code) : [...rec.empCodes, code]; err.emp = '' }
  function addAll(list) { rec.empCodes = [...new Set([...rec.empCodes, ...list.map((e) => e.code)])]; err.emp = '' }

  export async function save() {
    err = {}; formErr = ''
    if (!rec.reqId && !rec.course.trim()) err.course = 'ระบุชื่อหลักสูตร หรือเลือกข้อกำหนด'
    if (!rec.date) err.date = 'ระบุวันที่อบรม'
    else if (rec.date > today()) err.date = 'วันที่อบรมต้องไม่อยู่ในอนาคต'
    if (!rec.empCodes.length) err.emp = 'เลือกผู้เข้าอบรมอย่างน้อย 1 คน'
    if (err.course || err.date || err.emp) {
      await tick()
      ;(err.course ? courseEl : err.date ? dateEl : pickEl)?.focus()
      return
    }
    busy = true
    const r = await api.trainingRecord({ empCodes: rec.empCodes, reqId: rec.reqId ? +rec.reqId : null, course: rec.course.trim(), date: rec.date, result: rec.result, refNo: rec.refNo, note: rec.note })
    busy = false
    if (!r.ok) { formErr = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    dispatch('saved', { count: r.body.count })
  }
</script>

<label class="fld"><span class="fl">ตามข้อกำหนด</span>
  <select bind:value={rec.reqId} on:change={() => (err.course = '')}>
    <option value="">— ไม่ผูกกับข้อกำหนด (ระบุหลักสูตรเอง) —</option>
    {#each courses as r}<option value={r.id}>{r.title}</option>{/each}
  </select>
</label>
<label class="fld"><span class="fl">ชื่อหลักสูตร {#if !rec.reqId}<em>*</em>{/if}</span>
  <input bind:this={courseEl} bind:value={rec.course} on:input={() => (err.course = '')} aria-invalid={!!err.course} placeholder={rec.reqId ? 'เว้นว่างได้ — ใช้ชื่อข้อกำหนด' : 'เช่น อบรมความปลอดภัยเครื่องจักร (ภายนอก)'} />
  {#if err.course}<span class="ferr">{err.course}</span>{/if}
</label>
<div class="fgrid">
  <label class="fld"><span class="fl">วันที่อบรม <em>*</em></span>
    <input bind:this={dateEl} type="date" max={today()} bind:value={rec.date} on:input={() => (err.date = '')} aria-invalid={!!err.date} />
    {#if err.date}<span class="ferr">{err.date}</span>{/if}
  </label>
  <div class="fld"><span class="fl">ผล</span>
    <div class="seg w-full">
      <button type="button" class="r-pass" class:on={rec.result === 'ผ่าน'} on:click={() => (rec.result = 'ผ่าน')}>ผ่าน</button>
      <button type="button" class="r-fail" class:on={rec.result === 'ไม่ผ่าน'} on:click={() => (rec.result = 'ไม่ผ่าน')}>ไม่ผ่าน</button>
    </div>
  </div>
</div>

{#if pick}
  <div class="fld"><span class="fl">ผู้เข้าอบรม <em>*</em> · เลือกแล้ว {rec.empCodes.length} คน</span>
    {#if rec.empCodes.length}
      <div class="tr-picked">{#each rec.empCodes as c}<button type="button" on:click={() => toggle(c)} title="เอาออก">{nameOf(c)} <Icon name="x" size={12} /></button>{/each}</div>
    {/if}
    <div class="tr-ptools">
      <input bind:this={pickEl} bind:value={pq} placeholder="ค้นชื่อ/รหัส" aria-label="ค้นหาผู้เข้าอบรม" aria-invalid={!!err.emp} />
      <select bind:value={pdept} aria-label="แผนก"><option value="">ทุกแผนก</option>{#each DEPTS as d}<option value={d}>{DEPTNAME[d]}</option>{/each}</select>
    </div>
    <div class="tr-plist">
      {#each shown as e (e.code)}
        <label class:on={rec.empCodes.includes(e.code)}><input type="checkbox" checked={rec.empCodes.includes(e.code)} on:change={() => toggle(e.code)} /> <span>{e.name}</span><small>{e.code} · {DEPTNAME[e.dept] || e.dept}</small></label>
      {:else}<p class="fh !m-2">ไม่พบพนักงาน</p>{/each}
    </div>
    <div class="tr-pact">
      {#if missingFor.length}<button type="button" class="more-tg" on:click={() => addAll(missingFor)}>+ เลือกคนที่ยังขาดข้อนี้ ({missingFor.length})</button>{/if}
      {#if shown.length && shown.length < employees.length}<button type="button" class="more-tg" on:click={() => addAll(shown)}>+ เลือกทั้งหมดที่แสดง ({shown.length})</button>{/if}
      {#if rec.empCodes.length}<button type="button" class="more-tg" on:click={() => (rec.empCodes = [])}>ล้าง</button>{/if}
    </div>
    {#if err.emp}<span class="ferr">{err.emp}</span>{/if}
  </div>
{/if}

<button type="button" class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (เลขที่ใบรับรอง หมายเหตุ)'}</button>
{#if more}
  <label class="fld"><span class="fl">เลขที่ใบรับรอง/อ้างอิง</span><input bind:value={rec.refNo} /></label>
  <label class="fld"><span class="fl">หมายเหตุ</span><textarea rows="2" bind:value={rec.note} placeholder="เช่น อบรมโดยสถาบันภายนอก, OJT ที่หน้างาน"></textarea></label>
{/if}
{#if formErr}<div class="merr">{formErr}</div>{/if}

<style>
  .tr-picked { display: flex; flex-wrap: wrap; gap: 6px; }
  .tr-picked button { display: inline-flex; align-items: center; gap: 4px; border: 0; border-radius: 999px; padding: 3px 10px; background: var(--brand-light); color: var(--brand); font: inherit; font-size: 12.5px; cursor: pointer; }
  .tr-ptools { display: flex; gap: 8px; }
  .tr-ptools input, .tr-ptools select { flex: 1 1 0; min-width: 0; }
  .tr-plist { max-height: 210px; overflow-y: auto; border: 1px solid var(--line); border-radius: 10px; }
  .tr-plist label { display: grid; grid-template-columns: auto 1fr; column-gap: 8px; align-items: center; padding: 7px 10px; font-size: 13.5px; cursor: pointer; border-bottom: 1px solid var(--line); }
  .tr-plist label:last-child { border-bottom: 0; }
  .tr-plist label.on { background: var(--brand-light); }
  .tr-plist input { width: 16px !important; height: 16px !important; padding: 0 !important; grid-row: 1 / 3; margin: 0; }
  .tr-plist small { grid-column: 2; font-size: 12px; color: var(--mut); }
  .tr-pact { display: flex; gap: 14px; flex-wrap: wrap; }
</style>
