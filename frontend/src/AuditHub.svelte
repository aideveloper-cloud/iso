<script>
  // เตรียม Audit: ความพร้อม (รายการตรวจจากข้อมูลจริง) · ตามข้อกำหนด 4–10 · ดัชนีเอกสาร (พิมพ์ให้ Auditor)
  //   แท็บมุมมองอยู่บนสุดของกล่องรายการ · คลิกแถว → แผงขวาแสดงหลักฐานและปุ่มไปหน้าที่ต้องแก้
  import { onMount } from 'svelte'
  import { api } from './lib/api.js'
  import Readiness from './Readiness.svelte'
  import Clauses from './Clauses.svelte'
  import Audit from './Audit.svelte'
  import AuditHubTabs from './AuditHubTabs.svelte'
  import Icon from './Icon.svelte'

  export let docs = []
  export let me = null

  const KEYS = ['ready', 'clause', 'index']
  let view = 'ready'
  let r = null, err = '', busy = false
  let clauseFocus = ''

  try { const v = localStorage.getItem('auditView'); if (KEYS.includes(v)) view = v } catch (e) {}
  $: try { localStorage.setItem('auditView', view) } catch (e) {}

  async function load() {
    busy = true
    err = ''
    try { const x = await api.readiness(); if (x?.error) throw new Error(x.error); r = x } catch (e) { err = 'คำนวณความพร้อมไม่สำเร็จ: ' + e.message }
    busy = false
  }
  onMount(load)
  // เอกสารเปลี่ยน (เช่น อนุมัติ DCR) → คำนวณใหม่
  let seen = docs
  $: if (docs !== seen) { seen = docs; if (r) load() }

  $: counts = {
    ready: r ? r.critical + r.warnings : null,
    clause: r ? (r.clauses || []).filter((c) => c.status !== 'pass').length : null,
    index: docs.length,
  }
  function toClause(ev) { clauseFocus = ev.detail; view = 'clause' }
</script>

<div class="pg">
  <div class="pg-head no-print">
    <div class="min-w-0">
      <h1 class="pg-title">เตรียม Audit</h1>
      <p class="pg-sub">
        {#if r}พร้อมรับการตรวจ <b>{r.score}%</b> · วิกฤต {r.critical} · ต้องติดตาม {r.warnings} · ผ่าน {r.passed}/{r.total}
        {:else}ตรวจหลักฐานจากข้อมูลจริงในระบบตาม ISO 9001:2015{/if}
      </p>
    </div>
    {#if view === 'index'}<div class="pg-act"><button class="btn-pri" on:click={() => window.print()}><Icon name="printer" size={16} /> พิมพ์รายการ</button></div>{/if}
  </div>

  {#if view === 'index'}
    <Audit {docs} on:open><svelte:fragment slot="tabs"><AuditHubTabs bind:view {counts} /></svelte:fragment></Audit>
  {:else if err || !r}
    <section class="bx">
      <AuditHubTabs bind:view {counts} />
      {#if err}<div class="merr m-4"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>
      {:else}<div class="loadwrap !py-12"><span class="spin"></span></div>{/if}
    </section>
  {:else if view === 'ready'}
    <Readiness {r} {me} {busy} on:reload={load} on:open on:goto on:clause={toClause}><svelte:fragment slot="tabs"><AuditHubTabs bind:view {counts} /></svelte:fragment></Readiness>
  {:else}
    <Clauses {r} bind:focus={clauseFocus} on:open on:goto><svelte:fragment slot="tabs"><AuditHubTabs bind:view {counts} /></svelte:fragment></Clauses>
  {/if}
</div>
