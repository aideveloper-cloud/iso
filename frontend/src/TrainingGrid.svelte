<script>
  // ตาราง Matrix พนักงาน × ข้อกำหนด (มุมมองเสริม) — คลิกชื่อเพื่อเปิดแผงของพนักงาน
  import { createEventDispatcher } from 'svelte'
  import { DEPTNAME } from './lib/const.js'
  export let rows = []
  export let reqs = []
  export let selCode = ''
  const dispatch = createEventDispatcher()

  const STATUS = { met: 'ผ่าน', expired: 'หมดอายุ', pending: 'รอรับทราบ', outdated: 'ต้องรับทราบฉบับใหม่', missing: 'ยังขาด' }
  const MARK = { met: '✓', expired: '!', pending: '…', outdated: '↻', missing: '✗' }
  const TARGET = { all: 'ทุกคน', dept: 'แผนก', position: 'ตำแหน่ง', emp: 'พนักงาน' }
  const tgt = (r) => (r.targetType === 'all' ? 'ทุกคน' : `${TARGET[r.targetType]} ${r.targetType === 'dept' ? DEPTNAME[r.target] || r.target : r.target}`)
</script>

<div class="gx-wrap">
  <table class="gx">
    <thead>
      <tr><th class="gx-name">พนักงาน</th><th class="gx-n">ผ่าน</th>
        {#each reqs as r (r.id)}<th class="gx-col" title="{r.title} · {tgt(r)}{r.validityMonths ? ` · ทบทวนทุก ${r.validityMonths} เดือน` : ''}"><span>{r.title}</span></th>{/each}</tr>
    </thead>
    <tbody>
      {#each rows as e (e.code)}
        <tr class:sel={selCode === e.code}>
          <th class="gx-name"><button on:click={() => dispatch('person', e)}><b>{e.name}</b><span>{e.code} · {DEPTNAME[e.dept] || e.dept}</span></button></th>
          <td class="gx-n" class:bad={e.met < e.required}>{e.met}/{e.required}</td>
          {#each reqs as r (r.id)}
            {@const c = e.cells[r.id]}
            <td class="gx-c {c ? 'g-' + c.status : ''}" title={c ? `${STATUS[c.status]} — ${c.detail}${c.date ? ' · ' + c.date : ''}${c.expires ? ' · หมดอายุ ' + c.expires : ''}` : 'ไม่ต้องผ่าน'}>{c ? MARK[c.status] : ''}</td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
<p class="gx-legend">
  <span class="gx-c g-met">✓</span> ผ่าน <span class="gx-c g-expired">!</span> หมดอายุ <span class="gx-c g-pending">…</span> รอรับทราบ
  <span class="gx-c g-outdated">↻</span> ต้องรับทราบฉบับใหม่ <span class="gx-c g-missing">✗</span> ยังขาด · ช่องว่าง = ไม่ต้องผ่าน · คลิกชื่อเพื่อดูรายละเอียด
</p>

<style>
  .gx-wrap { overflow: auto; max-height: calc(100vh - 330px); min-height: 200px; }
  .gx { border-collapse: separate; border-spacing: 0; font-size: 13px; }
  .gx th, .gx td { border-bottom: 1px solid var(--line); border-right: 1px solid var(--line); padding: 6px 8px; background: #fff; }
  .gx thead th { position: sticky; top: 0; z-index: 2; background: #F8FAFC; font-weight: 600; color: var(--mut); vertical-align: bottom; }
  .gx .gx-name { position: sticky; left: 0; z-index: 1; text-align: left; min-width: 170px; max-width: 220px; }
  .gx thead .gx-name { z-index: 3; }
  .gx-name button { display: flex; flex-direction: column; border: 0; background: none; padding: 0; font: inherit; text-align: left; cursor: pointer; }
  .gx-name button b { font-weight: 500; color: var(--ink); }
  .gx-name button span { font-size: 11.5px; color: var(--mut); font-weight: 400; }
  .gx-name button:hover b { color: var(--brand); text-decoration: underline; }
  tr.sel .gx-name, tr.sel td { background: var(--brand-light); }
  .gx-n { text-align: center; white-space: nowrap; font-weight: 600; }
  .gx-n.bad { color: var(--danger); }
  .gx-col { height: 130px; width: 34px; padding: 6px 4px !important; }
  .gx-col span { writing-mode: vertical-rl; transform: rotate(180deg); display: inline-block; max-height: 120px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; }
  .gx-c { text-align: center; font-weight: 700; width: 34px; }
  .g-met { background: #E5F5EC !important; color: var(--ok); }
  .g-expired, .g-missing { background: #FDECEA !important; color: var(--danger); }
  .g-pending, .g-outdated { background: #FDF3E1 !important; color: var(--warn); }
  .gx-legend { margin: 0; padding: 10px 14px; font-size: 12.5px; color: var(--mut); line-height: 2; border-top: 1px solid var(--line); }
  .gx-legend .gx-c { display: inline-block; width: 22px; border-radius: 5px; margin-left: 6px; }
</style>
