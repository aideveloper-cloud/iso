<script>
  // ข้อมูลนำเข้า 13 หัวข้อ (9.3.2) — เช็กลิสต์แบบย่อ คลิกหัวข้อเพื่อกางดูข้อมูลจากระบบ (อ่านอย่างเดียว)
  //   ตอนเป็นร่างเพิ่มระเบียนเอง/ข้ออภิปราย/มติของหัวข้อได้ (ไม่บังคับ — ส่งอนุมัติแล้วระบบทำเครื่องหมาย "พิจารณาแล้ว" ให้ทุกหัวข้อ)
  import { tick, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { HEALTH } from './lib/mreview.js'
  import { fmtWhen } from './lib/changeNote.js'
  import Icon from './Icon.svelte'

  export let m
  export let me = null
  export let topic = null // หัวข้อที่กางอยู่ (ผูกกับแผงหลัก: คลิกประเด็น → กางหัวข้อนั้น)
  const dispatch = createEventDispatcher()

  $: editable = !!m.can?.edit
  $: checkOf = (k) => m.completeness.checks.find((c) => c.key === k)
  $: inputOf = (k) => m.inputs.find((x) => x.key === k) || { records: [] }
  const METRIC_TOPICS = ['objectives', 'processes', 'conformity', 'customers', 'suppliers', 'measurement']

  // ฟอร์มของหัวข้อที่กาง (คัดลอกจาก m เมื่อเปลี่ยนหัวข้อหรือข้อมูลถูกบันทึก)
  let draft = null, loadedKey = '', busy = false, err = ''
  $: cur = m.topics.find((t) => t.key === topic) || null
  $: { const k = cur ? `${cur.key}:${m.version}` : ''; if (k !== loadedKey) { loadedKey = k; reset() } }
  let scrolledTo = null
  $: if (topic !== scrolledTo) { scrolledTo = topic; if (topic) tick().then(() => document.getElementById('mri-' + topic)?.scrollIntoView({ behavior: 'smooth', block: 'nearest' })) }
  function reset() {
    err = ''
    if (!cur) { draft = null; return }
    draft = JSON.parse(JSON.stringify(inputOf(cur.key)))
    draft.manual = (draft.records || []).filter((r) => r.source !== 'system')
    for (const r of draft.manual) r.metric = r.metric || { direction: 'gte' }
  }
  $: system = cur ? (inputOf(cur.key).records || []).filter((r) => r.source === 'system') : []
  $: dirty = !!(draft && cur && JSON.stringify(strip(draft)) !== JSON.stringify(strip(withManual(inputOf(cur.key)))))
  function withManual(i) { return { ...i, manual: (i.records || []).filter((r) => r.source !== 'system') } }
  function strip(d) { return { discussion: d.discussion, decision: d.decision, notApplicable: d.notApplicable, reviewed: d.reviewed, manual: d.manual } }

  function addRecord() {
    draft.manual = [...draft.manual, { id: '', title: '', owner: '', status: 'good', note: '', evidence: [{ code: '', title: '', url: '' }], metric: { direction: 'gte' } }]
  }
  function removeRecord(i) { draft.manual = draft.manual.filter((_, j) => j !== i) }
  function addEvidence(r) { r.evidence = [...r.evidence, { code: '', title: '', url: '' }]; draft = draft }
  function removeEvidence(r, j) { r.evidence = r.evidence.filter((_, k) => k !== j); draft = draft }

  async function save(next = false) {
    busy = true; err = ''
    const num = (v) => (v === '' || v == null || isNaN(+v) ? null : +v)
    const records = draft.manual.map((r) => ({ ...r, metric: { ...r.metric, actual: num(r.metric.actual), target: num(r.metric.target), previous: num(r.metric.previous) } }))
    const r = await api.mrInput(m.id, m.version, { key: cur.key, discussion: draft.discussion, decision: draft.decision, notApplicable: draft.notApplicable, reviewed: draft.reviewed, records })
    busy = false
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; return }
    dispatch('saved', r)
    if (next) {
      const idx = m.topics.findIndex((t) => t.key === cur.key)
      topic = idx + 1 < m.topics.length ? m.topics[idx + 1].key : null
    }
  }
  async function markAndNext() { draft.reviewed = true; await save(true) }
  function pick(k) {
    if (dirty && !confirm('มีข้อมูลที่ยังไม่บันทึกในหัวข้อนี้ — เปลี่ยนหัวข้อโดยไม่บันทึก?')) return
    topic = topic === k ? null : k
  }
  const evClick = (x) => { if (x.url) window.open(x.url, '_blank', 'noopener'); else if (x.code) dispatch('doc', x.code) }
  const lvCls = (s) => (s === 'good' ? 'good' : s === 'critical' ? 'critical' : 'attention')
</script>

<ul class="ck">
  {#each m.topics as t, i}
    {@const c = checkOf(t.key)}
    {@const inp = inputOf(t.key)}
    {@const nSys = (inp.records || []).filter((r) => r.source === 'system').length}
    {@const nMan = (inp.records || []).length - nSys}
    <li id="mri-{t.key}" class:on={topic === t.key}>
      <button class="ck-r" on:click={() => pick(t.key)} aria-expanded={topic === t.key} title={c?.reason}>
        <span class="ck-i {inp.reviewed ? 'rv' : c?.pass ? 'ok' : 'no'}">{#if inp.reviewed || c?.pass}<Icon name="check" size={12} stroke={3} />{:else}{i + 1}{/if}</span>
        <span class="ck-t">{t.title}<span class="ck-c">{t.clause.replace('9.3.2 ', '')}</span></span>
        <span class="ck-n">{#if inp.notApplicable}ไม่เกี่ยวข้อง{:else if nSys || nMan}{nSys + nMan} รายการ{:else}ไม่มีข้อมูล{/if}</span>
      </button>

      {#if topic === t.key && draft}
        <div class="ck-d">
          <p class="fh !m-0">{c?.reason}{#if draft.reviewedBy} · พิจารณาโดย {draft.reviewedBy} {fmtWhen(draft.reviewedAt)}{/if}</p>

          <div class="sub">ข้อมูลจากระบบ ({system.length})</div>
          {#if !system.length}
            <p class="fh !m-0">ระบบยังไม่มีข้อมูลหัวข้อนี้{editable ? ' — เพิ่มเองด้านล่าง หรือระบุว่าไม่เกี่ยวข้อง' : ''}</p>
          {:else}
            {#each system as r}
              <div class="rec">
                <div class="rec-h"><span class="lv lv-{lvCls(r.status)}">{HEALTH[r.status] || r.status}</span><b>{r.title}</b></div>
                {#if r.note}<div class="rec-n">{r.note}</div>{/if}
                {#if r.evidence?.length}<div class="evs">{#each r.evidence as x}<button class="ev" title={x.title} on:click={() => evClick(x)}>{x.code || x.title}</button>{/each}</div>{/if}
              </div>
            {/each}
          {/if}

          {#if draft.manual.length || editable}<div class="sub">บันทึกเพิ่มเอง ({draft.manual.length})</div>{/if}
          {#each draft.manual as r, ri}
            <div class="rec">
              {#if editable}
                <div class="fgrid">
                  <label class="fld"><span class="fl">เรื่อง <em>*</em></span><input bind:value={r.title} placeholder="เช่น อัตราของเสียสายแผงรั้ว" /></label>
                  <label class="fld"><span class="fl">สถานะ</span><select bind:value={r.status}><option value="good">เป็นไปตามแผน</option><option value="attention">ต้องติดตาม</option><option value="critical">วิกฤต</option></select></label>
                  <label class="fld"><span class="fl">ผู้รับผิดชอบ</span><input bind:value={r.owner} /></label>
                </div>
                {#if METRIC_TOPICS.includes(t.key)}
                  <div class="mgrid">
                    <label class="fld"><span class="fl">ผลจริง</span><input inputmode="decimal" bind:value={r.metric.actual} /></label>
                    <label class="fld"><span class="fl">เป้าหมาย</span><input inputmode="decimal" bind:value={r.metric.target} /></label>
                    <label class="fld"><span class="fl">รอบก่อน</span><input inputmode="decimal" bind:value={r.metric.previous} /></label>
                    <label class="fld"><span class="fl">หน่วย</span><input bind:value={r.metric.unit} placeholder="%" /></label>
                    <label class="fld"><span class="fl">ทิศทาง</span><select bind:value={r.metric.direction}><option value="gte">ยิ่งมากยิ่งดี (≥)</option><option value="lte">ยิ่งน้อยยิ่งดี (≤)</option></select></label>
                  </div>
                {/if}
                <label class="fld"><span class="fl">รายละเอียด</span><textarea rows="2" bind:value={r.note}></textarea></label>
                <div class="fld"><span class="fl">หลักฐาน (รหัสเอกสาร/เลขที่ หรือ ลิงก์) <em>*</em></span>
                  {#each r.evidence as x, j}
                    <div class="evrow">
                      <input bind:value={x.code} placeholder="รหัส เช่น FM-MR-006" aria-label="รหัสหลักฐาน" />
                      <input bind:value={x.title} placeholder="ชื่อหลักฐาน" aria-label="ชื่อหลักฐาน" />
                      <input bind:value={x.url} placeholder="https://… (ถ้ามี)" aria-label="ลิงก์หลักฐาน" />
                      <button class="ibtn" aria-label="ลบหลักฐาน" on:click={() => removeEvidence(r, j)}><Icon name="x" size={14} /></button>
                    </div>
                  {/each}
                </div>
                <div class="rec-f">
                  <button class="more-tg" on:click={() => addEvidence(r)}><Icon name="plus" size={14} /> หลักฐาน</button>
                  <button class="link-danger" on:click={() => removeRecord(ri)}>ลบระเบียนนี้</button>
                </div>
              {:else}
                <div class="rec-h"><span class="lv lv-{lvCls(r.status)}">{HEALTH[r.status]}</span><b>{r.title}</b>
                  {#if r.metric?.actual != null}<span class="fh">{r.metric.actual}{r.metric.unit || ''} / เป้า {r.metric.direction === 'lte' ? '≤' : '≥'} {r.metric.target}{r.metric.unit || ''}</span>{/if}</div>
                {#if r.note}<div class="rec-n">{r.note}</div>{/if}
                {#if r.evidence?.length}<div class="evs">{#each r.evidence as x}<button class="ev" title={x.title} on:click={() => evClick(x)}>{x.code || x.title || x.url}</button>{/each}</div>{/if}
              {/if}
              <div class="fh by">บันทึกโดย {r.author || me?.name}</div>
            </div>
          {/each}
          {#if editable}<button class="more-tg" on:click={addRecord}><Icon name="plus" size={14} /> เพิ่มระเบียน</button>{/if}

          {#if editable || draft.discussion || draft.decision || draft.notApplicable}
            <div class="sub">การพิจารณาในที่ประชุม</div>
            <label class="fld"><span class="fl">ข้ออภิปราย</span><textarea rows="2" bind:value={draft.discussion} disabled={!editable}></textarea></label>
            <label class="fld"><span class="fl">มติฝ่ายบริหาร (9.3.3)</span><textarea rows="2" bind:value={draft.decision} disabled={!editable} placeholder="การตัดสินใจ/โอกาสปรับปรุง/การเปลี่ยนแปลงระบบ/ทรัพยากรที่ต้องการ"></textarea></label>
            <label class="fld"><span class="fl">ไม่เกี่ยวข้องในรอบนี้ (ระบุเหตุผล)</span><input bind:value={draft.notApplicable} disabled={!editable} placeholder="เว้นว่างถ้าเกี่ยวข้อง" /></label>
          {/if}
          {#if editable}
            <label class="chk"><input type="checkbox" bind:checked={draft.reviewed} /><span>พิจารณาหัวข้อนี้แล้ว (ไม่บังคับ — ระบบทำให้เมื่อส่งอนุมัติ)</span></label>
            {#if err}<div class="merr">{err}</div>{/if}
            <div class="rec-f">
              <button class="btn-sec" disabled={busy || !dirty} on:click={() => save(false)}>บันทึก</button>
              <button class="btn-sec" disabled={busy} on:click={markAndNext}>พิจารณาแล้ว · หัวข้อถัดไป</button>
            </div>
          {/if}
        </div>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .ck { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 10px; overflow: hidden; }
  .ck li + li { border-top: 1px solid var(--line); }
  .ck li { scroll-margin-top: 12px; }
  .ck li.on { background: #F7FAFE; }
  .ck-r { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px 12px; border: 0; background: none; font: inherit; text-align: left; cursor: pointer; }
  .ck-r:hover { background: #F8FAFC; }
  .ck-i { flex: none; width: 22px; height: 22px; border-radius: 50%; display: grid; place-items: center; font-size: 11px; font-weight: 600; border: 1.5px solid var(--line); color: var(--faint); background: #fff; }
  .ck-i.ok { border-color: #9FD3B5; color: var(--ok); background: #EAF7F0; }
  .ck-i.rv { border-color: var(--ok); color: #fff; background: var(--ok); }
  .ck-t { flex: 1; min-width: 0; font-size: 13.5px; color: var(--ink); }
  .ck-c { margin-left: 6px; font-size: 11.5px; color: var(--faint); }
  .ck-n { flex: none; font-size: 12px; color: var(--mut); white-space: nowrap; }
  .ck-d { padding: 4px 12px 14px 44px; display: flex; flex-direction: column; gap: 8px; }
  .sub { margin-top: 6px; font-size: 12.5px; font-weight: 600; color: var(--mut); }
  .rec { border: 1px solid var(--line); border-radius: 10px; padding: 10px; background: #fff; display: flex; flex-direction: column; gap: 8px; }
  .rec-h { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 8px; font-size: 13.5px; }
  .rec-h b { font-weight: 600; overflow-wrap: anywhere; }
  .rec-n { font-size: 13px; color: var(--ink); line-height: 1.5; white-space: pre-line; overflow-wrap: anywhere; }
  .rec-f { display: flex; justify-content: space-between; align-items: center; gap: 8px; flex-wrap: wrap; }
  .by { font-size: 11.5px; }
  .lv { flex: none; font-size: 11.5px; font-weight: 600; padding: 1px 8px; border-radius: 999px; background: #FDF3E1; color: var(--warn); white-space: nowrap; }
  .lv.lv-critical { background: #FDECEA; color: var(--danger); }
  .lv.lv-good { background: #E5F5EC; color: var(--ok); }
  .evs { display: flex; flex-wrap: wrap; gap: 6px; }
  .ev { padding: 1px 9px; border-radius: 999px; border: 1px solid var(--line); background: var(--canvas); font: inherit; font-size: 12px; color: var(--brand); cursor: pointer; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fgrid { grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); }
  .mgrid { display: grid; grid-template-columns: repeat(auto-fit, minmax(96px, 1fr)); gap: 8px; }
  .evrow { display: grid; grid-template-columns: 1fr 1.3fr 1.3fr auto; gap: 6px; align-items: center; }
  .evrow input { min-width: 0; }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 13.5px; color: var(--ink); }
  @media (max-width: 560px) {
    .ck-d { padding-left: 12px; }
    .ck-c { display: none; }
    .evrow { grid-template-columns: 1fr auto; }
    .evrow input:nth-child(2), .evrow input:nth-child(3) { grid-column: 1; }
  }
</style>
