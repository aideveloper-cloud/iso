<script>
  // กราฟเส้นย่อของตัวชี้วัด: ผล 12 งวดล่าสุด เทียบเส้นประเป้าหมาย · จุดเขียว = ถึงเป้า แดง = ไม่ถึง
  export let results = []
  export let target = 0
  export let w = 110
  export let h = 30
  export let fluid = false // true = ยืดเต็มความกว้างกล่อง (ใช้ในแผงขวา)
  export let label = (r) => String(r.actual)

  $: rs = (results || []).slice(-12)
  $: vals = rs.map((r) => Number(r.actual)).concat([Number(target)])
  $: lo = Math.min(...vals)
  $: span = Math.max(...vals) - lo || 1
  $: x = (i) => (rs.length === 1 ? w / 2 : 4 + (i * (w - 8)) / (rs.length - 1))
  $: y = (v) => h - 4 - ((v - lo) / span) * (h - 8)
  $: line = rs.map((r, i) => `${x(i)},${y(r.actual)}`).join(' ')
</script>

{#if rs.length}
  <svg class="ksp" class:fluid viewBox="0 0 {w} {h}" width={fluid ? '100%' : w} height={fluid ? undefined : h} role="img" aria-label="แนวโน้มผล {rs.length} งวด">
    <line x1="0" x2={w} y1={y(target)} y2={y(target)} class="tg" vector-effect="non-scaling-stroke" />
    <polyline points={line} class="ln" vector-effect="non-scaling-stroke" />
    {#each rs as r, i}<circle cx={x(i)} cy={y(r.actual)} r={fluid ? 3.5 : 2.5} class={r.met ? 'ok' : 'ng'}><title>{label(r)}</title></circle>{/each}
  </svg>
{:else}
  <span class="ksp-none">—</span>
{/if}

<style>
  .ksp { display: block; overflow: visible; }
  .tg { stroke: var(--faint); stroke-width: 1; stroke-dasharray: 3 3; }
  .ln { fill: none; stroke: var(--brand-600); stroke-width: 1.5; }
  .ok { fill: var(--ok); }
  .ng { fill: var(--danger); }
  .ksp-none { font-size: 12.5px; color: var(--faint); }
</style>
