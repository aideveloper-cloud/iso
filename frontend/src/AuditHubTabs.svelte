<script>
  // แท็บมุมมองของหน้าเตรียม Audit (วางไว้บนสุดของกล่องรายการในแต่ละมุมมอง)
  export let view = 'ready'
  export let counts = {}
  const VIEWS = [['ready', 'ความพร้อม'], ['clause', 'ตามข้อกำหนด 4–10'], ['index', 'ดัชนีเอกสาร']]
</script>

<div class="ltabs no-print" role="tablist" aria-label="มุมมอง">
  {#each VIEWS as [k, label]}
    <button role="tab" aria-selected={view === k} class:on={view === k} on:click={() => (view = k)}>{label}{#if counts[k] != null} <span class="lt-n">{counts[k]}</span>{/if}</button>
  {/each}
</div>
