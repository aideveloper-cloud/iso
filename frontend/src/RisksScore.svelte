<script context="module">
  // คะแนนความเสี่ยง = โอกาสเกิด × ผลกระทบ (1–5) → ระดับ สูง ≥ 15 · กลาง 8–14 · ต่ำ ≤ 7 (ตรงกับ api/src/risks.rs)
  export const lvl = (s) => (s >= 15 ? 'high' : s >= 8 ? 'medium' : s > 0 ? 'low' : '')
  export const LEVEL = { high: 'สูง', medium: 'กลาง', low: 'ต่ำ' }
  export const L_TEXT = ['', 'น้อยมาก', 'น้อย', 'ปานกลาง', 'สูง', 'สูงมาก']
  export const I_TEXT = ['', 'น้อยมาก', 'น้อย', 'ปานกลาง', 'มาก', 'รุนแรง']
</script>

<script>
  // ตัวเลือกคะแนนแบบตาราง 5×5: แตะช่องเดียว = เลือกทั้งโอกาสเกิดและผลกระทบ แสดงระดับทันที
  export let l = 3 // โอกาสเกิด
  export let i = 3 // ผลกระทบ (หรือประโยชน์ สำหรับโอกาส)
  export let disabled = false
  export let opp = false // โอกาส: ใช้คำว่า "ประโยชน์" และโทนสีฟ้า
  export let prev = null // [l, i] คะแนนเดิม (แสดงกรอบประ)
  export let allowNone = false // ระดับเป้าหมาย: เลือก "ไม่ระบุ" ได้ (0×0)
  $: iName = opp ? 'ประโยชน์' : 'ผลกระทบ'
  $: score = (Number(l) || 0) * (Number(i) || 0)
  $: lv = lvl(score)
  function pick(a, b) { if (disabled) return; l = a; i = b }
</script>

<div class="rs" class:dis={disabled} class:opp>
  <div class="rs-grid" role="group" aria-label="เลือกโอกาสเกิด × {iName}">
    <span class="rs-ax-y">โอกาสเกิด</span>
    {#each [5, 4, 3, 2, 1] as a}
      <span class="rs-lab">{a}</span>
      {#each [1, 2, 3, 4, 5] as b}
        <button type="button" class="rs-c c-{lvl(a * b)}" class:on={l === a && i === b} class:was={prev && prev[0] === a && prev[1] === b && !(l === a && i === b)}
          {disabled} aria-pressed={l === a && i === b} aria-label="โอกาสเกิด {a} {L_TEXT[a]} × {iName} {b} {I_TEXT[b]} = {a * b}"
          title="{a} × {b} = {a * b}" on:click={() => pick(a, b)}>{l === a && i === b ? a * b : ''}</button>
      {/each}
    {/each}
    <span></span><span></span>
    {#each [1, 2, 3, 4, 5] as b}<span class="rs-lab">{b}</span>{/each}
    <span></span><span class="rs-ax-x">{iName} →</span>
  </div>
  <div class="rs-out">
    {#if score}
      <span class="sp l-{lv}" class:o={opp}>{LEVEL[lv]} {score}</span>
      <span class="rs-txt">โอกาสเกิด <b>{l}</b> {L_TEXT[l]}<br />{iName} <b>{i}</b> {I_TEXT[i]}</span>
      {#if prev && prev[0] * prev[1] !== score}<span class="rs-prev">เดิม {prev[0]}×{prev[1]} = {prev[0] * prev[1]} ({LEVEL[lvl(prev[0] * prev[1])]})</span>{/if}
    {:else}
      <span class="rs-txt">ยังไม่ระบุ</span>
    {/if}
    {#if allowNone && score && !disabled}<button type="button" class="rs-clear" on:click={() => { l = 0; i = 0 }}>ไม่ระบุ</button>{/if}
  </div>
</div>

<style>
  .rs { display: flex; gap: 16px; align-items: center; flex-wrap: wrap; }
  .rs-grid { display: grid; grid-template-columns: 14px 14px repeat(5, 34px); gap: 3px; align-items: center; }
  .rs-ax-y { grid-row: 1 / 6; grid-column: 1; writing-mode: vertical-rl; transform: rotate(180deg); font-size: 11px; color: var(--mut); text-align: center; }
  .rs-ax-x { grid-column: 3 / 8; font-size: 11px; color: var(--mut); text-align: center; }
  .rs-lab { font-size: 11px; color: var(--faint); text-align: center; }
  .rs-c { height: 30px; border: 0; border-radius: 6px; font: inherit; font-size: 13px; font-weight: 700; color: #fff; cursor: pointer; padding: 0; transition: transform .08s; }
  .rs-c.c-low { background: #D6EFE0; }
  .rs-c.c-medium { background: #FBE7BE; }
  .rs-c.c-high { background: #F8CFCB; }
  .opp .rs-c.c-low { background: #E3ECF8; }
  .opp .rs-c.c-medium { background: #C5D8F2; }
  .opp .rs-c.c-high { background: #9DBCE8; }
  .rs-c:hover:not(:disabled) { transform: scale(1.08); }
  .rs-c.on.c-low { background: var(--ok); }
  .rs-c.on.c-medium { background: var(--warn); }
  .rs-c.on.c-high { background: var(--danger); }
  .opp .rs-c.on { background: var(--brand); }
  .rs-c.on { box-shadow: 0 0 0 2px #fff, 0 0 0 4px var(--ink); }
  .rs-c.was { outline: 2px dashed var(--ink); outline-offset: -3px; }
  .rs-c:focus-visible { outline: 2px solid var(--brand); outline-offset: 2px; }
  .dis .rs-c { cursor: default; }
  .dis .rs-c:not(.on):not(.was) { opacity: .55; }
  .rs-out { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; min-width: 0; }
  .rs-txt { font-size: 13px; color: var(--mut); line-height: 1.5; }
  .rs-txt b { color: var(--ink); }
  .rs-prev { font-size: 12.5px; color: var(--faint); }
  .rs-clear { border: 0; background: none; padding: 0; font: inherit; font-size: 12.5px; color: var(--brand); cursor: pointer; text-decoration: underline; }
  .sp { display: inline-block; padding: 3px 12px; border-radius: 999px; font-size: 15px; font-weight: 700; white-space: nowrap; }
  .sp.l-high { background: #FDECEA; color: var(--danger); }
  .sp.l-medium { background: #FDF3E1; color: var(--warn); }
  .sp.l-low { background: #E5F5EC; color: var(--ok); }
  .sp.o { background: #E8EEF8; color: var(--brand); }
</style>
