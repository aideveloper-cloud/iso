<script>
  // ตรวจหลักฐานตามข้อกำหนด ISO 9001:2015 ข้อ 4–10 (แผนผังจาก data/clauses.json)
  //   ตารางข้อกำหนดแยกหมวด → คลิกแถว: แผงขวาแสดงเอกสารหลักฐานและรายการตรวจระบบที่เกี่ยวข้อง
  import { createEventDispatcher } from 'svelte'
  import { RD_STATUS, byStatus } from './lib/readiness.js'
  import Icon from './Icon.svelte'

  export let r
  export let focus = '' // เลขข้อที่ต้องเปิดทันที (จากมุมมองความพร้อม)
  const dispatch = createEventDispatcher()

  const HEAD = {
    4: 'บริบทขององค์กร', 5: 'ภาวะผู้นำ', 6: 'การวางแผน', 7: 'การสนับสนุน',
    8: 'การปฏิบัติการ', 9: 'การประเมินสมรรถนะ', 10: 'การปรับปรุง',
  }
  let q = '', head = '', st = ''
  let sel = null

  $: if (focus) { sel = focus; focus = ''; q = ''; head = ''; st = '' }

  $: all = r.clauses || []
  $: needle = q.trim().toLowerCase()
  $: match = (c) => (!head || c.clause.split('.')[0] === head) && (!st || (st === 'open' ? c.status !== 'pass' : c.status === st)) &&
    (!needle || [c.clause, c.title, c.detail, ...c.docs.map((d) => d.code + ' ' + (d.name || ''))].some((s) => String(s || '').toLowerCase().includes(needle)))
  $: groups = Object.keys(HEAD).map((h) => {
    const items = all.filter((c) => c.clause.split('.')[0] === h)
    return { h, title: HEAD[h], worst: worst(items), items: items.filter(match) }
  }).filter((g) => g.items.length)
  $: shownN = groups.reduce((a, g) => a + g.items.length, 0)
  $: cur = sel ? all.find((c) => c.clause === sel) : null
  // รายการตรวจระบบ (ไม่ใช่แผนผังเอกสาร) ที่อยู่ในข้อเดียวกันหรือข้อย่อย
  $: related = cur
    ? (r.controls || []).filter((c) => c.category !== 'ข้อกำหนด' && (c.clause === cur.clause || c.clause.startsWith(cur.clause + '.') || cur.clause.startsWith(c.clause + '.'))).sort(byStatus)
    : []
  function worst(items) { return items.some((c) => c.status === 'critical') ? 'critical' : items.some((c) => c.status === 'warning') ? 'warning' : 'pass' }
  const docSt = (d) => (d.active && d.status === 'ใช้งาน' ? 'pass' : d.active ? 'warning' : 'critical')

  function openRow(c) { sel = c.clause }
  function closePanel() { sel = null }
  function onKey(k) { if (k.key === 'Escape' && cur) closePanel() }
  let shownUnmapped = false
</script>

<svelte:window on:keydown={onKey} />

<div class="split {cur ? 'has-panel' : ''}">
  <section class="bx list-bx">
    <slot name="tabs" />
    <div class="ltools">
      <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาเลขข้อ หัวข้อ หรือรหัสเอกสาร" aria-label="ค้นหาข้อกำหนด" /></label>
      <select class="lsel" bind:value={head} aria-label="หมวดข้อกำหนด">
        <option value="">ทุกข้อ (4–10)</option>
        {#each Object.entries(HEAD) as [h, t]}<option value={h}>ข้อ {h} · {t}</option>{/each}
      </select>
      <select class="lsel" bind:value={st} aria-label="สถานะ">
        <option value="">ทุกสถานะ</option>
        <option value="open">ต้องดำเนินการ</option>
        <option value="critical">วิกฤต</option>
        <option value="warning">ต้องติดตาม</option>
        <option value="pass">ผ่าน</option>
      </select>
    </div>

    {#if !shownN}
      <div class="empty-state !py-12"><Icon name="search" size={38} stroke={1.5} /><p>ไม่พบข้อกำหนดที่ตรงกับตัวกรอง</p></div>
    {:else}
      <table class="dtable">
        <thead><tr><th>ข้อ</th><th>หัวข้อ</th><th class="c-due">เอกสาร</th><th>สถานะ</th></tr></thead>
        <tbody>
          {#each groups as g (g.h)}
            <tr class="grp"><td colspan="4"><span class="gdot s-{g.worst}"></span>ข้อ {g.h} · {g.title}</td></tr>
            {#each g.items as c (c.clause)}
              <tr class:sel={sel === c.clause} tabindex="0" on:click={() => openRow(c)} on:keydown={(k) => k.key === 'Enter' && openRow(c)}>
                <td class="c-ref"><span class="ref">{c.clause}</span></td>
                <td class="c-title"><span class="t">{c.title}</span><span class="s">{c.detail}</span></td>
                <td class="c-due">{c.docs.length} ฉบับ</td>
                <td class="c-st"><span class="stp s-{c.status}">{RD_STATUS[c.status]}</span></td>
              </tr>
            {/each}
          {/each}
        </tbody>
      </table>
    {/if}
  </section>

  {#if cur}
    <aside class="dpanel" aria-label="ข้อ {cur.clause}">
      <header class="dp-h">
        <div class="min-w-0 flex-1">
          <div class="dp-ref">ข้อ {cur.clause} <span class="stp s-{cur.status}">{RD_STATUS[cur.status]}</span></div>
          <h2>{cur.title}</h2>
          {#if cur.required || cur.excludable}<p>{#if cur.required}ข้อกำหนดบังคับให้มีเอกสาร{/if}{#if cur.required && cur.excludable} · {/if}{#if cur.excludable}ยกเว้นได้ตามขอบเขต{/if}</p>{/if}
        </div>
        <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
      </header>
      <div class="dp-body">
        <div class="nextbox {cur.status === 'pass' ? 't-ok' : 't-act'}">
          <div class="nb-l">{cur.status === 'pass' ? 'มีหลักฐาน' : 'ต้องทำอะไร'}</div>
          <div class="nb-t">{cur.detail}</div>
          {#if cur.status !== 'pass'}
            <button class="btn-pri" on:click={() => dispatch('goto', { tab: 'reg' })}><Icon name="arrow-right" size={15} /> ไปที่ทะเบียนเอกสาร</button>
          {/if}
        </div>

        <details class="dsec" open>
          <summary>เอกสารหลักฐาน ({cur.docs.length})</summary>
          {#if cur.docs.length}
            <ul class="evl">
              {#each cur.docs as d}
                <li>
                  <button disabled={!d.name} on:click={() => dispatch('open', d.code)} title={d.name ? 'เปิดเอกสาร' : ''}>
                    <span class="ev-m"><span class="ev-c">{d.code}</span> <span class="ev-n">{d.name || '—'}</span>
                      <small>{#if d.rev}ฉบับ {d.rev}{/if}{#if d.eff} · บังคับใช้ {d.eff}{/if}</small></span>
                    <span class="stp s-{docSt(d)}">{d.status}</span>
                  </button>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="dtext mut">ยังไม่ได้ผูกเอกสารกับข้อนี้ — แก้ไขที่ <code>data/clauses.json</code></p>
          {/if}
        </details>

        {#if related.length}
          <details class="dsec" open>
            <summary>รายการตรวจระบบที่เกี่ยวข้อง ({related.length})</summary>
            <ul class="evl">
              {#each related as c}
                <li><div class="rel"><span class="stp s-{c.status}">{RD_STATUS[c.status]}</span><span><b>{c.title}</b><br /><span class="mut">{c.detail}</span></span></div></li>
              {/each}
            </ul>
          </details>
        {/if}

        <p class="meth"><Icon name="note" size={13} /> หลักฐานในหน้านี้คือระเบียบปฏิบัติ/แบบฟอร์มที่ควบคุมในทะเบียน ก่อนสรุปว่าสอดคล้อง Auditor ต้องสุ่มดูบันทึกการปฏิบัติจริง ความครบถ้วน และการนำไปใช้</p>
      </div>
    </aside>
  {/if}
</div>
{#if cur}<div class="dp-shade" on:click={closePanel} aria-hidden="true"></div>{/if}

{#if r.unmapped?.length}
  <section class="bx">
    <header class="bx-h">
      <h2>เอกสารที่ยังไม่ผูกกับข้อกำหนด <span class="lt-n">{r.unmapped.length}</span></h2>
      <button class="btn-sec" on:click={() => (shownUnmapped = !shownUnmapped)}>{shownUnmapped ? 'ซ่อน' : 'แสดงรายการ'}</button>
    </header>
    {#if shownUnmapped}
      <div class="chips">
        {#each r.unmapped as code}<button class="chip" title={r.docNames?.[code]} on:click={() => dispatch('open', code)}>{code}</button>{/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .stp.s-critical { background: #FDECEA; color: var(--danger); }
  .stp.s-warning { background: #FDF3E1; color: var(--warn); }
  .stp.s-pass { background: #E5F5EC; color: var(--ok); }
  .dtable .c-ref .ref { color: var(--brand); }
  .dtable tbody tr.grp { cursor: default; background: #F8FAFC; }
  .dtable tbody tr.grp td { padding: 8px 14px; font-size: 13px; font-weight: 600; color: var(--ink); }
  .gdot { display: inline-block; width: 9px; height: 9px; border-radius: 50%; margin-right: 8px; background: var(--ok); }
  .gdot.s-warning { background: var(--warn); }
  .gdot.s-critical { background: var(--danger); }
  @media (max-width: 760px) {
    .dtable tbody tr.grp { display: block !important; padding: 8px 12px; }
  }
  .evl { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .evl li + li { border-top: 1px solid var(--line); }
  .evl button { display: flex; align-items: center; gap: 10px; width: 100%; padding: 10px 2px; border: 0; background: none; font: inherit; text-align: left; cursor: pointer; }
  .evl button:hover:not(:disabled) { background: #F8FAFC; }
  .evl button:disabled { cursor: default; }
  .ev-m { flex: 1; min-width: 0; font-size: 13.5px; color: var(--ink); }
  .ev-m small { display: block; font-size: 12px; color: var(--mut); }
  .ev-c { font-weight: 600; color: var(--brand); }
  .rel { display: flex; gap: 10px; align-items: flex-start; padding: 10px 2px; font-size: 13.5px; color: var(--ink); }
  .rel .stp { flex-shrink: 0; }
  .mut { color: var(--mut); }
  .meth { margin: 0; font-size: 12.5px; color: var(--mut); line-height: 1.6; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; padding: 14px 16px; }
  .chip { padding: 4px 10px; border-radius: 999px; border: 1px solid var(--line); background: #fff; font: inherit; font-size: 12.5px; color: var(--brand); cursor: pointer; }
  .chip:hover { border-color: var(--brand-600); }
</style>
