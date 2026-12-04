<script>
  // ป้ายสถานะงานติดตาม (ทบทวนฝ่ายบริหาร) — รวมสถานะงาน + ผลทวนสอบ + เลยกำหนด เป็นป้ายเดียว
  import { isLate } from './lib/mreview.js'
  export let a
  $: st = a.status === 'cancelled' ? ['cancelled', 'ยกเลิก']
    : isLate(a) ? ['overdue', 'เลยกำหนด']
    : a.status === 'completed' && a.effectiveness === 'effective' ? ['closed', 'เสร็จ · ได้ผล']
    : a.status === 'completed' ? ['verify', 'รอทวนสอบ']
    : a.status === 'in_progress' ? ['in_progress', a.effectiveness === 'not_effective' ? 'ทำต่อ (ยังไม่ได้ผล)' : 'กำลังทำ']
    : ['open', 'ยังไม่เริ่ม']
</script>

<span class="stp s-{st[0]}">{st[1]}</span>

<style>
  .stp.s-cancelled { background: var(--canvas); color: var(--faint); text-decoration: line-through; }
</style>
