<script>
  // รายการตัวเลือกของแบบฟอร์ม (ผู้ดูแลแก้ไข · ทุกคนดูได้)
  import { onMount, createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  const dispatch = createEventDispatcher()

  let listsData = [], canEdit = false, edit = null, err = '', msg = '', loading = true
  onMount(async () => {
    try { const r = await api.formLists(); listsData = r.lists || []; canEdit = !!r.canEdit } catch (e) { err = e.message }
    loading = false
  })
  function editList(l) { edit = { key: l.key, label: l.label, note: l.note || '', text: (l.items || []).join('\n'), isNew: false }; err = ''; msg = '' }
  function newList() { edit = { key: '', label: '', note: '', text: '', isNew: true }; err = ''; msg = '' }
  async function saveList() {
    const key = (edit.key || '').trim()
    if (!/^[a-z0-9_]{1,40}$/.test(key)) { err = 'รหัสรายการใช้ a-z 0-9 _ เท่านั้น เช่น product'; return }
    const items = edit.text.split('\n').map((x) => x.trim()).filter(Boolean)
    const { ok, body } = await api.formListSave(key, { label: edit.label, note: edit.note, items })
    if (!ok) { err = body.error || 'บันทึกไม่สำเร็จ'; return }
    listsData = body.lists || []; msg = `บันทึก "${edit.label || key}" แล้ว · ${items.length} รายการ`; edit = null
  }
</script>

<div class="sgbg" role="presentation" on:mousedown|self={() => dispatch('close')}>
  <div class="sgbox wide">
    <h3>รายการตัวเลือกของแบบฟอร์ม</h3>
    <p class="sgs">แบบฟอร์มดึงตัวเลือกจากรายการเหล่านี้ให้ผู้กรอกเลือกแทนการพิมพ์ · รายการ "ข้อมูลในระบบ" แก้ที่เมนูของข้อมูลนั้น (พนักงาน ผู้ขาย เครื่องมือวัด ทะเบียนเอกสาร)</p>
    {#if msg}<div class="save-ok">{msg}</div>{/if}
    {#if err}<div class="merr">{err}</div>{/if}
    {#if edit}
      <div class="grid grid-cols-2 gap-3">
        <div class="sgf"><label for="ls-key">รหัสรายการ (อังกฤษ)</label><input id="ls-key" bind:value={edit.key} disabled={!edit.isNew} placeholder="เช่น product" /></div>
        <div class="sgf"><label for="ls-label">ชื่อรายการ</label><input id="ls-label" bind:value={edit.label} placeholder="เช่น สินค้า" /></div>
      </div>
      <div class="sgf"><label for="ls-items">รายการ — บรรทัดละ 1 รายการ (เรียงตามลำดับที่แสดง)</label><textarea id="ls-items" rows="12" bind:value={edit.text}></textarea></div>
      <p class="text-[12.5px] text-mut">ใบที่กรอกไปแล้วเก็บข้อความที่เลือกไว้ แก้รายการภายหลังไม่กระทบใบเดิม</p>
      <div class="sgact"><button class="btn-sec" on:click={() => (edit = null)}>ยกเลิก</button><button class="btn-pri" on:click={saveList}>บันทึกรายการ</button></div>
    {:else}
      {#if loading}<div class="loadwrap"><span class="spin"></span></div>
      {:else}
        <table class="ls-t">
          <thead><tr><th>รายการ</th><th>ที่มา</th><th class="text-right">จำนวน</th><th></th></tr></thead>
          <tbody>
            {#each listsData as l}
              <tr>
                <td class="font-semibold">{l.label}<div class="text-[12px] text-mut font-normal">{l.source}</div></td>
                <td>{l.builtin ? 'ข้อมูลในระบบ' : 'ผู้ดูแลจัดการ'}</td>
                <td class="text-right">{l.builtin ? '—' : (l.items || []).length}</td>
                <td>{#if !l.builtin && canEdit}<button class="ls-edit" on:click={() => editList(l)}>แก้ไข</button>{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      <div class="sgact mt-3">{#if canEdit}<button class="btn-sec" on:click={newList}>+ รายการใหม่</button>{/if}<button class="btn-pri" on:click={() => dispatch('close')}>ปิด</button></div>
    {/if}
  </div>
</div>

<style>
  .ls-t { width: 100%; border-collapse: collapse; font-size: 13.5px; }
  .ls-t th { text-align: left; font-size: 12.5px; font-weight: 600; color: var(--mut); padding: 8px; border-bottom: 1px solid var(--line); }
  .ls-t td { padding: 8px; border-bottom: 1px solid var(--line); vertical-align: top; }
  .ls-edit { border: 0; background: none; color: var(--brand); font: inherit; font-size: 13.5px; text-decoration: underline; cursor: pointer; }
</style>
