<script>
  // เมนู "บันทึกที่กรอกแล้ว" — ค้นและเปิดใบที่กรอกแล้วของทุกแบบฟอร์มจากที่เดียว
  //   ซ้าย: แบบฟอร์มที่มีบันทึก (เฉพาะที่ผู้ใช้มีสิทธิ์เห็น ตาม VIEW_SCOPE) · ขวา: รายการใบของแบบฟอร์มที่เลือก (FormRecords)
  //   ข้อมูลจาก GET /api/forms/browse (ไม่รวมร่าง/ยกเลิก)
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import { MODULE_FORMS } from './lib/const.js'
  import FormRecords from './FormRecords.svelte'
  import Icon from './Icon.svelte'
  export let me = null
  const dispatch = createEventDispatcher()

  let forms = null, all = false, err = '', q = '', sel = ''
  async function load() {
    err = ''
    try { const r = await api.formBrowse(); if (r.error) throw new Error(r.error); forms = r.forms || []; all = !!r.all }
    catch (e) { err = 'โหลดรายการแบบฟอร์มไม่สำเร็จ: ' + e.message; forms = forms || [] }
    // จำแบบฟอร์มที่เปิดล่าสุด (เฉพาะจอกว้าง — มือถือเริ่มที่รายการ)
    if (!sel && innerWidth > 900) { try { const s = localStorage.getItem('recsForm'); if (s && forms.some((f) => f.formCode === s)) sel = s } catch (e) {} }
  }
  onMount(load)
  function pick(code) { sel = code; try { localStorage.setItem('recsForm', code) } catch (e) {} }

  $: needle = q.trim().toLowerCase()
  $: shown = (forms || []).filter((f) => !needle || f.formCode.toLowerCase().includes(needle) || (f.title || '').toLowerCase().includes(needle))
  $: groups = Object.entries(shown.reduce((m, f) => { const d = f.formCode.split('-')[1] || 'อื่น ๆ'; (m[d] ||= []).push(f); return m }, {})).sort((a, b) => a[0].localeCompare(b[0]))
  $: total = (forms || []).reduce((n, f) => n + f.count, 0)
  $: cur = (forms || []).find((f) => f.formCode === sel)
  $: writer = me && me.role !== 'viewer'
  const thDate = (s) => { const d = (s || '').slice(0, 10); if (!/^\d{4}-\d{2}-\d{2}$/.test(d)) return ''; const [y, m, dd] = d.split('-'); return `${dd}/${m}/${(+y + 543) % 100}` }
</script>

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">บันทึกที่กรอกแล้ว</h1>
      <p class="pg-sub">{#if forms}{forms.length} แบบฟอร์ม · {total} ฉบับ{#if !all} · แสดงเฉพาะใบที่คุณมีสิทธิ์เห็น{/if}{:else}กำลังโหลด…{/if}</p>
    </div>
  </div>

  {#if err}<div class="merr"><span>{err}</span><button class="retry" on:click={load}>ลองใหม่</button></div>{/if}

  <div class="recs {sel ? 'has-sel' : ''}">
    <section class="bx recs-forms">
      <div class="ltools"><label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหารหัสหรือชื่อแบบฟอร์ม" aria-label="ค้นหาแบบฟอร์ม" /></label></div>
      {#if !forms}<div class="loadwrap !py-10"><span class="spin"></span></div>
      {:else if !shown.length}
        <div class="empty-state !py-10"><Icon name="files" size={34} stroke={1.5} /><p>{needle ? 'ไม่พบแบบฟอร์มที่ตรงกับคำค้น' : 'ยังไม่มีบันทึกที่คุณมีสิทธิ์เห็น'}</p></div>
      {:else}
        <div class="recs-scroll">
          {#each groups as [dept, fs]}
            <div class="rg-h">{dept}</div>
            <ul class="rlist">
              {#each fs as f (f.formCode)}
                <li><button class="rf {sel === f.formCode ? 'on' : ''}" aria-current={sel === f.formCode ? 'true' : undefined} on:click={() => pick(f.formCode)}>
                  <span class="rf-main"><b>{f.formCode}</b><span>{f.title || '—'}</span></span>
                  <span class="rf-n">{f.count}<small>{thDate(f.last)}</small></span>
                </button></li>
              {/each}
            </ul>
          {/each}
        </div>
      {/if}
    </section>

    <section class="bx recs-view">
      {#if cur}
        <header class="bx-h">
          <button class="ibtn m-back" aria-label="กลับไปรายการแบบฟอร์ม" on:click={() => (sel = '')}><Icon name="chevrons-left" size={18} /></button>
          <h2 class="min-w-0"><span class="rv-code">{cur.formCode}</span> {cur.title}</h2>
        </header>
        <div class="recs-body">
          {#key sel}
            <FormRecords formCode={sel} {me} canNew={writer && !MODULE_FORMS[sel]}
              on:new={() => dispatch('eform', { code: sel, mode: 'new' })}
              on:full={(e) => dispatch('goto', { tab: 'forms', ref: e.detail })}
              on:count={() => {}} />
          {/key}
        </div>
      {:else}
        <div class="empty-state !py-16"><Icon name="clipboard-list" size={40} stroke={1.5} /><p>เลือกแบบฟอร์มทางซ้ายเพื่อดูใบที่กรอกแล้ว</p></div>
      {/if}
    </section>
  </div>
</div>
