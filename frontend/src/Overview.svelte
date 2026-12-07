<script>
  // ข้อมูลองค์กร: ซ้าย = หมวด (Company Profile / บทบาทองค์กร / SWOT / ทั่วไป) · ขวา = ตารางไฟล์ของหมวด แยกตามกลุ่ม
  //   คลิกแถว = เปิดดูไฟล์ทันที · ปุ่ม ⓘ ท้ายแถว = แผงขวา (ข้อมูลไฟล์ ดาวน์โหลด เปลี่ยนชื่อ/ย้ายกลุ่ม นำออก)
  //   เพิ่มไฟล์ (ทุกบัญชีที่ไม่ใช่ผู้อ่านอย่างเดียว) ทำในแผงขวาเดียวกัน — แต่ละไฟล์เป็นรายการแยก ไม่ใช่เวอร์ชันใหม่ของไฟล์เดิม
  import { createEventDispatcher, tick } from 'svelte'
  import { fmtKB, fileExt, fileKind } from './lib/const.js'
  import { api, ovFileUrl } from './lib/api.js'
  import { fmtWhen } from './lib/changeNote.js'
  import Icon from './Icon.svelte'
  export let overview = []
  export let jump = { n: 0, q: '', section: '' }
  export let refresh = 0
  export let me = null
  const dispatch = createEventDispatcher()

  let active = '', q = '', grp = ''
  let applied = 0
  $: if (!active && overview.length) active = overview[0].key
  $: if (jump.n && jump.n !== applied) {
    applied = jump.n
    if (jump.section) { active = jump.section; grp = '' }
    if (jump.q != null) q = jump.q
  }

  // ---- สิทธิ์ (เหมือนหน้าเดิม) ----
  $: canAdd = me && me.role !== 'viewer'
  $: isMgr = ['approver', 'admin'].includes(me?.role)
  const canRemove = (f) => isMgr || (f.added && f.addedCode === me?.empCode)
  const canRename = (f) => canAdd && f.added && canRemove(f)

  // ---- เวอร์ชันล่าสุดของแต่ละไฟล์ (path → { version, count, by, at }) ----
  let latest = {}
  async function loadLatest() { try { latest = (await api.overviewLatest()) || {} } catch (e) { latest = {} } }
  $: refresh, loadLatest()

  // ---- ค้นหา (ทุกหมวด) ----
  $: needle = q.trim().toLowerCase()
  const matchFile = (f) => !needle || (f.name || '').toLowerCase().includes(needle)
  const secCount = (s) => s.groups.reduce((a, g) => a + g.items.filter(matchFile).length, 0)
  $: counts = Object.fromEntries(overview.map((s) => [s.key, (needle, secCount(s))]))
  $: totalHits = Object.values(counts).reduce((a, n) => a + n, 0)
  $: sec = overview.find((s) => s.key === active) || null
  $: if (sec && grp && !sec.groups.some((g) => g.label === grp)) grp = ''
  $: groups = !sec ? [] : sec.groups
    .filter((g) => !grp || g.label === grp)
    .map((g) => ({ label: g.label, items: g.items.filter(matchFile) }))
    .filter((g) => g.items.length || (!needle && canAdd))
  $: shownN = groups.reduce((a, g) => a + g.items.length, 0)
  $: elsewhere = needle && !shownN ? overview.filter((s) => s.key !== active && counts[s.key]) : []
  function pickSec(k) { if (k !== active) { active = k; grp = '' } }

  // ---- ข้อมูลแสดงผล ----
  function thDate(s) {
    const d = (s || '').slice(0, 10)
    if (!/^\d{4}-\d{2}-\d{2}$/.test(d)) return ''
    const [y, m, dd] = d.split('-')
    return `${+dd}/${+m}/${(+y + 543) % 100}`
  }
  const updatedOf = (f) => latest[f.path]?.at || f.addedAt || f.mtime || ''
  const kindOf = (f) => fileKind(fileExt(f))
  const openFile = (f) => dispatch('preview', f)
  function rowKey(k, f) {
    if (k.key === 'Enter') { k.preventDefault(); openFile(f) }
    else if (k.key === ' ') { k.preventDefault(); showInfo(f) }
  }

  // ---- แผงขวา: 'info' (ไฟล์ที่เลือก) หรือ 'add' (เพิ่มไฟล์) ----
  let mode = '', selPath = '', msg = '', okMsg = ''
  $: selFile = selPath ? findFile(selPath, overview) : null
  function findFile(path, ov) {
    for (const s of ov) for (const g of s.groups) for (const f of g.items) if (f.path === path) return { f, sec: s, group: g.label }
    return null
  }
  $: if (mode === 'info' && selPath && overview.length && !selFile) closePanel()
  let rnName = '', rnGroup = ''
  function showInfo(f) {
    mode = 'info'; selPath = f.path; msg = ''; okMsg = ''
    rnName = f.name; rnGroup = findFile(f.path, overview)?.group || ''
  }
  function closePanel() { mode = ''; selPath = ''; msg = ''; busy = ''; addErr = {} }
  function onKey(k) { if (k.key === 'Escape' && mode && !busy) closePanel() }

  async function saveRename() {
    const s = selFile; if (!s) return
    const name = rnName.trim(), group = rnGroup.trim()
    if (!name) { msg = 'ใส่ชื่อที่แสดงก่อน'; return }
    if (name === s.f.name && group === s.group) { msg = 'ยังไม่ได้เปลี่ยนอะไร'; return }
    busy = 'กำลังบันทึก…'; msg = ''
    try {
      const { ok, body } = await api.overviewRename(s.f.path, { name, group })
      if (ok) { okMsg = 'บันทึกแล้ว'; dispatch('changed') } else msg = body.error || 'ไม่สำเร็จ'
    } catch (e) { msg = e.message }
    busy = ''
  }
  async function removeFile() {
    const s = selFile; if (!s) return
    const how = s.f.added ? 'นำไฟล์นี้ออกจากรายการ' : 'ซ่อนไฟล์ตั้งต้นนี้จากรายการ'
    if (!confirm(`${how}?\n${s.f.name}\n\n(ไฟล์และประวัติเวอร์ชันยังเก็บไว้ในระบบ)`)) return
    busy = 'กำลังนำออก…'; msg = ''
    try {
      const { ok, body } = await api.overviewRemove(s.f.path)
      if (ok) { banner = `นำ “${s.f.name}” ออกแล้ว`; busy = ''; closePanel(); dispatch('changed'); return }
      msg = body.error || 'ไม่สำเร็จ'
    } catch (e) { msg = e.message }
    busy = ''
  }

  // ---- เพิ่มไฟล์ ----
  const NEW = '__new__'
  let addSec = '', addGroup = '', addNewGroup = '', addFiles = [], addErr = {}, busy = '', banner = ''
  let fileInput, newGroupInput
  $: addSecObj = overview.find((s) => s.key === addSec)
  async function startAdd(group = '') {
    mode = 'add'; selPath = ''; msg = ''; addErr = {}; addFiles = []; addNewGroup = ''
    addSec = active
    const s = overview.find((x) => x.key === active)
    addGroup = group || grp || (s?.groups.length === 1 ? s.groups[0].label : '') || ''
    if (s && !s.groups.length) addGroup = NEW
    await tick()
  }
  function onAddSec() { addGroup = addSecObj?.groups.length ? '' : NEW; addErr = {} }
  function onPick(e) { addFiles = [...(e.target.files || [])]; addErr = { ...addErr, files: '' } }
  const TOO_BIG = 40 * 1024 * 1024
  function readB64(f) {
    return new Promise((ok, no) => { const rd = new FileReader(); rd.onload = () => ok(String(rd.result).split(',')[1]); rd.onerror = () => no(rd.error); rd.readAsDataURL(f) })
  }
  async function submitAdd() {
    const group = addGroup === NEW ? addNewGroup.trim() : addGroup
    addErr = {}
    if (!addGroup) addErr.group = 'เลือกกลุ่มที่จะเก็บไฟล์'
    else if (!group) addErr.newGroup = 'พิมพ์ชื่อกลุ่มใหม่ เช่น “ใบสมัครงาน ปี 2569”'
    if (!addFiles.length) addErr.files = 'เลือกไฟล์อย่างน้อย 1 ไฟล์'
    else if (addFiles.every((f) => f.size > TOO_BIG)) addErr.files = 'ไฟล์ใหญ่เกิน 40 MB'
    if (Object.keys(addErr).length) {
      await tick()
      document.querySelector(addErr.group ? '#ov-add-group' : addErr.newGroup ? '#ov-add-newgroup' : '#ov-add-files')?.focus()
      return
    }
    const fails = []
    let done = 0
    for (const f of addFiles) {
      busy = `กำลังเพิ่ม ${done + fails.length + 1}/${addFiles.length}: ${f.name}`
      if (f.size > TOO_BIG) { fails.push(`${f.name} (ใหญ่เกิน 40 MB)`); continue }
      try {
        const { ok, body } = await api.overviewAdd({ section: addSec, group, filename: f.name, dataBase64: await readB64(f) })
        if (ok) done++; else fails.push(`${f.name} (${body.error || 'ไม่สำเร็จ'})`)
      } catch (er) { fails.push(`${f.name} (${er.message})`) }
    }
    busy = ''
    if (done) dispatch('changed')
    if (fails.length) { msg = `เพิ่มสำเร็จ ${done} ไฟล์ · ไม่สำเร็จ: ${fails.join(', ')}`; return }
    banner = `เพิ่ม ${done} ไฟล์ในกลุ่ม “${group}” แล้ว`
    active = addSec; grp = ''
    closePanel()
  }
</script>

<svelte:window on:keydown={onKey} />

<div class="pg">
  <div class="pg-head">
    <div class="min-w-0">
      <h1 class="pg-title">ข้อมูลองค์กร</h1>
      <p class="pg-sub pg-flow">ข้อมูลบริษัท บทบาทองค์กร SWOT และเอกสารทั่วไป · คลิกแถวเพื่อเปิดดูไฟล์บนหน้าเว็บ</p>
    </div>
    {#if canAdd}<div class="pg-act"><button class="btn-pri" on:click={() => startAdd()}><Icon name="plus" size={16} /> เพิ่มไฟล์</button></div>{/if}
  </div>

  {#if banner}<div class="save-ok ov-banner">{banner} <button class="ibtn ov-bx" aria-label="ปิดข้อความ" on:click={() => (banner = '')}><Icon name="x" size={14} /></button></div>{/if}

  <div class="split {mode ? 'has-panel' : ''}">
    <section class="bx list-bx ov-box">
      <div class="ov-wrap">
        <nav class="ov-nav" aria-label="หมวดข้อมูลองค์กร">
          <div class="ov-nh">หมวด</div>
          <ul class="ov-list">
            {#each overview as s (s.key)}
              <li><button class="ov-s" class:on={s.key === active} class:zero={needle && !counts[s.key]} aria-current={s.key === active ? 'true' : undefined} on:click={() => pickSec(s.key)}>
                <span class="ov-si" aria-hidden="true">{s.icon || ''}</span><span class="ov-sn">{s.name}</span><span class="ov-c">{counts[s.key] ?? 0}</span>
              </button></li>
            {/each}
          </ul>
        </nav>

        <div class="ov-main">
          {#if sec}
            <header class="bx-h">
              <h2 class="min-w-0">{sec.name}</h2>
              {#if sec.sub}<p class="ov-sub">{sec.sub}</p>{/if}
            </header>
          {/if}
          <div class="ltools">
            <label class="lsearch"><Icon name="search" size={16} /><input bind:value={q} placeholder="ค้นหาชื่อไฟล์ (ทุกหมวด)" aria-label="ค้นหาชื่อไฟล์" on:keydown={(e) => e.key === 'Escape' && q && (e.stopPropagation(), (q = ''))} /></label>
            {#if sec && sec.groups.length > 1}
              <select class="lsel" bind:value={grp} aria-label="กลุ่ม">
                <option value="">ทุกกลุ่ม ({sec.groups.length})</option>
                {#each sec.groups as g}<option value={g.label}>{g.label}</option>{/each}
              </select>
            {/if}
          </div>

          {#if !overview.length}
            <div class="loadwrap !py-10"><span class="spin"></span></div>
          {:else if !shownN && !(groups.length && !needle)}
            <div class="empty-state !py-12">
              <Icon name="search" size={38} stroke={1.5} />
              <p>{needle ? `ไม่พบไฟล์ “${q.trim()}” ในหมวดนี้` : 'ยังไม่มีไฟล์ในหมวดนี้'}</p>
              {#if elsewhere.length}
                <div class="ov-else">พบในหมวดอื่น:
                  {#each elsewhere as s}<button class="btn-sec" on:click={() => pickSec(s.key)}>{s.icon || ''} {s.name} ({counts[s.key]})</button>{/each}
                </div>
              {:else if needle}<button class="btn-sec" on:click={() => (q = '')}>ล้างคำค้น</button>{/if}
            </div>
          {:else}
            <table class="dtable ov-table">
              <thead><tr><th>ชื่อไฟล์</th><th class="o-d">ชนิด</th><th class="o-d">ขนาด</th><th class="o-d">อัปเดต</th><th class="o-a"><span class="sr-only">รายละเอียด</span></th></tr></thead>
              <tbody>
                {#each groups as g (g.label)}
                  <tr class="ov-grp"><td colspan="5">
                    <span class="ov-gl"><Icon name="folder" size={15} /> <b>{g.label}</b> <span class="ov-gn">{g.items.length}</span></span>
                    {#if canAdd}<button class="ov-gadd" on:click={() => startAdd(g.label)}><Icon name="plus" size={13} /> เพิ่มไฟล์ในกลุ่มนี้</button>{/if}
                  </td></tr>
                  {#if !g.items.length}
                    <tr class="ov-none"><td colspan="5">ยังไม่มีไฟล์ในกลุ่มนี้</td></tr>
                  {/if}
                  {#each g.items as f (f.path)}
                    {@const k = kindOf(f)}
                    {@const lv = latest[f.path]}
                    <tr class:sel={selPath === f.path} tabindex="0" aria-label="เปิดดู {f.name}" on:click={() => openFile(f)} on:keydown={(e) => rowKey(e, f)}>
                      <td class="o-n"><div class="o-nw">
                        <span class="o-ic k-{k.c || 'x'}"><Icon name={k.icon} size={17} /></span>
                        <span class="o-nm"><span class="t">{f.name}</span>
                          <span class="s">{#if f.added}เพิ่มโดย {f.addedBy}{/if}{#if lv}{f.added ? ' · ' : ''}<span class="ov-ver" title="มี {lv.count} เวอร์ชัน">#{lv.version}</span> แก้โดย {lv.by}{/if}<span class="o-m">{(f.added || lv) ? ' · ' : ''}{k.t} · {fmtKB(f.size) || '—'} · {thDate(updatedOf(f)) || '—'}</span></span>
                        </span>
                      </div></td>
                      <td class="o-d"><span class="ov-kind k-{k.c || 'x'}">{k.t}</span></td>
                      <td class="o-d o-sz">{fmtKB(f.size) || '—'}</td>
                      <td class="o-d o-dt">{thDate(updatedOf(f)) || '—'}</td>
                      <td class="o-a"><button class="ibtn" title="รายละเอียด / ดาวน์โหลด{canRemove(f) ? ' / จัดการ' : ''}" aria-label="รายละเอียดไฟล์ {f.name}" on:click|stopPropagation={() => showInfo(f)}><Icon name={canRemove(f) ? 'settings' : 'info'} size={17} /></button></td>
                    </tr>
                  {/each}
                {/each}
              </tbody>
            </table>
          {/if}
          <div class="ov-note">{#if needle}พบ {totalHits} ไฟล์จากทุกหมวด · {/if}คลิกแถว = เปิดดู · ปุ่มท้ายแถว = ดาวน์โหลด{canAdd ? ' / จัดการ' : ''}</div>
        </div>
      </div>
    </section>

    {#if mode === 'info' && selFile}
      {@const f = selFile.f}
      {@const k = kindOf(f)}
      {@const lv = latest[f.path]}
      <aside class="dpanel" aria-label="ไฟล์ {f.name}">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref"><span class="ov-kind k-{k.c || 'x'}">{k.t}</span> {selFile.sec.icon || ''} {selFile.sec.name}</div>
            <h2>{f.name}</h2>
            <p>กลุ่ม {selFile.group}</p>
          </div>
          <button class="ibtn" aria-label="ปิด" on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="ov-facts">
            <div class="fld"><span class="fl">ชนิดไฟล์</span><span class="ov-v">{k.label}</span></div>
            <div class="fld"><span class="fl">ขนาด</span><span class="ov-v">{fmtKB(f.size) || '—'}</span></div>
            <div class="fld"><span class="fl">อัปเดตล่าสุด</span><span class="ov-v">{lv ? fmtWhen(lv.at) : f.addedAt ? fmtWhen(f.addedAt) : thDate(f.mtime) || '—'}</span></div>
            <div class="fld"><span class="fl">เวอร์ชัน</span><span class="ov-v">{lv ? `#${lv.version} จาก ${lv.count} เวอร์ชัน · แก้โดย ${lv.by}` : 'ฉบับตั้งต้น'}</span></div>
            <div class="fld ov-wide"><span class="fl">ที่มา</span><span class="ov-v">{f.added ? `เพิ่มจากหน้าเว็บโดย ${f.addedBy}${f.addedAt ? ' · ' + fmtWhen(f.addedAt) : ''}` : 'ไฟล์ตั้งต้นของระบบ'}</span></div>
          </div>

          {#if canRename(f)}
            <details class="dsec">
              <summary><Icon name="pencil" size={16} /> เปลี่ยนชื่อ / ย้ายกลุ่ม</summary>
              <div class="fld"><label class="fl" for="ov-rn-name">ชื่อที่แสดง</label><input id="ov-rn-name" bind:value={rnName} maxlength="200" /></div>
              <div class="fld"><label class="fl" for="ov-rn-group">กลุ่ม (พิมพ์ชื่อใหม่เพื่อสร้างกลุ่ม)</label>
                <input id="ov-rn-group" bind:value={rnGroup} maxlength="120" list="ov-rn-groups" />
                <datalist id="ov-rn-groups">{#each selFile.sec.groups as g}<option value={g.label} />{/each}</datalist>
              </div>
              <div class="ov-row-btn"><button class="btn-sec" disabled={!!busy} on:click={saveRename}><Icon name="save" size={15} /> บันทึก</button></div>
            </details>
          {/if}
          {#if canRemove(f)}
            <details class="dsec">
              <summary><Icon name="x" size={16} /> นำออกจากรายการ</summary>
              <p class="fh">{f.added ? 'ไฟล์จะหายจากรายการนี้' : 'ไฟล์ตั้งต้นจะถูกซ่อนจากรายการนี้'} — ไฟล์และประวัติเวอร์ชันยังเก็บไว้ในระบบ</p>
              <div class="ov-row-btn"><button class="btn-sec danger" disabled={!!busy} on:click={removeFile}>นำออก</button></div>
            </details>
          {/if}
          {#if busy}<p class="fh">{busy}</p>{/if}
          {#if okMsg}<div class="save-ok !mb-0">{okMsg}</div>{/if}
          {#if msg}<div class="merr !mb-0">{msg}</div>{/if}
        </div>
        <footer class="dp-f">
          <a class="btn-sec" href={ovFileUrl(f.path, 1)} download={f.name}><Icon name="download" size={16} /> ดาวน์โหลด</a>
          <button class="btn-pri" on:click={() => openFile(f)}><Icon name="eye" size={16} /> เปิดดู</button>
        </footer>
      </aside>
    {:else if mode === 'add'}
      <aside class="dpanel" aria-label="เพิ่มไฟล์">
        <header class="dp-h">
          <div class="min-w-0 flex-1">
            <div class="dp-ref">เพิ่มไฟล์ใหม่</div>
            <h2>เพิ่มไฟล์ใน{addSecObj ? ` “${addSecObj.name}”` : 'ข้อมูลองค์กร'}</h2>
            <p>เลือกได้หลายไฟล์ แต่ละไฟล์เป็นรายการแยก · ไม่เกิน 40 MB ต่อไฟล์</p>
          </div>
          <button class="ibtn" aria-label="ปิด" disabled={!!busy} on:click={closePanel}><Icon name="x" size={18} /></button>
        </header>
        <div class="dp-body">
          <div class="fld">
            <label class="fl" for="ov-add-sec">หมวด</label>
            <select id="ov-add-sec" bind:value={addSec} on:change={onAddSec} disabled={!!busy}>
              {#each overview as s}<option value={s.key}>{s.icon || ''} {s.name}</option>{/each}
            </select>
          </div>
          <div class="fld">
            <label class="fl" for="ov-add-group">กลุ่ม <em>*</em></label>
            <select id="ov-add-group" bind:value={addGroup} disabled={!!busy} on:change={async () => { addErr = { ...addErr, group: '' }; if (addGroup === NEW) { await tick(); newGroupInput?.focus() } }}>
              <option value="" disabled>— เลือกกลุ่ม —</option>
              {#each addSecObj?.groups || [] as g}<option value={g.label}>{g.label} ({g.items.length})</option>{/each}
              <option value={NEW}>+ สร้างกลุ่มใหม่…</option>
            </select>
            {#if addErr.group}<span class="ferr">{addErr.group}</span>{/if}
          </div>
          {#if addGroup === NEW}
            <div class="fld">
              <label class="fl" for="ov-add-newgroup">ชื่อกลุ่มใหม่ <em>*</em></label>
              <input id="ov-add-newgroup" bind:this={newGroupInput} bind:value={addNewGroup} maxlength="120" placeholder="เช่น ใบสมัครงาน ปี 2569" disabled={!!busy} on:input={() => (addErr = { ...addErr, newGroup: '' })} />
              {#if addErr.newGroup}<span class="ferr">{addErr.newGroup}</span>{/if}
            </div>
          {/if}
          <div class="fld">
            <label class="fl" for="ov-add-files">ไฟล์ <em>*</em></label>
            <input id="ov-add-files" class="ov-file" type="file" multiple bind:this={fileInput} on:change={onPick} disabled={!!busy} />
            {#if addErr.files}<span class="ferr">{addErr.files}</span>{/if}
            {#if addFiles.length}
              <ul class="ov-picked">
                {#each addFiles as f}<li class:big={f.size > TOO_BIG}><Icon name={kindOf({ path: f.name }).icon} size={14} /> <span>{f.name}</span> <small>{fmtKB(f.size)}{f.size > TOO_BIG ? ' · ใหญ่เกิน ข้ามไฟล์นี้' : ''}</small></li>{/each}
              </ul>
            {/if}
          </div>
          {#if busy}<p class="fh">{busy}</p>{/if}
          {#if msg}<div class="merr !mb-0">{msg}</div>{/if}
        </div>
        <footer class="dp-f">
          <button class="btn-sec" disabled={!!busy} on:click={closePanel}>ยกเลิก</button>
          <button class="btn-pri" disabled={!!busy} on:click={submitAdd}><Icon name="upload" size={16} /> เพิ่ม{addFiles.length ? ` ${addFiles.length} ` : ''}ไฟล์</button>
        </footer>
      </aside>
    {/if}
  </div>
</div>
{#if mode}<div class="dp-shade" on:click={() => !busy && closePanel()} aria-hidden="true"></div>{/if}

<style>
  .ov-banner { display: flex; align-items: center; gap: 8px; margin: 0; }
  .ov-bx { width: 28px; height: 28px; margin-left: auto; color: inherit; }
  .ov-box { container-type: inline-size; overflow: hidden; }
  .ov-wrap { display: grid; grid-template-columns: 230px minmax(0, 1fr); }
  .ov-nav { border-right: 1px solid var(--line); background: #FBFCFE; min-width: 0; }
  .ov-nh { padding: 14px 16px 6px; font-size: 11.5px; font-weight: 600; color: var(--faint); }
  .ov-list { list-style: none; margin: 0; padding: 0 6px 10px; }
  .ov-s { display: flex; align-items: center; gap: 8px; width: 100%; padding: 9px 10px; border: 0; border-radius: 9px; background: none; font: inherit; font-size: 14px; text-align: left; cursor: pointer; color: var(--ink); }
  .ov-s:hover { background: #F1F5FA; }
  .ov-s.on { background: var(--brand-light); color: var(--brand); font-weight: 600; }
  .ov-s.zero { opacity: .45; }
  .ov-si { flex: 0 0 auto; width: 20px; text-align: center; }
  .ov-sn { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ov-c { flex-shrink: 0; min-width: 24px; padding: 0 6px; border-radius: 999px; background: var(--canvas); font-size: 12px; font-weight: 400; color: var(--mut); text-align: center; }
  .ov-s.on .ov-c { background: #fff; color: var(--brand); }
  .ov-main { min-width: 0; }
  .ov-sub { flex-basis: 100%; margin: 0; font-size: 13px; color: var(--mut); line-height: 1.5; }
  .ov-table tbody tr.ov-grp, .ov-table tbody tr.ov-none { cursor: default; background: #F8FAFC; }
  .ov-table tbody tr.ov-none { background: #fff; }
  .ov-table tbody tr.ov-grp td { padding: 8px 14px; font-size: 13.5px; }
  .ov-table tbody tr.ov-none td { font-size: 13px; color: var(--faint); padding: 10px 14px 10px 40px; }
  .ov-gl { display: inline-flex; align-items: center; gap: 6px; color: var(--ink); }
  .ov-gl :global(svg) { color: var(--mut); }
  .ov-gn { padding: 0 7px; border-radius: 999px; background: #fff; border: 1px solid var(--line); font-size: 12px; color: var(--mut); }
  .ov-gadd { float: right; display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; padding: 2px 4px; font: inherit; font-size: 12.5px; color: var(--brand); cursor: pointer; }
  .ov-gadd:hover { text-decoration: underline; }
  .o-nw { display: flex; gap: 10px; align-items: flex-start; }
  .o-ic { flex: 0 0 auto; width: 30px; height: 30px; border-radius: 8px; display: grid; place-items: center; background: var(--canvas); color: var(--mut); }
  .o-nm { min-width: 0; }
  .o-nm .t { display: block; font-weight: 500; overflow-wrap: anywhere; }
  .o-nm .s { display: block; font-size: 12.5px; color: var(--mut); margin-top: 2px; }
  .o-nm .s:empty { display: none; }
  .o-m { display: none; }
  .k-FM { background: #E6F4EA; color: #1B7A3A; }
  .k-QP { background: #E8EEF8; color: var(--brand); }
  .k-WI { background: #FDECEA; color: #B42318; }
  .k-QM { background: #EEE9FB; color: #5B3FB0; }
  .ov-kind { display: inline-block; padding: 1px 8px; border-radius: 6px; font-size: 12px; font-weight: 600; white-space: nowrap; background: var(--canvas); color: var(--mut); }
  .ov-kind.k-FM { background: #E6F4EA; color: #1B7A3A; }
  .ov-kind.k-QP { background: #E8EEF8; color: var(--brand); }
  .ov-kind.k-WI { background: #FDECEA; color: #B42318; }
  .ov-kind.k-QM { background: #EEE9FB; color: #5B3FB0; }
  .o-sz, .o-dt { white-space: nowrap; color: var(--mut); font-size: 13.5px; }
  .o-a { width: 48px; padding-top: 6px !important; padding-bottom: 6px !important; text-align: right; }
  .ov-ver { font-size: 11.5px; color: var(--brand); background: var(--brand-light); padding: 0 6px; border-radius: 999px; }
  .ov-note { padding: 10px 14px; font-size: 12.5px; color: var(--faint); border-top: 1px solid var(--line); }
  .ov-else { display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; align-items: center; font-size: 13.5px; }
  .ov-facts { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
  .ov-wide { grid-column: 1 / -1; }
  .ov-v { font-size: 14px; color: var(--ink); line-height: 1.45; overflow-wrap: anywhere; }
  .ov-row-btn { display: flex; justify-content: flex-end; margin-top: 10px; }
  .ov-file { height: auto !important; padding: 8px !important; }
  .ov-picked { list-style: none; margin: 6px 0 0; padding: 0; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .ov-picked li { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .ov-picked li span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ov-picked small { color: var(--faint); white-space: nowrap; }
  .ov-picked li.big { color: var(--danger); }
  .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }

  /* กล่องแคบ (แผงขวาเปิด / แท็บเล็ต / มือถือ): หมวดกลายเป็นแถบเลื่อนแนวนอนด้านบน */
  @container (max-width: 760px) {
    .ov-wrap { grid-template-columns: minmax(0, 1fr); }
    .ov-nav { border-right: 0; border-bottom: 1px solid var(--line); }
    .ov-nh { display: none; }
    .ov-list { display: flex; gap: 6px; overflow-x: auto; padding: 10px 12px; scrollbar-width: none; }
    .ov-list::-webkit-scrollbar { display: none; }
    .ov-s { width: auto; white-space: nowrap; border: 1px solid var(--line); background: #fff; padding: 6px 10px; }
    .ov-sn { overflow: visible; }
    .o-d { display: none; }
    .o-m { display: inline; }
  }
  @media (max-width: 760px) {
    .ov-table tbody tr.ov-grp, .ov-table tbody tr.ov-none { display: block !important; padding: 8px 12px; }
    .ov-table tbody tr.ov-grp td, .ov-table tbody tr.ov-none td { padding: 0; }
    .ov-table .o-n { grid-column: 1; }
    .ov-table .o-a { grid-column: 2; grid-row: 1; padding: 0 !important; width: auto; }
    .ov-facts { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
  }
</style>
