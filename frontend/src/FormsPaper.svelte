<script context="module">
  // แผ่นแบบฟอร์มสำหรับกรอก/ดู (ใช้ใน FormsRecord) + ตัวช่วยที่ใช้ร่วมกัน
  export const STATUS = {
    draft: 'ร่าง', approve: 'รออนุมัติ', approved: 'อนุมัติแล้ว',
    returned: 'ตีกลับ', cancelled: 'ยกเลิก', imported: 'นำเข้าจากเอกสารเดิม', superseded: 'ถูกแทนที่',
  }
  const MONTHS = ['', 'ม.ค.', 'ก.พ.', 'มี.ค.', 'เม.ย.', 'พ.ค.', 'มิ.ย.', 'ก.ค.', 'ส.ค.', 'ก.ย.', 'ต.ค.', 'พ.ย.', 'ธ.ค.']
  export const thDate = (iso) => {
    if (!iso || !iso.includes('-')) return iso || '—'
    const [y, m, d] = iso.slice(0, 10).split('-')
    return `${Number(d)} ${MONTHS[Number(m)] || ''} ${Number(y) + 543}`
  }
  export const tkey = (sec) => sec.key || 'participants'
  export function blankRow(sec) { return Object.fromEntries((sec.columns || []).map((c) => [c.key, c.type === 'check' ? false : ''])) }
  export function blankFrom(sc) {
    const d = {}
    for (const f of sc.header_fields || []) {
      if (f.type === 'section') continue
      if (f.noteKey) d[f.noteKey] = ''
      d[f.key] = f.type === 'checkbox' ? [] : ''
      if (f.otherKey) d[f.otherKey] = ''
    }
    for (const t of sc.table_sections || []) d[t.key || 'participants'] = t.key && t.key !== 'participants'
      ? (t.presetRows?.length ? t.presetRows.map((r) => ({ ...blankRow(t), ...r })) : Array.from({ length: t.minRows || 0 }, () => blankRow(t))) : []
    for (const f of sc.header_fields || []) if (f.type === 'lookup' && f.multiple) d[f.key] = []
    return d
  }
</script>

<script>
  import { createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import Icon from './Icon.svelte'

  export let schema
  export let rec
  export let data = {}
  export let dirty = false
  export let editable = false
  export let places = []
  export let lookups = {}
  const dispatch = createEventDispatcher()

  // ความกว้างช่อง (จาก 6 คอลัมน์) และคลาสคอลัมน์ตาราง
  const FIELD_SPAN = { date: 2, time: 1, select_or_text: 2, text: 3, radio: 6, checkbox: 6 }
  const COL_CLASS = { employee: 'w-[110px]', signature: 'c w-[130px]', passfail: 'c w-[110px]', text: 'ef-txt' }
  const isPeople = (sec) => tkey(sec) === 'participants'
  const touch = () => { dirty = true; dispatch('edit') }

  function setField(key, value) { data = { ...data, [key]: value }; touch() }
  function toggleCheck(key, value) {
    const cur = Array.isArray(data[key]) ? data[key] : []
    setField(key, cur.includes(value) ? cur.filter((x) => x !== value) : [...cur, value])
  }
  function addGenRow(sec) { const k = tkey(sec); data[k] = [...(data[k] || []), blankRow(sec)]; data = data; touch() }
  function delGenRow(sec, i) { const k = tkey(sec); data[k] = data[k].filter((_, n) => n !== i); data = data; touch() }
  function addRow() {
    data.participants = [...(data.participants || []), { empCode: '', name: '', position: '', dept: '', signature: '', result: '', note: '', attendedAt: '' }]
    data = data; touch()
  }
  function delRow(i) { data.participants = data.participants.filter((_, n) => n !== i); data = data; touch() }

  async function onEmp(i) {
    const code = (data.participants[i].empCode || '').trim()
    if (!code || code === '-') return
    if (data.participants.some((p, n) => n !== i && (p.empCode || '').trim() === code)) { dispatch('err', `รหัส ${code} ซ้ำในใบนี้`); return }
    const list = await api.employees(code).catch(() => [])
    const hit = list.find((e) => e.empCode === code)
    if (!hit) return
    data.participants[i] = { ...data.participants[i], name: hit.nameTh, position: hit.position, dept: DEPTNAME[hit.dept] || hit.dept }
    data = data; touch(); dispatch('err', '')
  }
  async function addDept(dept) {
    const list = await api.employees('', dept)
    const have = new Set((data.participants || []).map((p) => (p.empCode || '').trim()))
    const add = list.filter((e) => e.empCode && !have.has(e.empCode)).map((e) => ({
      empCode: e.empCode, name: e.nameTh, position: e.position, dept: DEPTNAME[e.dept] || e.dept, signature: '', result: '', note: '', attendedAt: '',
    }))
    data.participants = [...(data.participants || []), ...add]
    data = data; touch()
  }
  async function copyPrev() {
    const prev = await api.formPrevious(rec.formCode)
    data.participants = prev.participants || []
    data = data; touch()
  }

  // ---- ลายมือชื่อผู้เข้าอบรม (วาดบนจอ) ----
  let sigRow = -1, canvas
  function startSign(i) {
    sigRow = i
    setTimeout(() => {
      if (!canvas) return
      const ctx = canvas.getContext('2d')
      ctx.fillStyle = '#fff'
      ctx.fillRect(0, 0, canvas.width, canvas.height)
      let draw = false
      canvas.onpointerdown = (ev) => { draw = true; ctx.beginPath(); ctx.moveTo(ev.offsetX, ev.offsetY) }
      canvas.onpointermove = (ev) => { if (!draw) return; ctx.lineTo(ev.offsetX, ev.offsetY); ctx.stroke() }
      canvas.onpointerup = () => { draw = false }
    }, 30)
  }
  function keepSign() {
    if (sigRow < 0 || !canvas) return
    data.participants[sigRow].signature = canvas.toDataURL('image/png')
    data = data; touch(); sigRow = -1
  }

  // ---- ตัวเลือกจากรายการในระบบ ----
  $: optsOf = (f) => lookups[f.source] || []
  $: inList = (f, v) => (lookups[f.source] || []).some((o) => o.value === v)
  const refOf = (o) => o.code || o.value
  function selIndex(list, val, ref) {
    if (!val) return ''
    let i = ref ? list.findIndex((o) => refOf(o) === ref && o.value === val) : -1
    if (i < 0) i = list.findIndex((o) => o.value === val)
    return i < 0 ? '__cur' : String(i)
  }
  function pickCell(sec, row, c, sel) {
    const list = lookups[c.source] || []
    if (sel === '__other') {
      const t = prompt(`${c.label} — ระบุเอง`, row[c.key] && !list.some((o) => o.value === row[c.key]) ? row[c.key] : '')
      if (t == null) { data = data; return }
      row[c.key] = t.trim(); delete row[`_${c.key}_ref`]
    } else if (sel === '' || sel === '__cur') {
      if (sel === '') { row[c.key] = ''; delete row[`_${c.key}_ref`] }
    } else {
      const it = list[Number(sel)]
      row[c.key] = it.value; row[`_${c.key}_ref`] = refOf(it)
      if (c.fill) for (const [col, attr] of Object.entries(c.fill)) row[col] = it[attr] ?? row[col]
    }
    data = data; touch()
  }
  function pickField(f, sel) {
    const it = optsOf(f)[Number(sel)]
    if (!it) { setField(f.key, ''); return }
    setField(f.key, it.value); setField(`_${f.key}_ref`, refOf(it))
    if (f.fill) for (const [k, attr] of Object.entries(f.fill)) setField(k, it[attr] ?? data[k])
  }
  function toggleMulti(f, v) {
    const cur = Array.isArray(data[f.key]) ? data[f.key] : []
    setField(f.key, cur.includes(v) ? cur.filter((x) => x !== v) : [...cur, v])
  }
  let otherOn = {}
  // ปุ่มติ๊กในตาราง: ตัวเลือกที่ขึ้นต้นด้วยสัญลักษณ์ (✓ ✗ ○ …) แสดงเฉพาะสัญลักษณ์ — ชื่อเต็มอยู่ใน tooltip
  function shortOpt(o) {
    const l = String(o?.short ?? o?.label ?? o)
    const m = l.match(/^([^\p{L}\p{N}\s]{1,2})\s+\S/u)
    return m ? m[1] : l
  }
  function optLabel(field, value) { return (field.options || []).find((o) => (o.value || o) === value)?.label || value }
  function fieldText(f) {
    const v = data[f.key]
    if (f.type === 'lookup') return Array.isArray(v) ? v.join(', ') : v || ''
    const other = f.otherKey && data[f.otherKey] ? ` (${data[f.otherKey]})` : ''
    if (f.type === 'date') return v ? thDate(v) : ''
    if (f.type === 'checkbox') return (v || []).map((x) => optLabel(f, x)).join(', ') + other
    if (f.type === 'radio') return v ? optLabel(f, v) + other : ''
    return v || ''
  }
</script>

<div class="ef-paper">
  <header class="ef-head">
    <img class="ef-logo" src="/kg-logo.jpg" alt="K Garden" />
    <div class="ef-title">
      <div class="ef-org">บริษัท เค การ์เด้น แอนด์ เฟนซ์ จำกัด</div>
      <h2>{schema.title}</h2>
      <div class="ef-ref">เลขที่ <b>{rec.refNo}</b></div>
    </div>
    <div class="ef-code"><b>{schema.form_code}</b><span>{schema.form_rev}</span><span>บังคับใช้ {schema.effective}</span></div>
  </header>

  <div class="ef-fields">
    {#each schema.header_fields || [] as f}
      {#if f.type === 'section'}<div class="ef-section">{f.label}</div>
      {:else if f.type === 'checkitem'}
        <div class="ef-check-row">
          <span class="ef-ci-no">{f.no || ''}</span>
          <span class="ef-ci-label">{f.label}{#if f.required && editable} <em>*</em>{/if}</span>
          <span class="ef-ci-opts">
            {#each f.options || [{ value: 'yes', label: 'ใช่' }, { value: 'no', label: 'ไม่ใช่' }] as o}
              <button type="button" class="ef-ci-btn" class:on={data[f.key] === o.value} class:neg={o.value === 'no' || o.value === 'fail'} disabled={!editable}
                on:click={() => setField(f.key, data[f.key] === o.value ? '' : o.value)}>{data[f.key] === o.value ? '☑' : '☐'} {o.label}</button>
            {/each}
          </span>
          {#if f.noteKey}
            {#if editable}<input class="ef-in ef-ci-note" placeholder={f.noteLabel || 'ข้อสังเกต'} value={data[f.noteKey] || ''} on:input={(e) => setField(f.noteKey, e.currentTarget.value)} />
            {:else}<span class="ef-ci-note ef-note">{data[f.noteKey] || ''}</span>{/if}
          {/if}
        </div>
      {:else}
        <div class="ef-field" style="grid-column: span {f.span || FIELD_SPAN[f.type] || 3}">
          <span class="ef-label">{f.label}{#if f.required && editable} <em>*</em>{/if}</span>
          {#if !editable}
            <div class="ef-val">{fieldText(f) || '—'}</div>
          {:else if f.type === 'lookup' && f.multiple}
            <div class="ef-opts">
              {#each optsOf(f) as o}
                {@const on = (data[f.key] || []).includes(o.value)}
                <label class="ef-chip" class:on><input type="checkbox" checked={on} on:change={() => toggleMulti(f, o.value)} /><span class="ef-mark checkbox"></span>{o.label}</label>
              {:else}<span class="ef-note">ยังไม่มีรายการ — ผู้ดูแลเพิ่มได้ที่ "รายการตัวเลือก"</span>{/each}
            </div>
          {:else if f.type === 'lookup'}
            {@const other = otherOn[f.key] || (data[f.key] && !inList(f, data[f.key]))}
            {#if !optsOf(f).length && f.allowOther !== false}
              <input class="ef-in" placeholder="พิมพ์ระบุ" value={data[f.key] || ''} on:input={(e) => setField(f.key, e.currentTarget.value)} />
            {:else}
              <select class="ef-in" value={other ? '__other' : selIndex(optsOf(f), data[f.key], data[`_${f.key}_ref`])} on:change={(e) => { const v = e.currentTarget.value; if (v === '__other') { otherOn = { ...otherOn, [f.key]: true }; setField(f.key, '') } else { otherOn = { ...otherOn, [f.key]: false }; pickField(f, v) } }}>
                <option value="">— เลือก —</option>
                {#each optsOf(f) as o, i}<option value={String(i)}>{o.label}</option>{/each}
                {#if f.allowOther !== false}<option value="__other">อื่น ๆ (ระบุเอง)</option>{/if}
              </select>
              {#if other}<input class="ef-in ef-other" placeholder="ระบุ" value={data[f.key] || ''} on:input={(e) => setField(f.key, e.currentTarget.value)} />{/if}
            {/if}
          {:else if f.type === 'textarea'}
            <textarea class="ef-in" rows="3" value={data[f.key] || ''} on:input={(e) => setField(f.key, e.currentTarget.value)}></textarea>
          {:else if f.type === 'number'}
            <input class="ef-in" inputmode="decimal" value={data[f.key] ?? ''} on:input={(e) => setField(f.key, e.currentTarget.value)} />
          {:else if f.type === 'date'}
            <input class="ef-in" type="date" value={data[f.key] || ''} on:input={(e) => setField(f.key, e.currentTarget.value)} />
          {:else if f.type === 'time'}
            <input class="ef-in" type="time" value={data[f.key] || ''} on:input={(e) => setField(f.key, e.currentTarget.value)} />
          {:else if f.type === 'select_or_text'}
            <input class="ef-in" list="places-{f.key}" placeholder="เลือกหรือพิมพ์" value={data[f.key] || ''} on:input={(e) => setField(f.key, e.currentTarget.value)} />
            <datalist id="places-{f.key}">{#each [...(f.options || []), ...places] as o}<option value={o}></option>{/each}</datalist>
          {:else if f.type === 'radio' || f.type === 'checkbox'}
            <div class="ef-opts">
              {#each f.options as o}
                {@const on = f.type === 'radio' ? data[f.key] === o.value : (data[f.key] || []).includes(o.value)}
                <label class="ef-chip" class:on>
                  {#if f.type === 'radio'}<input type="radio" name={f.key} checked={on} on:change={() => setField(f.key, o.value)} />
                  {:else}<input type="checkbox" checked={on} on:change={() => toggleCheck(f.key, o.value)} />{/if}
                  <span class="ef-mark {f.type}"></span>{o.label}
                </label>
              {/each}
              {#if f.type === 'radio' ? data[f.key] === 'other' : (data[f.key] || []).includes('other')}
                <input class="ef-in ef-other" placeholder="ระบุ" value={data[f.otherKey] || ''} on:input={(e) => setField(f.otherKey, e.currentTarget.value)} />
              {/if}
            </div>
          {:else}
            <input class="ef-in" value={data[f.key] || ''} on:input={(e) => setField(f.key, e.currentTarget.value)} />
          {/if}
        </div>
      {/if}
    {/each}
  </div>

  {#each schema.table_sections || [] as sec}
    <div class="ef-sec">
      <div class="ef-sec-h">
        <b>{sec.label}</b><span class="ef-count">{(data[tkey(sec)] || []).length} {isPeople(sec) ? 'คน' : 'แถว'}{#if sec.maxRows} / สูงสุด {sec.maxRows}{/if}</span>
        <span class="flex-1"></span>
        {#if editable}
          {#if sec.deptFill}
            <select class="ef-in ef-sm" aria-label="เพิ่มทั้งแผนก" on:change={(e) => { if (e.currentTarget.value) addDept(e.currentTarget.value); e.currentTarget.value = '' }}>
              <option value="">+ เพิ่มทั้งแผนก</option>
              {#each DEPTS as d}<option value={d}>{DEPTNAME[d]}</option>{/each}
            </select>
          {/if}
          {#if sec.copyPrevious}<button class="ef-btn" on:click={copyPrev}>คัดลอกรายชื่อครั้งก่อน</button>{/if}
          {#if !sec.fixedRows}<button class="ef-btn add" disabled={sec.maxRows && (data[tkey(sec)] || []).length >= sec.maxRows}
            on:click={() => (isPeople(sec) ? addRow() : addGenRow(sec))}><Icon name="plus" size={14} /> เพิ่มแถว</button>{/if}
        {/if}
      </div>
      <div class="ef-scroll">
        <table class="ef-table">
          <thead><tr>
            <th class="c w-[46px]">ลำดับ</th>
            {#each sec.columns as c}<th class={COL_CLASS[c.type] || ''}>{c.label}</th>{/each}
            {#if editable}<th class="w-[40px]"></th>{/if}
          </tr></thead>
          <tbody>
            {#each data[tkey(sec)] || [] as row, i}
              <tr>
                <td class="c">{i + 1}</td>
                {#each sec.columns as c}
                  <td class={COL_CLASS[c.type] || ''}>
                    {#if !editable}
                      {#if c.type === 'signature'}
                        {#if row.signature}<img alt="ลายมือชื่อ" src={row.signature} class="ef-sig" />{:else if row.attendedAt}<span class="ef-ok">เช็คอินแล้ว</span>{:else}—{/if}
                      {:else if c.type === 'passfail'}
                        {#if row.result === 'pass'}<span class="ef-pass">✓ ผ่าน</span>{:else if row.result === 'fail'}<span class="ef-fail">✗ ไม่ผ่าน</span>{:else}—{/if}
                      {:else if c.type === 'check'}{row[c.key] ? '☑' : '☐'}
                      {:else if c.type === 'date'}{row[c.key] ? thDate(row[c.key]) : ''}
                      {:else}{row[c.key] || ''}{/if}
                    {:else if c.type === 'employee'}
                      <input class="ef-cell" placeholder="รหัส" bind:value={row.empCode} on:change={() => onEmp(i)} />
                    {:else if c.type === 'passfail'}
                      <select class="ef-cell" bind:value={row.result} on:change={touch}><option value="">—</option><option value="pass">ผ่าน</option><option value="fail">ไม่ผ่าน</option></select>
                    {:else if c.type === 'signature'}
                      <button class="ef-signbtn" class:done={row.signature || row.attendedAt} on:click={() => startSign(i)}>
                        {#if row.signature}<img alt="" src={row.signature} class="ef-sig" />{:else if row.attendedAt}เช็คอินแล้ว{:else}<Icon name="pen-line" size={13} /> เซ็นชื่อ{/if}
                      </button>
                    {:else if c.readonly}
                      <span class="ef-ro">{row[c.key] || ''}</span>
                    {:else if c.type === 'check'}
                      <input type="checkbox" class="ef-check" bind:checked={row[c.key]} on:change={touch} />
                    {:else if c.type === 'lookup'}
                      {@const sel = selIndex(lookups[c.source] || [], row[c.key], row[`_${c.key}_ref`])}
                      <select class="ef-cell" value={sel} on:change={(e) => pickCell(sec, row, c, e.currentTarget.value)}>
                        <option value="">—</option>
                        {#each lookups[c.source] || [] as o, i}<option value={String(i)}>{o.label}</option>{/each}
                        {#if sel === '__cur'}<option value="__cur">{row[c.key]}</option>{/if}
                        {#if c.allowOther !== false}<option value="__other">อื่น ๆ (ระบุเอง)…</option>{/if}
                      </select>
                    {:else if c.type === 'select' && (c.options || []).length <= 4 && !c.dropdown}
                      <span class="ef-tick">{#each c.options || [] as o}{@const ov = o.value ?? o}<button type="button" title={o.label ?? o} class:on={row[c.key] === ov} on:click={() => { row[c.key] = row[c.key] === ov ? '' : ov; data = data; touch() }}>{shortOpt(o)}</button>{/each}</span>
                    {:else if c.type === 'select'}
                      <select class="ef-cell" bind:value={row[c.key]} on:change={touch}><option value="">—</option>{#each c.options || [] as o}<option value={o.value ?? o}>{o.label ?? o}</option>{/each}</select>
                    {:else if c.type === 'date'}
                      <input class="ef-cell" type="date" bind:value={row[c.key]} on:input={touch} />
                    {:else if c.type === 'time'}
                      <input class="ef-cell" type="time" bind:value={row[c.key]} on:input={touch} />
                    {:else if c.type === 'number'}
                      <input class="ef-cell" inputmode="decimal" bind:value={row[c.key]} on:input={touch} />
                    {:else}
                      <input class="ef-cell" bind:value={row[c.key]} on:input={touch} />
                    {/if}
                  </td>
                {/each}
                {#if editable}<td class="c">{#if !sec.fixedRows}<button class="ef-del" title="ลบแถว" aria-label="ลบแถว {i + 1}" on:click={() => (isPeople(sec) ? delRow(i) : delGenRow(sec, i))}><Icon name="x" size={14} /></button>{/if}</td>{/if}
              </tr>
            {:else}
              <tr><td class="ef-empty" colspan={sec.columns.length + (editable ? 2 : 1)}>{isPeople(sec) ? 'ยังไม่มีรายชื่อ' : 'ยังไม่มีรายการ'}{#if editable} — กด “เพิ่มแถว”{#if sec.deptFill} หรือ “เพิ่มทั้งแผนก”{/if}{/if}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {/each}

  <footer class="ef-foot">{schema.form_code} {schema.form_rev} · วันที่มีผลบังคับใช้ {schema.effective}</footer>
</div>

{#if sigRow >= 0}
  <div class="sgbg" role="presentation" on:mousedown|self={() => (sigRow = -1)}>
    <div class="sgbox" style="max-width:520px">
      <h3>เซ็นชื่อผู้เข้าอบรม</h3>
      <canvas bind:this={canvas} width="440" height="160" class="border border-line w-full touch-none"></canvas>
      <div class="sgact">
        <button class="btn-sec" on:click={() => (sigRow = -1)}>ปิด</button>
        <button class="btn-pri" on:click={keepSign}>ใช้ลายเซ็นนี้</button>
      </div>
    </div>
  </div>
{/if}

<style>
  input, select, textarea { font: inherit; }
  .ef-paper { background: #fff; border: 1px solid var(--line); border-radius: var(--r); padding: 22px 26px 16px; min-width: 0; }
  .ef-head { display: grid; grid-template-columns: 64px 1fr auto; gap: 16px; align-items: center; padding-bottom: 14px; border-bottom: 2px solid var(--brand); }
  .ef-logo { width: 60px; height: 58px; object-fit: contain; }
  .ef-title { text-align: center; }
  .ef-org { font-size: 12px; color: var(--mut); }
  .ef-title h2 { margin: 2px 0; font-size: 20px; font-weight: 600; color: var(--brand); }
  .ef-ref { font-size: 12.5px; color: var(--mut); }
  .ef-code { display: flex; flex-direction: column; align-items: flex-end; gap: 1px; font-size: 12px; color: var(--mut); border: 1px solid var(--line); border-radius: 10px; padding: 6px 12px; background: var(--canvas); }
  .ef-code b { color: var(--brand); font-size: 13.5px; }

  .ef-fields { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 14px 16px; padding: 18px 0 6px; }
  .ef-field { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
  .ef-label { font-size: 13px; font-weight: 500; color: var(--mut); }
  .ef-label em, .ef-ci-label em { color: var(--danger); font-style: normal; }
  .ef-in { width: 100%; box-sizing: border-box; min-height: 40px; padding: 8px 12px; border: 1px solid var(--line); border-radius: 10px; background: #fff; font-size: 14px; color: var(--ink); }
  .ef-in:focus, .ef-cell:focus { outline: none; border-color: var(--brand-600); box-shadow: 0 0 0 3px rgba(21, 82, 168, .12); }
  .ef-val { min-height: 32px; padding: 6px 2px; border-bottom: 1px dashed #c3ccd9; font-size: 14px; color: var(--ink); white-space: pre-wrap; }
  .ef-note { font-size: 12.5px; color: var(--mut); }

  .ef-opts { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .ef-chip { position: relative; display: inline-flex; align-items: center; gap: 8px; padding: 8px 14px; border: 1px solid var(--line); border-radius: 999px; background: #fff; font-size: 14px; cursor: pointer; user-select: none; }
  .ef-chip:hover { border-color: var(--brand-600); }
  .ef-chip input { position: absolute; opacity: 0; width: 0; height: 0; }
  .ef-chip:focus-within { box-shadow: 0 0 0 3px rgba(21, 82, 168, .15); }
  .ef-mark { width: 16px; height: 16px; border: 1.5px solid #8a97ab; background: #fff; flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; }
  .ef-mark.radio { border-radius: 50%; }
  .ef-mark.checkbox { border-radius: 4px; }
  .ef-chip.on { background: var(--brand-light); border-color: var(--brand); color: var(--brand); font-weight: 600; }
  .ef-chip.on .ef-mark { border-color: var(--brand); background: var(--brand); }
  .ef-chip.on .ef-mark.radio { box-shadow: inset 0 0 0 3px #fff; }
  .ef-chip.on .ef-mark.checkbox::after { content: ''; width: 5px; height: 9px; border: solid #fff; border-width: 0 2px 2px 0; transform: rotate(45deg) translate(-1px, -1px); }
  .ef-other { width: 220px; min-height: 36px; }

  .ef-sec { margin-top: 20px; }
  .ef-sec-h { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-bottom: 8px; }
  .ef-sec-h b { font-size: 15px; font-weight: 600; color: var(--ink); }
  .ef-count { font-size: 12px; color: var(--mut); background: var(--canvas); border-radius: 999px; padding: 2px 9px; }
  .ef-sm { width: auto; min-height: 36px; padding: 6px 10px; }
  .ef-btn { display: inline-flex; align-items: center; gap: 4px; height: 36px; padding: 0 12px; border: 1px solid var(--line); border-radius: 10px; background: #fff; font: inherit; font-size: 13.5px; color: var(--ink); cursor: pointer; }
  .ef-btn:hover { border-color: var(--brand-600); color: var(--brand); }
  .ef-btn.add { color: var(--brand); }
  .ef-btn:disabled { opacity: .5; cursor: default; }
  .ef-scroll { overflow-x: auto; }
  .ef-table { width: 100%; border-collapse: collapse; font-size: 13.5px; border: 1px solid var(--line); }
  .ef-table th { background: #F8FAFC; color: var(--mut); font-weight: 600; font-size: 12.5px; padding: 8px; border: 1px solid var(--line); text-align: left; white-space: nowrap; }
  .ef-table td { padding: 4px 6px; border: 1px solid var(--line); vertical-align: middle; height: 42px; }
  .ef-table .c { text-align: center; }
  .ef-table .ef-txt { min-width: 140px; }
  .ef-cell { width: 100%; box-sizing: border-box; min-height: 34px; padding: 4px 8px; border: 1px solid transparent; border-radius: 6px; background: transparent; font-size: 13.5px; }
  .ef-cell:hover { border-color: var(--line); background: #fff; }
  .ef-signbtn { display: inline-flex; align-items: center; justify-content: center; gap: 4px; min-width: 100px; height: 32px; border: 1px dashed #9aa8bd; border-radius: 6px; background: #fff; color: var(--mut); font-size: 12.5px; cursor: pointer; }
  .ef-signbtn.done { border-style: solid; border-color: #b9d8c2; background: #f2faf4; color: #1e6b34; }
  .ef-sig { height: 30px; max-width: 120px; object-fit: contain; }
  .ef-pass, .ef-ok { color: var(--ok); font-weight: 600; }
  .ef-fail { color: var(--danger); font-weight: 600; }
  .ef-del { width: 28px; height: 28px; border: none; border-radius: 6px; background: transparent; color: var(--faint); cursor: pointer; display: inline-flex; align-items: center; justify-content: center; }
  .ef-del:hover { background: #fdecea; color: var(--danger); }
  .ef-empty { text-align: center; color: var(--faint); padding: 18px !important; height: auto !important; }
  .ef-foot { margin-top: 14px; padding-top: 8px; border-top: 1px solid var(--line); font-size: 11.5px; color: var(--faint); }
  .ef-section { grid-column: 1 / -1; font-weight: 600; font-size: 14.5px; padding: 8px 0 4px; border-bottom: 1px solid var(--line); margin-top: 6px; color: var(--ink); }
  .ef-check { width: 18px; height: 18px; }
  .ef-ro { font-size: 13.5px; }
  .ef-tick { display: inline-flex; gap: 4px; flex-wrap: wrap; }
  .ef-tick button { min-width: 30px; padding: 3px 8px; border: 1px solid var(--line); border-radius: 6px; font-size: 13px; background: #fff; cursor: pointer; }
  .ef-tick button.on { border-color: var(--ok); background: #f0fdf4; color: #166534; font-weight: 600; }
  .ef-check-row { grid-column: 1 / -1; display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: center; padding: 8px 0; border-bottom: 1px dashed var(--line); min-width: 0; }
  .ef-ci-no { flex: 0 0 26px; color: var(--mut); text-align: right; font-size: 13px; }
  .ef-ci-label { flex: 1 1 220px; min-width: 0; font-size: 14px; }
  .ef-ci-opts { display: flex; flex-wrap: wrap; gap: 6px; min-width: 0; }
  .ef-ci-note { flex: 1 1 160px; min-width: 0; width: auto; }
  .ef-ci-btn { padding: 5px 12px; border: 1px solid var(--line); border-radius: 8px; font-size: 13.5px; background: #fff; white-space: nowrap; cursor: pointer; }
  .ef-ci-btn.on { border-color: var(--ok); background: #f0fdf4; color: #166534; font-weight: 600; }
  .ef-ci-btn.on.neg { border-color: var(--danger); background: #fef2f2; color: #991b1b; }
  .ef-ci-btn:disabled { cursor: default; }
  .sgact { display: flex; justify-content: flex-end; gap: 8px; margin-top: 12px; }

  @media (max-width: 760px) {
    .ef-paper { padding: 14px; }
    .ef-head { grid-template-columns: 48px 1fr; }
    .ef-code { grid-column: 1 / -1; flex-direction: row; gap: 10px; align-items: center; }
    .ef-fields { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .ef-field { grid-column: 1 / -1 !important; }
    .ef-other { width: 100%; }
  }
</style>
