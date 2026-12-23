// Optional macOS integration test of the offline view. Uses a local, nonpersistent
// WebKit view. A window outside the desktop lets WebKit drive its media clock.
import AppKit
import WebKit

struct CheckError: Error, CustomStringConvertible {
  let description: String
  init(_ message: String) { description = message }
}

@MainActor final class Check {
  let holder: NSWindow
  let view: WKWebView
  let movie: Bool
  let path: String

  init(width: Int, height: Int, path: String, movie: Bool) {
    let config = WKWebViewConfiguration()
    config.websiteDataStore = WKWebsiteDataStore.nonPersistent()
    config.mediaTypesRequiringUserActionForPlayback = []
    view = WKWebView(frame: NSRect(x: 0, y: 0, width: width, height: height), configuration: config)
    holder = NSWindow(
      contentRect: NSRect(x: -4000, y: -4000, width: width, height: height),
      styleMask: [.borderless], backing: .buffered, defer: false)
    holder.contentView = view
    holder.ignoresMouseEvents = true
    holder.alphaValue = 0.01
    holder.orderFrontRegardless()
    self.movie = movie
    self.path = path
  }

  func test(_ expression: String) async throws {
    let value = try await view.evaluateJavaScript(expression)
    if value as? Bool != true {
      throw CheckError("Check failed: " + expression + " got " + String(describing: value))
    }
  }
  func until(_ expression: String) async throws {
    for _ in 0..<80 {
      if let ok = try? await view.evaluateJavaScript(expression) as? Bool, ok { return }
      try await Task.sleep(nanoseconds: 100_000_000)
    }
    let page = try? await view.evaluateJavaScript(
      "document.body.innerText+' ready='+player.readyState+' time='+player.currentTime+' active='+active+' waiting='+waiting+' url='+player.currentSrc+' loading='+player.networkState+' err='+player.error?.message"
    )
    throw CheckError("Timed out: " + expression + "; page: " + String(describing: page))
  }
  func perform(_ expression: String) async throws {
    _ = try await view.evaluateJavaScript(expression + ";true")
  }
  func snapshot(_ dest: String) async throws {
    let shot = try await view.takeSnapshot(configuration: nil)
    guard let data = shot.tiffRepresentation,
      let png = NSBitmapImageRep(data: data)?.representation(using: .png, properties: [:])
    else { throw CheckError("Snapshot unavailable") }
    try png.write(to: URL(fileURLWithPath: dest))
  }
  func run(output: String, duel: Bool) async throws {
    let initial = "director"
    let url = URL(fileURLWithPath: path)
    view.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
    try await until(
      "document.readyState==='complete' && typeof active==='string' && active==='\(initial)'")
    try await test("document.documentElement.scrollWidth<=window.innerWidth && buttons.length===6")
    try await test("buttons.filter(b=>b.getAttribute('aria-pressed')==='true').length===1")
    if movie {
      try await until("!waiting && !player.hidden && player.videoWidth>0")
      try await perform("player.currentTime=2.79")
      try await until(
        "!player.seeking && player.readyState>=2 && Math.abs(player.currentTime-2.79)<0.04")
    } else {
      try await until("!still.hidden && still.naturalWidth>0")
    }
    try await snapshot(output)
    try await test("editor.value===promptSources.director.short_text && variant==='short_text' && saveText.href.startsWith('blob:')")
    try await test("copyText.disabled===false && resetText.disabled && editor.value.includes('白模')")
    if duel {
      try await test("editor.value.includes('乙先出拳') && !editor.value.includes('米/秒') && document.getElementById('exchanges').hidden")
    }
    try await perform("variants[1].click()")
    try await test("variant==='text' && editor.value===promptSources.director.text")
    if movie {
      try await test("editor.value.includes('3.7–8 秒') && editor.value.includes('从左向右') && editor.value.includes('2.8 秒')")
    } else {
      try await test("editor.value.includes('参考图') && !editor.value.includes('一镜到底')")
    }
    try await perform("editor.value+=' 增补 123。';editor.dispatchEvent(new Event('input'));['1',' ','ArrowRight'].forEach(key=>editor.dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true})))")
    try await test("active==='director' && !resetText.disabled && (!isVideo || player.paused && frame()===66)")
    try await perform("fetch(saveText.href).then(r=>r.text()).then(t=>window.savedText=t)")
    try await until("window.savedText===editor.value+String.fromCharCode(10)")
    // Local stub verifies the string without modifying the user's clipboard.
    try await perform("Object.defineProperty(navigator,'clipboard',{value:{writeText:async t=>{window.testCopy=t}},configurable:true});copyText.click()")
    try await until("window.testCopy===editor.value && copyState.textContent.includes('已复制')")
    try await perform("Object.defineProperty(navigator,'clipboard',{value:null,configurable:true});document.execCommand=()=>false;copyText.click()")
    try await test("editor.selectionStart===0 && editor.selectionEnd===editor.value.length && copyState.textContent.includes('已选中')")
    try await perform("editor.blur();variants[0].click()")
    try await test("editor.value===promptSources.director.short_text")
    try await perform("variants[1].click()")
    try await test("editor.value.endsWith('增补 123。')")
    try await perform("window.scrollTo(0,0)")
    for (n, mode) in ["pose", "minimal", "structure", "clay", "director", "action"].enumerated() {
      if movie && mode == "director" {
        try await perform("inspect.click()")
        try await test("checking && !dots.hasAttribute('hidden') && !support.hidden")
      }
      if n.isMultiple(of: 2) {
        try await perform("buttons[\(n)].click()")
      } else {
        try await perform("window.dispatchEvent(new KeyboardEvent('keydown',{key:'\(n+1)'}))")
      }
      try await test(
        "active==='\(mode)' && buttons[\(n)].getAttribute('aria-pressed')==='true' && download.download.startsWith('eirru-\(mode).') && download.href===new URL(mediaPath('\(mode)/'+(isVideo?'reference.mp4':'preview.png')),document.baseURI).href"
      )
      if mode == "director" {
        try await test("editor.value.endsWith('增补 123。')")
        try await perform("resetText.click()")
        try await test("resetText.disabled && editor.value===promptSources.director.text")
      } else {
        try await test("editor.value===promptSources[active].text && !editor.value.includes('增补 123。')")
      }
      try await test("saveText.download.startsWith('eirru-'+active+'-') && document.documentElement.scrollWidth<=window.innerWidth")
      if movie {
        try await until(
          "!waiting && !player.seeking && player.readyState>=2 && Math.abs(player.currentTime-2.79)<0.04 && player.currentSrc===new URL(mediaPath('\(mode)/reference.mp4'),document.baseURI).href && player.paused"
        )
        if mode == "director" {
          try await test("inspect.hidden && !checking && dots.hasAttribute('hidden') && support.hidden && frame()===66")
          try await test("document.documentElement.scrollWidth<=window.innerWidth")
          try await snapshot(output.replacingOccurrences(of: ".png", with: "-director.png"))
        }
      } else {
        try await until(
          "still.naturalWidth>0 && still.currentSrc===new URL(mediaPath('\(mode)/preview.png'),document.baseURI).href"
        )
      }
    }
    if movie {
      try await perform("buttons[2].click();buttons[0].click();buttons[1].click()")
      try await until(
        "!waiting && !player.seeking && Math.abs(player.currentTime-2.79)<0.04 && player.currentSrc===new URL(mediaPath('minimal/reference.mp4'),document.baseURI).href"
      )
      try await test("!inspect.hidden && !checking")
      try await perform("document.getElementById('next').click()")
      try await until("!player.seeking && frame()===67 && player.paused")
      try await perform("window.dispatchEvent(new KeyboardEvent('keydown',{key:'5'}))")
      try await until("active==='director' && !waiting && !player.seeking && frame()===67 && player.paused")
      try await perform("window.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowLeft'}))")
      try await until("!player.seeking && frame()===66 && player.paused")
      try await perform("cursor.value=80;cursor.dispatchEvent(new Event('input'))")
      try await until(
        "!player.seeking && frame()===80 && player.paused && counter.textContent.includes('080')")
      try await perform("document.getElementById('toggle').click()")
      try await until("!player.paused && player.currentTime>3.45")
      try await perform("window.startTime=player.currentTime;buttons[3].click()")
      try await until(
        "!player.paused && !waiting && player.currentTime>window.startTime && player.currentSrc===new URL(mediaPath('clay/reference.mp4'),document.baseURI).href"
      )
      try await perform("player.pause()")
    }
    if duel {
      try await perform("window.dispatchEvent(new KeyboardEvent('keydown',{key:'6'}))")
      try await until("active==='action' && !waiting && !player.seeking && player.paused")
      try await test("beatRow.childElementCount===8 && !subject.hidden && otherFeet.length===192")
      try await test("!document.getElementById('cast').hidden && new Set(Array.from(document.querySelectorAll('#cast i'),dot=>dot.style.backgroundColor)).size===2")
      try await perform("beatRow.children[1].click()")
      try await until("!player.seeking && frame()===67 && /甲.*乙/.test(cue.textContent)")
      try await test("document.documentElement.scrollWidth<=window.innerWidth")
      try await snapshot(output.replacingOccurrences(of: ".png", with: "-block.png"))
      try await perform("document.getElementById('beat').click()")
      try await until("!player.seeking && frame()===79 && cue.textContent.includes('下潜')")
      try await perform("subject.click()")
      try await test("checking && actor===1 && subject.textContent.includes('乙') && !support.hidden")
      try await perform("beatRow.children[4].click()")
      try await until("!player.seeking && frame()===121 && stage.textContent==='侧步'")
      try await test("Number(dots.children[0].getAttribute('cx'))===otherFeet[121][2]/10")
      try await perform("subject.click();slow.click()")
      try await test("actor===0 && player.playbackRate===0.5 && stage.textContent==='侧步'")
      try await test("document.documentElement.scrollWidth<=window.innerWidth")
      try await snapshot(output.replacingOccurrences(of: ".png", with: "-inspect.png"))
      try await perform("buttons[4].click()")
      try await until("active==='director' && subject.hidden && !checking && !waiting && !player.seeking && frame()===121")
      try await perform("buttons[5].click()")
      try await until("active==='action' && !subject.hidden && !waiting && !player.seeking && frame()===121 && player.playbackRate===0.5")
      try await perform("beatRow.children[7].click()")
      try await until("frame()===171 && !player.seeking")
      try await perform("document.getElementById('beat').click()")
      try await until("frame()===58 && !player.seeking")
    }
    // The direct link from the project guide must also work in a standalone
    // portable copy opened from disk, with no previous selection or server.
    try await perform("location.hash='director';location.reload()")
    try await until("document.readyState==='complete' && typeof active==='string' && active==='director' && !waiting && (isVideo ? player.readyState>=2 : still.naturalWidth>0)")
    try await test("download.download.startsWith('eirru-director.') && buttons[4].getAttribute('aria-pressed')==='true'")
    try await perform("location.hash='action';location.reload()")
    try await until("document.readyState==='complete' && typeof active==='string' && active==='action' && !waiting && (isVideo ? player.readyState>=2 : still.naturalWidth>0)")
    try await test("download.download.startsWith('eirru-action.') && buttons[5].getAttribute('aria-pressed')==='true'")
    let coverage =
      movie ? "playback, seeking, frame stepping and switching" : "still image switching"
    print(
      "WebKit \(Int(view.frame.width))px · \(duel ? "duel / beat and foot review" : "standard") · \(coverage) · 6 modes, paths, width, prompt edits, TXT, clipboard stub and fallback passed"
    )
  }
}

@main struct Main {
  @MainActor static func main() {
    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)
    let args = CommandLine.arguments
    Task { @MainActor in
      do {
        guard args.count == 3 else {
          throw CheckError("Usage: verify-viewer REFERENCE_DIRECTORY SCREENSHOT_DIRECTORY")
        }
        let source = URL(fileURLWithPath: args[1], isDirectory: true)
        let output = URL(fileURLWithPath: args[2], isDirectory: true)
        try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
        for (key, width, height, movie) in [
          ("doorway", 320, 700, false), ("street", 1080, 840, true), ("street", 320, 720, true),
          ("duel", 1080, 900, true), ("duel", 320, 780, true),
        ] {
          let file = source.appendingPathComponent(key + "/compare.html")
          guard FileManager.default.fileExists(atPath: file.path) else {
            throw CheckError("Missing \(file.path)")
          }
          let check = Check(width: width, height: height, path: file.path, movie: movie)
          try await check.run(output: output.appendingPathComponent("\(key)-\(width).png").path, duel: key == "duel")
          check.holder.orderOut(nil)
        }
        exit(0)
      } catch {
        print("WebKit error: \(error)")
        exit(1)
      }
    }
    app.run()
  }
}
