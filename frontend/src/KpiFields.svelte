<script context="module">
  // ช่องกรอกนิยามตัวชี้วัด (ใช้ทั้งตอนสร้างและแก้ไขในแผงขวา) + ตัวช่วยเรื่องงวด
  export const FREQ = { monthly: 'รายเดือน', quarterly: 'รายไตรมาส', yearly: 'รายปี' }
  const MONTHS = ['', 'ม.ค.', 'ก.พ.', 'มี.ค.', 'เม.ย.', 'พ.ค.', 'มิ.ย.', 'ก.ค.', 'ส.ค.', 'ก.ย.', 'ต.ค.', 'พ.ย.', 'ธ.ค.']

  /** แสดงงวดเป็น พ.ศ.: 2026-03 → มี.ค. 2569 · 2026-Q1 → ไตรมาส 1/2569 · 2026 → ปี 2569 */
  export function periodLabel(p) {
    if (!p) return ''
    const q = /^(\d{4})-Q([1-4])$/.exec(p)
    if (q) return `ไตรมาส ${q[2]}/${+q[1] + 543}`
    const m = /^(\d{4})-(\d{2})$/.exec(p)
    if (m) return `${MONTHS[+m[2]]} ${+m[1] + 543}`
    return /^\d{4}$/.test(p) ? `ปี ${+p + 543}` : p
  }
  /** งวดย้อนหลัง n งวดนับจากงวดปัจจุบัน (ใหม่ → เก่า) */
  export function recentPeriods(freq, n = 12) {
    const t = new Date(Date.now() + 7 * 3600e3)
    let y = t.getUTCFullYear(), mo = t.getUTCMonth() + 1
    const out = []
    if (freq === 'yearly') { for (let i = 0; i < n; i++) out.push(String(y - i)); return out }
    if (freq === 'quarterly') {
      let q = Math.floor((mo - 1) / 3) + 1
      for (let i = 0; i < n; i++) { out.push(`${y}-Q${q}`); q -= 1; if (q === 0) { q = 4; y -= 1 } }
      return out
    }
    for (let i = 0; i < n; i++) { out.push(`${y}-${String(mo).padStart(2, '0')}`); mo -= 1; if (mo === 0) { mo = 12; y -= 1 } }
    return out
  }
  export const fmtNum = (v) => (v === null || v === undefined || v === '' ? '—' : Number(v).toLocaleString('th-TH', { maximumFractionDigits: 2 }))
  export const cmp = (o) => (o.direction === 'lte' ? '≤' : '≥')
</script>

<script>
  import { api } from './lib/api.js'
  import { DEPTS, DEPTNAME } from './lib/const.js'
  export let f
  export let part = 'core' // core = สิ่งที่ต้องกรอก · more = รายละเอียดเพิ่มเติม
  export let disabled = false
  export let errs = {}
  export let editing = false

  // ---- เลือกผู้รับผิดชอบ ----
  let people = [], pq = f?.ownerName || ''
  async function findPeople() {
    if (!pq.trim()) { people = []; return }
    try { people = (await api.employees(pq.trim())).slice(0, 8) } catch (x) { people = [] }
  }
  function pick(p) { f.ownerCode = p.empCode; f.ownerName = p.nameTh; pq = p.nameTh; people = []; errs.ownerCode = '' }
</script>

{#if part === 'core'}
  <label class="fld"><span class="fl">ตัวชี้วัด / วัตถุประสงค์ <em>*</em></span>
    <input data-f="title" bind:value={f.title} {disabled} on:input={() => (errs.title = '')} aria-invalid={!!errs.title} placeholder="เช่น อัตราการส่งมอบตรงเวลา" />
    {#if errs.title}<span class="ferr">{errs.title}</span>{/if}
  </label>
  <div class="fld"><span class="fl">เป้าหมาย <em>*</em></span>
    <div class="kf-tgt">
      <select bind:value={f.direction} {disabled} aria-label="เงื่อนไข"><option value="gte">≥ ไม่น้อยกว่า</option><option value="lte">≤ ไม่เกิน</option></select>
      <input data-f="target" type="number" step="any" bind:value={f.target} {disabled} on:input={() => (errs.target = '')} aria-invalid={!!errs.target} aria-label="ค่าเป้าหมาย" placeholder="95" />
      <input bind:value={f.unit} {disabled} aria-label="หน่วย" placeholder="%, ครั้ง" />
    </div>
    {#if errs.target}<span class="ferr">{errs.target}</span>{/if}
    {#if editing && !disabled}<span class="fh">เปลี่ยนเป้ามีผลกับงวดที่บันทึกต่อจากนี้ ผลเดิมยังเทียบกับเป้า ณ ตอนบันทึก</span>{/if}
  </div>
  <label class="fld"><span class="fl">บันทึกผลทุก</span>
    <select bind:value={f.frequency} {disabled} on:change={() => (f.startPeriod = '')}>{#each Object.entries(FREQ) as [k, l]}<option value={k}>{l}</option>{/each}</select>
  </label>
  <div class="fld mr-person"><span class="fl">ผู้รับผิดชอบ (คนบันทึกผล) <em>*</em></span>
    <input data-f="ownerCode" bind:value={pq} on:input={findPeople} {disabled} aria-invalid={!!errs.ownerCode} placeholder="พิมพ์ชื่อหรือรหัสพนักงาน" />
    {#if f.ownerCode}<span class="fh">{f.ownerName} ({f.ownerCode})</span>{/if}
    {#if errs.ownerCode}<span class="ferr">{errs.ownerCode}</span>{/if}
    {#if people.length}<div class="mr-people">{#each people as p}<button type="button" on:click={() => pick(p)}>{p.empCode} · {p.nameTh} <span class="mut">{p.position}</span></button>{/each}</div>{/if}
  </div>
  <label class="fld"><span class="fl">แผนการบรรลุ: ทำอะไร ใคร เสร็จเมื่อไร <em>*</em></span>
    <textarea data-f="plan" rows="3" bind:value={f.plan} {disabled} on:input={() => (errs.plan = '')} aria-invalid={!!errs.plan} placeholder="เช่น ปรับรอบส่งของเป็น 2 รอบ/วัน (ฝ่ายขนส่ง) ภายใน มี.ค."></textarea>
    {#if errs.plan}<span class="ferr">{errs.plan}</span>{/if}
  </label>
{:else}
  <div class="fgrid">
    <label class="fld"><span class="fl">แผนก</span><select bind:value={f.dept} {disabled}><option value="">— ไม่ระบุ —</option>{#each DEPTS as dp}<option value={dp}>{DEPTNAME[dp]}</option>{/each}</select></label>
    <label class="fld"><span class="fl">กระบวนการ</span><input bind:value={f.process} {disabled} placeholder="เช่น การผลิต" /></label>
  </div>
  <label class="fld"><span class="fl">เริ่มวัดตั้งแต่งวด</span>
    <select bind:value={f.startPeriod} {disabled}><option value="">— ทุกงวด —</option>{#if f.startPeriod && !recentPeriods(f.frequency, 24).includes(f.startPeriod)}<option value={f.startPeriod}>{periodLabel(f.startPeriod)}</option>{/if}{#each recentPeriods(f.frequency, 24) as p}<option value={p}>{periodLabel(p)}</option>{/each}</select>
  </label>
  <label class="fld"><span class="fl">วิธีคำนวณ / แหล่งข้อมูล</span><input bind:value={f.formula} {disabled} placeholder="เช่น ส่งตรงเวลา ÷ ทั้งหมด × 100 (จาก FM-WH-003)" /></label>
  <label class="fld"><span class="fl">ทรัพยากรที่ต้องใช้</span><input bind:value={f.resources} {disabled} /></label>
  <label class="fld"><span class="fl">วิธีประเมินผล</span><input bind:value={f.evaluation} {disabled} placeholder="เช่น ทบทวนรายเดือนในที่ประชุมฝ่าย" /></label>
{/if}

<style>
  .kf-tgt { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr) minmax(0, .8fr); gap: 8px; }
  .kf-tgt select, .kf-tgt input { width: 100%; box-sizing: border-box; height: 40px; border: 1px solid var(--line); border-radius: 10px; padding: 0 10px; font: inherit; font-size: 14px; color: var(--ink); background: #fff; }
  .kf-tgt select:disabled, .kf-tgt input:disabled { background: #F8FAFC; }
  .kf-tgt select:focus, .kf-tgt input:focus { outline: none; border-color: var(--brand-600); box-shadow: 0 0 0 3px rgba(21,82,168,.12); }
</style>
