<script>
  // การ์ดยืนยันคำสั่งแก้ไขข้อมูลจากผู้ช่วย AI — แสดง ค่าเดิม → ค่าใหม่ ให้ผู้ใช้ตรวจก่อน ข้อมูลจริงเปลี่ยนเมื่อกด "ยืนยันบันทึก" เท่านั้น (api/src/aiact.rs)
  import { onMount } from 'svelte'
  import { api } from './lib/api.js'
  import Icon from './Icon.svelte'
  export let id
  let a = null, busy = false, err = ''
  const STATUS = { proposed: 'รอคุณยืนยัน', running: 'กำลังบันทึก…', done: 'บันทึกแล้ว', failed: 'บันทึกไม่สำเร็จ', cancelled: 'ยกเลิกแล้ว', expired: 'หมดอายุ — สั่งใหม่' }
  async function load() { try { const r = await api.aiAction(id); if (!r.error) a = r; else err = r.error } catch (e) { err = 'โหลดรายการไม่สำเร็จ' } }
  onMount(load)
  async function go(fn) {
    busy = true; err = ''
    const { ok, body } = await fn(id)
    busy = false
    if (ok) a = body
    else { err = body.error || 'ไม่สำเร็จ'; await load() }
  }
</script>

<div class="aia-card" class:done={a?.status === 'done'} class:off={a && ['cancelled', 'expired', 'failed'].includes(a.status)}>
  {#if !a}<div class="mut text-[12px]">{err || 'กำลังโหลดรายการ…'}</div>
  {:else}
    <div class="aia-head"><Icon name={a.status === 'done' ? 'circle-check' : 'pencil'} size={14} /> <b>{a.summary}</b></div>
    <table class="aia-tbl">
      <thead><tr><th>รายการ</th><th>ค่าเดิม</th><th>ค่าใหม่</th></tr></thead>
      <tbody>{#each a.changes as c}<tr><td>{c.label}</td><td class="aia-old">{c.old}</td><td class="aia-new">{c.new}</td></tr>{/each}</tbody>
    </table>
    <div class="aia-foot">
      <span class="aia-st s-{a.status}">{STATUS[a.status] || a.status}{#if a.status === 'failed' && a.result}: {a.result}{/if}</span>
      <span class="grow"></span>
      {#if a.status === 'proposed'}
        <button class="mbtn gh !py-1" disabled={busy} on:click={() => go(api.aiActionCancel)}>ยกเลิก</button>
        <button class="mbtn accent !py-1 inline-flex items-center gap-1" disabled={busy} on:click={() => go(api.aiActionConfirm)}><Icon name="check" size={13} /> ยืนยันบันทึก</button>
      {/if}
    </div>
    {#if err && a.status !== 'failed'}<div class="merr !mt-1.5 !mb-0">{err}</div>{/if}
  {/if}
</div>
