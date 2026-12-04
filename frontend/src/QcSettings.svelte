<script>
  // ตั้งค่า QC (ผู้ดูแลระบบ) — แบบฟอร์มต่อประเภทสินค้า + สายการผลิต/แหล่งที่มา · แสดงในแผงขวาของหน้า QC
  import { createEventDispatcher } from 'svelte'
  import { api } from './lib/api.js'
  import Icon from './Icon.svelte'
  export let meta = null
  const dispatch = createEventDispatcher()

  let err = '', ok = ''
  let forms = Object.fromEntries((meta?.products || []).map((p) => [p.key, p.formCode]))
  let newSrc = { name: '', supplierId: 0 }
  $: srcMatch = newSrc.name.trim() && (meta?.suppliers || []).find((x) => x.name.toLowerCase().replace(/\W/g, '') === newSrc.name.toLowerCase().replace(/\W/g, ''))

  async function saveForms() {
    const r = await api.qcSettings(forms)
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; ok = ''; return }
    err = ''; ok = 'บันทึกแบบฟอร์มแล้ว'
    dispatch('meta', r.body)
  }
  async function addSource() {
    const r = await api.qcSourceCreate({ name: newSrc.name, supplierId: Number(newSrc.supplierId) || 0 })
    if (!r.ok) { err = r.body.error || 'เพิ่มไม่สำเร็จ'; ok = ''; return }
    dispatch('meta', { ...meta, sources: r.body.sources })
    newSrc = { name: '', supplierId: 0 }; err = ''; ok = 'เพิ่มแหล่งที่มาแล้ว'
  }
  async function updSource(x, patch) {
    const r = await api.qcSourceUpdate(x.id, patch)
    if (!r.ok) { err = r.body.error || 'บันทึกไม่สำเร็จ'; ok = ''; return }
    dispatch('meta', { ...meta, sources: r.body.sources }); err = ''
  }
</script>

<aside class="dpanel" aria-label="ตั้งค่า QC">
  <header class="dp-h">
    <div class="min-w-0 flex-1"><h2>ตั้งค่า QC</h2><p>สำหรับผู้ดูแลระบบ · มีผลกับใบตรวจที่สร้างใหม่</p></div>
    <button class="ibtn" aria-label="ปิด" on:click={() => dispatch('close')}><Icon name="x" size={18} /></button>
  </header>
  <div class="dp-body">
    {#if ok}<div class="save-ok">{ok}</div>{/if}
    {#if err}<div class="merr">{err}</div>{/if}
    <details class="dsec" open>
      <summary>แบบฟอร์มที่ใช้ต่อประเภทสินค้า</summary>
      <p class="fh !mt-0">ใบเดิมเก็บรหัสและ Rev. ณ เวลาสร้างไว้ ไม่เปลี่ยนตาม</p>
      {#each meta.products as p}
        <label class="fld"><span class="fl">{p.name}</span>
          <select bind:value={forms[p.key]}>{#each meta.forms as f}<option value={f.code}>{f.code} {f.name}</option>{/each}</select></label>
      {/each}
      <button class="btn-sec mt-3" on:click={saveForms}><Icon name="save" size={15} /> บันทึกแบบฟอร์ม</button>
    </details>

    <details class="dsec" open>
      <summary>สายการผลิต / แหล่งที่มา</summary>
      <p class="fh !mt-0">ผูกกับทะเบียนผู้ขายเพื่อประเมินผู้ขาย · ปิดใช้งานแทนการลบ</p>
      <ul class="srcs">
        {#each meta.sources as x (x.id)}
          <li class:off={!x.active}>
            <label class="src-on"><input type="checkbox" checked={x.active} on:change={(e) => updSource(x, { active: e.target.checked })} /> <b>{x.name}</b></label>
            <select class="lsel" aria-label="ผู้ขายของ {x.name}" value={x.supplierId} on:change={(e) => updSource(x, { supplierId: Number(e.target.value) })}>
              <option value={0}>— ไม่ผูก (ภายในบริษัท) —</option>{#each meta.suppliers as p}<option value={p.id}>{p.code} {p.name}</option>{/each}
            </select>
          </li>
        {/each}
      </ul>
      <div class="fgrid mt-3">
        <label class="fld"><span class="fl">เพิ่มแหล่งที่มาใหม่</span><input bind:value={newSrc.name} placeholder="ชื่อโรงงาน/ผู้ขาย" /></label>
        <label class="fld"><span class="fl">ผูกผู้ขาย</span><select bind:value={newSrc.supplierId}><option value={0}>{srcMatch ? `อัตโนมัติ: ${srcMatch.code} ${srcMatch.name}` : '— ไม่ผูก —'}</option>{#each meta.suppliers as p}<option value={p.id}>{p.code} {p.name}</option>{/each}</select></label>
      </div>
      {#if srcMatch}<p class="fh">พบผู้ขายชื่อเดียวกันในทะเบียน ({srcMatch.code}) — ระบบจะผูกให้อัตโนมัติ</p>{/if}
      <button class="btn-sec mt-3" disabled={!newSrc.name.trim()} on:click={addSource}><Icon name="plus" size={15} /> เพิ่ม</button>
    </details>
  </div>
  <footer class="dp-f"><button class="btn-sec" on:click={() => dispatch('close')}>ปิด</button></footer>
</aside>

<style>
  .srcs { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .srcs li { display: flex; flex-direction: column; gap: 6px; padding: 10px; border: 1px solid var(--line); border-radius: 10px; }
  .srcs li.off { opacity: .6; }
  .src-on { display: flex; align-items: center; gap: 8px; font-size: 14px; cursor: pointer; }
  .srcs .lsel { flex: none; width: 100%; }
  .fld + .fld { margin-top: 10px; }
</style>
