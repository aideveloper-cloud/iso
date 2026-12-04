<script>
  // แถบลงนาม — หน้าตาแบบช่องลงนามท้ายใบกระดาษ: หัวช่อง · ลายเซ็นบนเส้น · ชื่อ · วันที่
  //   slots: [{ key, label, signed: { name, image, at, byName } | null, action: bool, wait: 'ข้อความรอ' }]
  //   ช่องที่ action=true มีปุ่ม "ลงนาม" บนเส้น → dispatch('sign', key)
  import { createEventDispatcher } from 'svelte'
  import Icon from './Icon.svelte'
  export let slots = []
  export let title = 'ลงนาม'
  const dispatch = createEventDispatcher()
  const when = (s) => { if (!s) return ''; const d = new Date(s); return isNaN(d) ? s.slice(0, 10) : d.toLocaleDateString('th-TH', { day: 'numeric', month: 'short', year: '2-digit' }) }
</script>

<section class="sgn" aria-label={title} style="--n:{slots.length}">
  {#each slots as s (s.key)}
    <div class="ss-col" class:act={s.action && !s.signed}>
      <div class="ss-lab">{s.label}</div>
      <div class="ss-line">
        {#if s.signed}
          {#if s.signed.image}<img src={s.signed.image} alt="ลายเซ็น {s.signed.name}" />{:else}<span class="ss-ok"><Icon name="check" size={14} /> ลงนามแล้ว</span>{/if}
        {:else if s.action}
          <button class="ss-btn" on:click={() => dispatch('sign', s.key)}><Icon name="pen-line" size={14} /> ลงนาม</button>
        {:else}
          <span class="ss-wait">{s.wait || '—'}</span>
        {/if}
      </div>
      <div class="ss-name">{s.signed?.name || ' '}</div>
      <div class="ss-date">{#if s.signed}{when(s.signed.at)}{#if s.signed.byName} · แทนโดย {s.signed.byName}{/if}{:else}&nbsp;{/if}</div>
    </div>
  {/each}
</section>

<style>
  .sgn { display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); background: #fff; border: 1px solid var(--line); border-radius: 10px; }
  .ss-col { display: flex; flex-direction: column; align-items: center; text-align: center; padding: 10px 12px 10px; min-width: 0; }
  .ss-col + .ss-col { border-left: 1px solid var(--line); }
  .ss-lab { font-size: 12px; color: var(--mut); }
  .ss-col.act .ss-lab { color: var(--ink); font-weight: 600; }
  .ss-line { width: 100%; max-width: 220px; height: 52px; display: flex; align-items: flex-end; justify-content: center; border-bottom: 1px solid #C9D1DE; padding-bottom: 4px; margin-top: 2px; }
  .ss-line img { max-height: 48px; max-width: 100%; object-fit: contain; }
  .ss-btn { flex: none; width: auto; display: inline-flex; align-items: center; gap: 5px; height: 30px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--side-bg, #0A2454); background: #fff; color: var(--side-bg, #0A2454); font: inherit; font-size: 13px; font-weight: 600; cursor: pointer; }
  .ss-btn:hover { background: var(--side-bg, #0A2454); color: #fff; }
  .ss-ok { display: inline-flex; align-items: center; gap: 4px; font-size: 12.5px; color: #3D7A12; }
  .ss-wait { font-size: 12.5px; color: #9AA4B5; }
  .ss-name { margin-top: 4px; font-size: 13px; font-weight: 600; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-height: 18px; }
  .ss-date { font-size: 11.5px; color: var(--mut); max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  @media (max-width: 560px) {
    .sgn { grid-template-columns: repeat(min(var(--n), 2), minmax(0, 1fr)); }
    .ss-col:nth-child(2n+1) { border-left: 0; }
    .ss-col:nth-child(n+3) { border-top: 1px solid var(--line); }
  }
</style>
