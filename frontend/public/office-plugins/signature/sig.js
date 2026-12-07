// ปลั๊กอินเบื้องหลังของตัวแก้ไขเอกสาร: หน้าเว็บ ISO (ต้นทางเดียวกับไฟล์นี้) เรียก window.__isoSigPlugin.insert(...)
//   เพื่อวางรูปลายเซ็นที่ตำแหน่งเคอร์เซอร์ — รูปได้มาจาก /api/signatures/use (สิทธิ์ + PIN + audit) ที่หน้าเว็บเท่านั้น
;(function () {
  var host = null
  try { host = window.top !== window && window.top.location.origin === location.origin ? window.top : null } catch (e) { host = null }

  function run(fn, cb) {
    window.Asc.plugin.callCommand(fn, false, true, function (r) { cb(r) })
  }

  // image: data URL (png) · w,h: ขนาดเป็น EMU
  function insert(image, w, h) {
    return new Promise(function (resolve, reject) {
      var info = window.Asc.plugin.info || {}
      var type = info.editorType || 'word'
      window.Asc.scope.img = image
      window.Asc.scope.w = w
      window.Asc.scope.h = h
      var t = setTimeout(function () { reject(new Error('ตัวแก้ไขไม่ตอบ')) }, 8000)
      var done = function (r) { clearTimeout(t); r === false ? reject(new Error('วางรูปไม่ได้')) : resolve(true) }
      if (type === 'word' || type === 'pdf') {
        run(function () {
          var d = Api.GetDocument()
          var img = Api.CreateImage(Asc.scope.img, Asc.scope.w, Asc.scope.h)
          // เลือกรูปอยู่ → วางต่อท้ายย่อหน้าของรูปนั้น (ไม่แทนที่รูปเดิม)
          var sel = d.GetSelectedDrawings ? d.GetSelectedDrawings() : []
          if (sel && sel.length) {
            var para = sel[sel.length - 1].GetParentParagraph()
            if (para) { d.RemoveSelection(); para.AddDrawing(img); return true }
          }
          // เลือกข้อความอยู่ → ยกเลิกการเลือกก่อน (ไม่ลบข้อความที่เลือก)
          d.RemoveSelection()
          var p = Api.CreateParagraph()
          p.AddDrawing(img)
          return d.InsertContent([p], true)
        }, done)
      } else if (type === 'cell') {
        run(function () {
          var s = Api.GetActiveSheet()
          var c = s.ActiveCell
          s.AddImage(Asc.scope.img, Asc.scope.w, Asc.scope.h, c.GetCol() - 1, 0, c.GetRow() - 1, 0)
          return true
        }, done)
      } else if (type === 'slide') {
        run(function () {
          var pr = Api.GetPresentation()
          var sl = pr.GetCurrentSlide()
          var img = Api.CreateImage(Asc.scope.img, Asc.scope.w, Asc.scope.h)
          sl.AddObject(img)
          return true
        }, done)
      } else { clearTimeout(t); reject(new Error('ตัวแก้ไขชนิดนี้ยังไม่รองรับ')) }
    })
  }

  window.Asc.plugin.init = function () {
    if (!host) return
    host.__isoSigPlugin = { insert: insert, editorType: (window.Asc.plugin.info || {}).editorType || '' }
    try { host.dispatchEvent(new host.CustomEvent('iso-sig-plugin', { detail: true })) } catch (e) {}
  }
  window.Asc.plugin.button = function () {}
  window.addEventListener('unload', function () {
    try { if (host && host.__isoSigPlugin && host.__isoSigPlugin.insert === insert) delete host.__isoSigPlugin } catch (e) {}
  })
})()
