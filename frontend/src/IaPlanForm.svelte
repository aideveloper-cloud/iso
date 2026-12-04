<script>
  // ฟอร์มแผนการตรวจติดตามภายใน — ใช้ทั้งตอน "วางแผนใหม่" และ "แก้แผน" (ก่อนเริ่มตรวจ)
  //   ช่องที่ต้องกรอกขึ้นก่อน (ชื่อ แผนก หัวหน้าผู้ตรวจ วันที่) · ข้อกำหนดเลือกไว้ให้แล้ว · ที่เหลือพับไว้
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  import Icon from './Icon.svelte'

  export let form // { title, year, clauses, depts, criteria, plannedDate, leadCode, team, auditeeCode, auditeeName }
  export let coverage = [] // [{ clause, title, audits }]
  export let auditors = [] // ผู้ตรวจที่ขึ้นทะเบียน [{ code, name, dept }]
  export let errs = {} // { title, clauses, leadCode }
  export let disabled = false
  export let more = false

  let titleEl, leadEl, clauseBox
  /** เลื่อนไปยังช่องที่ผิดและโฟกัส */
  export function focusField(k) {
    if (k === 'title') titleEl?.focus()
    else if (k === 'leadCode') leadEl?.focus()
    else if (k === 'clauses') { showClauses = true; clauseBox?.scrollIntoView({ block: 'center' }) }
  }

  const toggle = (list, v) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v])
  // ผู้ตรวจที่เลือกได้: ขึ้นทะเบียนแล้ว และไม่อยู่แผนกที่ถูกตรวจ (ข้อ 9.2.2 b)
  $: eligible = auditors.filter((a) => !form.depts.includes(a.dept))
  $: hiddenN = auditors.length - eligible.length
  // เลือก/เอาแผนกออก → ตัดผู้ตรวจที่อยู่แผนกที่ถูกตรวจออกจากทีม
  function toggleDept(d) {
    form.depts = toggle(form.depts, d)
    const ok = (c) => auditors.find((a) => a.code === c)?.dept !== d || !form.depts.includes(d)
    if (form.leadCode && !ok(form.leadCode)) form.leadCode = ''
    form.team = form.team.filter(ok)
  }
  $: uncovered = coverage.filter((c) => !c.audits.length).map((c) => c.clause)
  $: groups = [...new Set(coverage.map((c) => c.clause.split('.')[0]))]
  let showClauses = false
  $: if (errs.clauses) showClauses = true

  // ผู้รับการตรวจ
  let people = [], pq = form.auditeeName || ''
  async function findPeople() { people = pq.trim() ? (await api.employees(pq.trim()).catch(() => [])).slice(0, 8) : [] }
  function pickPerson(p) { form.auditeeCode = p.empCode; form.auditeeName = p.nameTh; pq = p.nameTh; people = [] }
  function clearPerson() { form.auditeeCode = ''; form.auditeeName = ''; pq = '' }
</script>

<label class="fld"><span class="fl">ชื่อการตรวจ <em>*</em></span>
  <input bind:this={titleEl} bind:value={form.title} {disabled} aria-invalid={!!errs.title} on:input={() => (errs.title = '')} placeholder="เช่น ตรวจกระบวนการผลิตและควบคุมคุณภาพ ครั้งที่ 1/2569" />
  {#if errs.title}<span class="ferr">{errs.title}</span>{/if}
</label>

<div class="fld"><span class="fl">แผนกที่ถูกตรวจ</span>
  <div class="pf-chips">
    {#each DEPTS as d}<button type="button" class="pf-chip" class:on={form.depts.includes(d)} {disabled} aria-pressed={form.depts.includes(d)} on:click={() => toggleDept(d)}>{DEPTNAME[d]}</button>{/each}
  </div>
</div>

<div class="fgrid">
  <label class="fld"><span class="fl">หัวหน้าผู้ตรวจ <em>*</em></span>
    <select bind:this={leadEl} bind:value={form.leadCode} {disabled} aria-invalid={!!errs.leadCode} on:change={() => (errs.leadCode = '')}>
      <option value="">— เลือก —</option>
      {#each eligible as a}<option value={a.code}>{a.name} ({a.dept})</option>{/each}
    </select>
    {#if errs.leadCode}<span class="ferr">{errs.leadCode}</span>
    {:else if !auditors.length}<span class="fh">ยังไม่มีผู้ตรวจที่ขึ้นทะเบียน — ผู้ดูแลระบบกำหนดในหน้า “ผู้ใช้และสิทธิ์”</span>
    {:else if hiddenN}<span class="fh">ซ่อน {hiddenN} คนที่อยู่แผนกที่ถูกตรวจ (ห้ามตรวจงานตนเอง)</span>{/if}
  </label>
  <label class="fld"><span class="fl">วันที่ตรวจ (ตามแผน)</span><input type="date" bind:value={form.plannedDate} {disabled} /></label>
</div>

<div class="fld" bind:this={clauseBox}>
  <span class="fl">ข้อกำหนดที่ตรวจ <em>*</em></span>
  <div class="pf-sum" class:bad={!!errs.clauses}>
    <span>เลือกไว้ <b>{form.clauses.length}</b> ข้อ{#if !showClauses && form.clauses.length}: {[...form.clauses].sort((x, y) => x.localeCompare(y, undefined, { numeric: true })).slice(0, 8).join(', ')}{form.clauses.length > 8 ? ' …' : ''}{/if}</span>
    {#if !disabled}<button type="button" class="pf-lnk" on:click={() => (showClauses = !showClauses)}>{showClauses ? 'ซ่อน' : 'เปลี่ยน'}</button>{/if}
  </div>
  {#if errs.clauses}<span class="ferr">{errs.clauses}</span>{/if}
  {#if showClauses && !disabled}
    <div class="pf-quick">
      <button type="button" class="pf-lnk" on:click={() => { form.clauses = coverage.map((c) => c.clause); errs.clauses = '' }}>เลือกทั้งหมด</button>
      {#if uncovered.length}<button type="button" class="pf-lnk" on:click={() => { form.clauses = [...uncovered]; errs.clauses = '' }}>เฉพาะข้อที่ยังไม่อยู่ในแผนปีนี้ ({uncovered.length})</button>{/if}
      <button type="button" class="pf-lnk" on:click={() => (form.clauses = [])}>ล้าง</button>
    </div>
    {#each groups as g}
      <div class="pf-grp">
        <span class="pf-gl">ข้อ {g}</span>
        <div class="pf-chips">
          {#each coverage.filter((c) => c.clause.split('.')[0] === g) as c}
            <button type="button" class="pf-chip sm" class:on={form.clauses.includes(c.clause)} class:todo={!c.audits.length} title="{c.clause} {c.title}{c.audits.length ? ' · อยู่ในแผน ' + c.audits.join(', ') : ' · ยังไม่อยู่ในแผนปีนี้'}"
              aria-pressed={form.clauses.includes(c.clause)} on:click={() => { form.clauses = toggle(form.clauses, c.clause); errs.clauses = '' }}>{c.clause}</button>
          {/each}
        </div>
      </div>
    {/each}
    <span class="fh"><i class="pf-dot"></i> จุดส้ม = ข้อที่ยังไม่มีในแผนปีนี้</span>
  {/if}
</div>

<button type="button" class="more-tg" on:click={() => (more = !more)}><Icon name={more ? 'chevron-up' : 'chevron-down'} size={15} /> {more ? 'ซ่อนข้อมูลเพิ่มเติม' : 'ข้อมูลเพิ่มเติม (ผู้ตรวจร่วม ผู้รับการตรวจ เกณฑ์ ปี)'}</button>
{#if more}
  <div class="fld"><span class="fl">ผู้ตรวจร่วม</span>
    {#if eligible.filter((a) => a.code !== form.leadCode).length}
      <div class="pf-chips">
        {#each eligible.filter((a) => a.code !== form.leadCode) as a}<button type="button" class="pf-chip" class:on={form.team.includes(a.code)} {disabled} aria-pressed={form.team.includes(a.code)} on:click={() => (form.team = toggle(form.team, a.code))}>{a.name}</button>{/each}
      </div>
    {:else}<span class="fh">ไม่มีผู้ตรวจคนอื่นที่เลือกได้</span>{/if}
  </div>
  <div class="fld mr-person"><span class="fl">ผู้รับการตรวจ (ผู้รับผิดชอบ CAR เริ่มต้น)</span>
    <input bind:value={pq} on:input={findPeople} {disabled} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
    {#if form.auditeeCode}<span class="fh">เลือก: {form.auditeeName} ({form.auditeeCode}) {#if !disabled}<button type="button" class="pf-lnk" on:click={clearPerson}>เอาออก</button>{/if}</span>{/if}
    {#if people.length}<div class="mr-people">{#each people as p}<button type="button" on:click={() => pickPerson(p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
  </div>
  <div class="fgrid">
    <label class="fld"><span class="fl">เกณฑ์การตรวจ</span><input bind:value={form.criteria} {disabled} /></label>
    <label class="fld"><span class="fl">ปี พ.ศ. ของแผน</span><input type="number" bind:value={form.year} {disabled} /></label>
  </div>
{/if}

<style>
  .pf-chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .pf-chip { height: 32px; padding: 0 12px; border: 1px solid var(--line); border-radius: 999px; background: #fff; font: inherit; font-size: 13px; color: var(--ink); cursor: pointer; white-space: nowrap; position: relative; }
  .pf-chip.sm { height: 28px; padding: 0 10px; font-size: 12.5px; min-width: 44px; }
  .pf-chip:hover:not(:disabled) { border-color: var(--brand-600); }
  .pf-chip.on { background: var(--brand-light); border-color: var(--brand); color: var(--brand); font-weight: 600; }
  .pf-chip:disabled { cursor: default; opacity: .7; }
  .pf-chip.todo::after { content: ""; position: absolute; top: 3px; right: 3px; width: 6px; height: 6px; border-radius: 50%; background: var(--warn); }
  .pf-dot { display: inline-block; width: 7px; height: 7px; border-radius: 50%; background: var(--warn); vertical-align: middle; }
  .pf-sum { display: flex; align-items: center; gap: 10px; padding: 9px 12px; border: 1px solid var(--line); border-radius: 10px; background: #F8FAFC; font-size: 14px; color: var(--ink); }
  .pf-sum > span { flex: 1; min-width: 0; }
  .pf-sum.bad { border-color: var(--danger); }
  .pf-lnk { border: 0; background: none; padding: 0; font: inherit; font-size: 13.5px; color: var(--brand); cursor: pointer; white-space: nowrap; }
  .pf-lnk:hover { text-decoration: underline; }
  .pf-quick { display: flex; flex-wrap: wrap; gap: 6px 14px; margin-top: 4px; }
  .pf-grp { display: grid; grid-template-columns: 52px 1fr; gap: 8px; align-items: start; margin-top: 6px; }
  .pf-gl { font-size: 12.5px; font-weight: 600; color: var(--mut); padding-top: 5px; }
</style>
