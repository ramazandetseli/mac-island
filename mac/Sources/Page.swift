import Foundation

enum Page {
    static func html(mark: String) -> String {
        source.replacingOccurrences(of: "MARK", with: mark).replacingOccurrences(of: "TONGUE", with: Tongue.phoneTurkish ? "tr" : "en").replacingOccurrences(of: "SYSTEM", with: "mac")
    }

    /// Kavra for Windows takes the same page out of this file, so it has to stay between these quotes.
    private static let source = #"""
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover">
<title>Kavra</title>
<style>
* { box-sizing: border-box; -webkit-tap-highlight-color: transparent }
html, body { margin: 0; height: 100%; overflow: hidden; background: #000; color: #edf2fa; font: 16px/1.4 -apple-system, system-ui, Roboto, sans-serif; overscroll-behavior: none }
#all { position: fixed; left: 0; top: 0; display: flex; flex-direction: column; transform-origin: 0 0; background: #000 }
#stage { position: relative; flex: 1; min-width: 0; min-height: 0; touch-action: none; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; overflow: hidden }
canvas { position: absolute; left: 0; top: 0; width: 100%; height: 100% }
#say { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(320px, 86%); text-align: center; color: #a7b0be }
#bar { display: flex; justify-content: space-between; gap: 2px; padding: 6px; background: #14171c }
button { font: inherit; color: inherit; background: none; border: 0; border-radius: 10px; min-width: 44px; min-height: 44px; padding: 0 10px }
button:active { background: #2c323b }
button:focus-visible, textarea:focus-visible { outline: 2px solid #7dbaff; outline-offset: 1px }
#bar button { position: relative; flex: 1; padding: 0; display: grid; place-items: center }
#bar button[aria-pressed=true] { background: #7dbaff; color: #06121f }
#bar svg { width: 24px; height: 24px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round }
#mic.on { background: #ffb357; color: #1d1100 }
#jobs.new::after { content: ""; position: absolute; right: 24%; top: 6px; width: 10px; height: 10px; border-radius: 50%; background: #ffb357 }
.wide #bar { flex-direction: column; width: 56px }
.wide #all, #all.wide { flex-direction: row }
#news { position: absolute; left: 10px; right: 10px; top: 10px; background: #ffb357; color: #1d1100; border-radius: 12px; padding: 10px 14px; text-align: left; min-height: 0 }
#news:active { background: #ffc47c }
.sheet { background: #14171c; padding: 10px; max-height: 62%; display: flex; flex-direction: column; gap: 8px; min-width: 0 }
.wide .sheet { width: 320px; max-height: none; order: -1 }
[hidden] { display: none !important }
textarea { width: 100%; font: inherit; color: inherit; background: #242a33; border: 0; border-radius: 10px; padding: 10px 12px; resize: none; min-height: 46px }
.row { display: flex; gap: 6px }
.row button { flex: 1; background: #242a33 }
.row .main { background: #7dbaff; color: #06121f }
.keys { overflow-x: auto; flex: none }
.keys button { flex: none; font-size: 15px }
.wide .keys { flex-wrap: wrap; overflow: visible }
.keys button[aria-pressed=true] { background: #7dbaff; color: #06121f }
#cards { overflow-y: auto; display: flex; flex-direction: column; gap: 12px; overscroll-behavior: contain; min-height: 0 }
.card { white-space: pre-wrap; overflow-wrap: anywhere; font-size: 15px }
.card .row { flex-wrap: wrap; margin-top: 8px; white-space: normal }
.card .row button { flex: 1 1 40% }
</style>
</head>
<body>
<div id="all">
  <div id="stage"><canvas id="film"></canvas><div id="say"></div><button id="news" hidden></button></div>
  <div class="sheet" id="write" hidden>
    <div class="row keys" id="keys"></div>
    <textarea id="text" rows="2" autocapitalize="off" autocomplete="off" autocorrect="off" spellcheck="false"></textarea>
    <div class="row"><button id="put"></button><button id="send" class="main"></button></div>
  </div>
  <div class="sheet" id="work" hidden>
    <div id="cards"></div>
    <textarea id="goal" rows="2"></textarea>
    <div class="row"><button id="give" class="main"></button></div>
  </div>
  <div id="bar">
    <button id="mode"><svg viewBox="0 0 24 24"><path d="M5 3l14 8-6 2-3 6z"/></svg></button>
    <button id="left"><svg viewBox="0 0 24 24"><path d="M15 5l-7 7 7 7"/></svg></button>
    <button id="up"><svg viewBox="0 0 24 24"><rect x="3" y="4" width="8" height="7" rx="1.5"/><rect x="13" y="4" width="8" height="7" rx="1.5"/><rect x="3" y="13" width="8" height="7" rx="1.5"/><rect x="13" y="13" width="8" height="7" rx="1.5"/></svg></button>
    <button id="right"><svg viewBox="0 0 24 24"><path d="M9 5l7 7-7 7"/></svg></button>
    <button id="board"><svg viewBox="0 0 24 24"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/></svg></button>
    <button id="mic"><svg viewBox="0 0 24 24"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/></svg></button>
    <button id="jobs"><svg viewBox="0 0 24 24"><path d="M4 6h16M4 12h10M4 18h7M17 15l2 2 3-4"/></svg></button>
    <button id="screen" hidden><svg viewBox="0 0 24 24"><rect x="2" y="5" width="12" height="9" rx="1.5"/><path d="M17 8h3.500a1.500 1.500 0 0 1 1.500 1.500v8a1.500 1.500 0 0 1-1.500 1.500h-9a1.500 1.500 0 0 1-1.500-1.500V17"/></svg></button>
    <button id="turn"><svg viewBox="0 0 24 24"><rect x="3" y="8" width="11" height="13" rx="2"/><path d="M10 4h6a4 4 0 0 1 4 4v4M17 9l3 3 3-3"/></svg></button>
  </div>
</div>
<script src="https://telegram.org/js/telegram-web-app.js" nonce="MARK"></script>
<script nonce="MARK">
const $ = id => document.getElementById(id), app = window.Telegram?.WebApp, all = $("all"), stage = $("stage"), film = $("film"), pen = film.getContext("2d")
const turkish = "TONGUE" === "tr", pc = "SYSTEM" === "windows", L = (en, tr) => turkish ? tr : en
// Other words for Windows
const W = (mac, windows) => pc ? windows : mac
document.documentElement.lang = turkish ? "tr" : "en"
const names = {
  mode: L("Trackpad mode", "Trackpad modu"), left: W(L("Window on the left", "Soldaki pencere"), L("Window before", "Önceki pencere")), right: W(L("Window on the right", "Sağdaki pencere"), L("Next window", "Sonraki pencere")), screen: L("Next screen", "Diğer ekran"), up: L("All windows", "Tüm pencereler"),
  mic: L("Speak", "Sesle yaz"), board: L("Keyboard", "Klavye"), jobs: L("Jobs", "İşler"), turn: L("Turn the picture", "Görüntüyü yan çevir"), text: W(L("Text to type on the Mac", "Mac'e yazılacak metin"), L("Text to type on the computer", "Bilgisayara yazılacak metin")), goal: L("Job for Claude", "Claude'a iş")
}
for (const id in names) $(id).setAttribute("aria-label", names[id])
$("text").placeholder = W(L("Tap a text box on the Mac, then write here", "Mac'te bir yazı kutusuna dokun, sonra buraya yaz"), L("Tap a text box on the screen, then write here", "Ekranda bir yazı kutusuna dokun, sonra buraya yaz"))
$("goal").placeholder = L("What should Claude do?", "Claude ne yapsın?")
$("put").textContent = L("Type", "Yaz"); $("send").textContent = L("Type and send", "Yaz ve gönder"); $("give").textContent = L("Start the job", "İşi başlat")
const say = text => { $("say").textContent = text; $("say").hidden = !text }

let line, info = {}, turned = false, mouse = false, picture, wide = 0, high = 0, zoom = 1, ox = 0, oy = 0, at = [0.5, 0.5], dirty = false, decoder, waitingKey = true, lost = 0, over = false
const send = body => { if (line?.readyState === 1) line.send(JSON.stringify(body)) }

function size() {
  const w = innerWidth, h = innerHeight, inset = app?.safeAreaInset || {}, more = app?.contentSafeAreaInset || {}
  const edge = side => (inset[side] || 0) + (more[side] || 0), sheet = !$("write").hidden || !$("work").hidden, side = turned && !sheet && w < h
  all.style.width = (side ? h : w) + "px"; all.style.height = (side ? w : h) + "px"
  all.style.transform = side ? `translate(${w}px, 0) rotate(90deg)` : "none"
  all.style.padding = (side ? [edge("right"), edge("bottom"), edge("left"), edge("top")] : [edge("top"), edge("right"), edge("bottom"), edge("left")]).map(n => n + "px").join(" ")
  all.classList.toggle("wide", side || w > h)
  all.side = side
  const dots = Math.min(devicePixelRatio || 1, 3), box = [stage.offsetWidth, stage.offsetHeight]
  film.width = Math.round(box[0] * dots); film.height = Math.round(box[1] * dots); film.dots = dots
  hold(); paint()
}
const fit = () => wide ? Math.min(stage.offsetWidth / wide, stage.offsetHeight / high) : 1
function hold() {
  const s = fit() * zoom, w = wide * s, h = high * s, W = stage.offsetWidth, H = stage.offsetHeight
  ox = w <= W ? (W - w) / 2 : Math.min(0, Math.max(W - w, ox)); oy = h <= H ? (H - h) / 2 : Math.min(0, Math.max(H - h, oy))
}
function paint() {
  if (dirty) return
  dirty = true
  requestAnimationFrame(() => {
    dirty = false
    pen.setTransform(1, 0, 0, 1, 0, 0); pen.fillStyle = "#000"; pen.fillRect(0, 0, film.width, film.height)
    if (!picture) return
    const s = fit() * zoom * film.dots
    pen.imageSmoothingQuality = "high"
    pen.drawImage(picture, ox * film.dots, oy * film.dots, wide * s, high * s)
  })
}
function show(next, w, h) {
  picture?.close?.(); picture = next
  if (w !== wide || h !== high) { wide = w; high = h; hold() }
  say(""); paint()
}
const stageAt = t => { const r = stage.getBoundingClientRect(); return all.side ? [t.clientY - r.top, r.right - t.clientX] : [t.clientX - r.left, t.clientY - r.top] }
const macAt = p => { const s = fit() * zoom; return [(p[0] - ox) / (wide * s), (p[1] - oy) / (high * s)].map(n => Math.min(1, Math.max(0, n))) }
const points = () => (info.width || wide) / (wide * fit() * zoom || 1)

function decode(shape) {
  decoder?.state !== "closed" && decoder?.close?.()
  const hex = n => shape[n].toString(16).padStart(2, "0")
  waitingKey = true
  decoder = new VideoDecoder({ output: f => show(f, f.displayWidth, f.displayHeight), error: () => { waitingKey = true; decoder = null; again = shape; send({ fresh: 1 }) } })
  decoder.configure({ codec: "avc1." + hex(1) + hex(2) + hex(3), description: shape, optimizeForLatency: true })
}
let again
function frame(data) {
  const view = new DataView(data), kind = view.getUint8(0), number = view.getUint32(1), body = new Uint8Array(data, 5)
  if (kind === 0) return decode(body.slice())
  send({ got: number })
  if (kind === 3) return createImageBitmap(new Blob([body], { type: "image/jpeg" })).then(b => show(b, b.width, b.height)).catch(() => {})
  if (!decoder && again && kind === 1) decode(again)
  if (!decoder || (waitingKey && kind !== 1)) return
  waitingKey = false
  try { decoder.decode(new EncodedVideoChunk({ type: kind === 1 ? "key" : "delta", timestamp: number * 40000, data: body })) } catch { waitingKey = true; send({ fresh: 1 }) }
}

function join() {
  if (over || document.hidden) return
  say(W(L("Connecting to the Mac…", "Mac'e bağlanıyorum…"), L("Connecting to the computer…", "Bilgisayara bağlanıyorum…")))
  const mine = line = new WebSocket(location.origin.replace("http", "ws") + location.pathname.replace(/\/$/, "") + "/line")
  let met = false
  line.binaryType = "arraybuffer"
  line.onopen = () => send({ hello: app?.initData || "", video: "VideoDecoder" in window })
  line.onmessage = e => {
    if (mine !== line) return
    if (typeof e.data !== "string") return frame(e.data)
    const news = JSON.parse(e.data)
    if (news.ready) {
      met = true; lost = 0; info = news.ready; wide = 0
      say(info.locked ? W(L("The Mac is locked. I cannot show or use its screen until it is unlocked there.", "Mac kilitli. Kilidi oradan açılana kadar ekranını gösteremem."), L("The computer is locked. I cannot show or use its screen until it is unlocked there.", "Bilgisayar kilitli. Kilidi oradan açılana kadar ekranını gösteremem.")) : L("Waiting for the picture…", "Görüntü bekleniyor…"))
      $("jobs").hidden = $("mic").hidden = pc; $("screen").hidden = !(info.screens > 1)
      if (!info.hands) tell(L("You can only watch. On the Mac, allow Kavra under Privacy, Accessibility.", "Şimdilik sadece izleyebilirsin. Mac'te Gizlilik, Erişilebilirlik bölümünden Kavra'ya izin ver."))
    }
    if (news.blind) say(W(L("I cannot see the screen. On the Mac, allow Kavra under Privacy, Screen Recording, then open this again.", "Ekranı göremiyorum. Mac'te Gizlilik, Ekran Kaydı bölümünden Kavra'ya izin ver, sonra burayı yeniden aç."), L("I cannot see the screen. The computer may be locked, or Windows is asking for permission there.", "Ekranı göremiyorum. Bilgisayar kilitli olabilir ya da Windows orada izin soruyor olabilir.")))
    if (news.taken) { over = true; line = null; mine.close(); picture?.close?.(); picture = null; paint(); return say(L("The screen is open on another page now.", "Ekran şimdi başka bir sayfada açık.")) }
    if (news.at) follow(news.at)
    if (news.card) card(news.card)
    if ("said" in news) hear(news.said, news.end)
    if (news.deaf) { quit(); tell(news.deaf) }
  }
  line.onclose = () => {
    quit()
    if (mine !== line || over) return
    picture?.close?.(); picture = null; paint()
    lost++
    if (lost > (met ? 8 : 4)) { over = true; return say(L("The connection ended. Press Live screen in the chat to open a new one.", "Bağlantı bitti. Yenisi için sohbette Canlı ekran'a bas.")) }
    say(L("The connection dropped. Trying again…", "Bağlantı koptu. Yeniden deniyorum…"))
    setTimeout(join, 700 * lost)
  }
}
setInterval(() => send({ beat: 1 }), 5000)
document.addEventListener("visibilitychange", () => { if (document.hidden) { const old = line; line = null; old?.close() } else if (!line) join() })
function follow(to) {
  at = to
  if (!mouse || zoom === 1) return
  const s = fit() * zoom, x = ox + at[0] * wide * s, y = oy + at[1] * high * s, W = stage.offsetWidth, H = stage.offsetHeight, m = 60
  if (x < m) ox += m - x; if (x > W - m) ox -= x - W + m; if (y < m) oy += m - y; if (y > H - m) oy -= y - H + m
  hold(); paint()
}

let sum = null, queued = false, glide = 0
function drift(kind, x, y) {
  if (sum && sum.kind !== kind) flush()
  sum = sum || { kind, x: 0, y: 0 }; sum.x += x; sum.y += y
  if (!queued) { queued = true; requestAnimationFrame(() => { queued = false; flush() }) }
}
function flush() {
  if (!sum) return
  const k = points()
  const x = sum.x * k, y = sum.y * k
  if (Math.abs(x) >= 1 || Math.abs(y) >= 1) { send({ [sum.kind]: [x, y] }); sum = null }
}
function coast(x, y) {
  const mine = ++glide
  const step = () => { if (mine !== glide || Math.hypot(x, y) < 0.4) return; drift("scroll", x, y); x *= 0.94; y *= 0.94; requestAnimationFrame(step) }
  step()
}

let g = null, lastTap = { time: 0, p: [0, 0], count: 0 }
const buzz = () => app?.HapticFeedback?.impactOccurred?.("light")
const middle = list => [list.reduce((s, p) => s + p[0], 0) / list.length, list.reduce((s, p) => s + p[1], 0) / list.length]
const spread = list => Math.hypot(list[0][0] - list[1][0], list[0][1] - list[1][1])
function swipe(way) { send({ swipe: way }); buzz() }
const turn = (dx, dy) => Math.abs(dx) > Math.abs(dy) ? swipe((dx > 0) === !!info.natural ? "left" : "right") : swipe(dy < 0 ? "up" : "down")

stage.addEventListener("touchstart", e => {
  if (e.target.closest("button")) return
  e.preventDefault(); glide++
  const list = [...e.touches].map(stageAt), now = performance.now()
  if (!g) {
    g = { most: 0, moved: false, start: now, drag: false, held: false, speed: [0, 0] }
    g.timer = setTimeout(() => { if (g && g.most === 1 && !g.moved) { g.held = true; buzz() } }, 420)
  }
  if (g.drag && list.length > 1) return
  g.most = Math.max(g.most, list.length)
  g.list = list; g.from = g.now = middle(list); g.gap = list.length > 1 ? spread(list) : 0; g.kind = null
}, { passive: false })

stage.addEventListener("touchmove", e => {
  e.preventDefault()
  if (!g || g.done || !g.list) return
  const list = [...e.touches].map(stageAt)
  if (list.length !== g.list.length) return
  const p = middle(list), dx = p[0] - g.now[0], dy = p[1] - g.now[1], far = Math.hypot(p[0] - g.from[0], p[1] - g.from[1])
  if (g.most >= 3) {
    if (list.length >= 3 && far > 45) { g.done = g.moved = true; turn(p[0] - g.from[0], p[1] - g.from[1]) }
    return
  }
  if (list.length === 2) {
    const gap = spread(list)
    if (!g.kind) {
      if (Math.abs(gap - g.gap) > 18) g.kind = "zoom"
      else if (far > 10) g.kind = "pan"
      else return
      g.moved = true; g.now = p; g.gap = gap
      if (g.kind === "pan" && !mouse && zoom === 1) send({ move: macAt(g.from) })
      return
    }
    if (g.kind === "zoom") {
      const next = Math.min(6, Math.max(1, zoom * gap / (g.gap || gap))), k = next / zoom
      ox = p[0] - (g.now[0] - ox) * k; oy = p[1] - (g.now[1] - oy) * k; zoom = next < 1.04 ? 1 : next
      hold(); paint()
    } else if (!mouse && zoom > 1) { ox += dx; oy += dy; hold(); paint() }
    else drift("scroll", dx, dy)
    g.gap = gap; g.now = p
    return
  }
  if (g.most > 1) return
  if (!g.moved) {
    if (far < 8) return
    g.moved = true; clearTimeout(g.timer)
    if (g.held) {
      g.drag = true
      if (!mouse) send({ move: macAt(g.from) })
      send({ press: true })
    } else if (!mouse) send({ move: macAt(g.from) })
  }
  if (mouse) drift("slide", dx * 1.3, dy * 1.3)
  else if (g.drag) send({ move: macAt(p) })
  else { drift("scroll", dx, dy); g.speed = [g.speed[0] * 0.6 + dx * 0.4, g.speed[1] * 0.6 + dy * 0.4]; g.at = performance.now() }
  g.now = p
}, { passive: false })

function lift(e) {
  if (!g) return
  e.preventDefault()
  const list = [...e.touches].map(stageAt)
  if (list.length) { g.list = list; g.now = g.from = middle(list); g.gap = list.length > 1 ? spread(list) : 0; g.kind = null; return }
  clearTimeout(g.timer)
  const was = g, now = performance.now()
  g = null
  if (sum) flush()
  if (was.drag) return send({ press: false })
  if (e.type === "touchcancel" || was.done) return
  if (was.moved) { if (!mouse && was.most === 1 && now - was.at < 60) coast(...was.speed); return }
  if (was.most > 2) return
  const spot = was.from, right = was.held || was.most === 2
  if (right && now - was.start > 420 && was.most === 2) return
  if (!mouse) send({ move: macAt(spot) })
  if (right) return send({ click: 0 })
  const near = Math.hypot(spot[0] - lastTap.p[0], spot[1] - lastTap.p[1]) < 28 && now - lastTap.time < 340
  const count = near ? lastTap.count % 3 + 1 : 1
  lastTap = { time: now, p: spot, count }
  send({ click: count })
}
stage.addEventListener("touchend", lift, { passive: false })
stage.addEventListener("touchcancel", lift, { passive: false })
document.addEventListener("gesturestart", e => e.preventDefault())

$("mode").onclick = () => { mouse = !mouse; $("mode").setAttribute("aria-pressed", mouse); tell(mouse ? L("Trackpad: slide to move the pointer, tap to click there, two fingers to scroll.", "Trackpad: parmağını kaydır, imleç gitsin; dokununca oraya tıklar. İki parmak sayfayı kaydırır.") : L("Touch: tap where you want to click, slide to scroll.", "Dokunma: tıklamak istediğin yere dokun, kaydırınca sayfa kayar.")) }
$("mode").setAttribute("aria-pressed", false)
for (const way of ["left", "right", "up"]) $(way).onclick = () => swipe(way)
$("screen").onclick = () => { zoom = 1; send({ screen: true }) }
$("turn").onclick = () => { turned = !turned; zoom = 1; size() }
function open(id) {
  for (const one of ["write", "work"]) $(one).hidden = one !== id || !$(one).hidden
  $("board").setAttribute("aria-pressed", !$("write").hidden); $("jobs").setAttribute("aria-pressed", !$("work").hidden)
  if (!$("work").hidden) { $("jobs").classList.remove("new"); $("news").hidden = true; $("cards").scrollTop = 1e6 } else if ($("write").hidden) document.activeElement?.blur()
  size()
}
$("board").onclick = () => { open("write"); if (!$("write").hidden) $("text").focus() }
$("jobs").onclick = () => open("work")

const mods = new Set(), sticky = pc ? { Ctrl: "ctrl", Win: "win", Alt: "alt", Shift: "shift" } : { "⌘": "cmd", "⌃": "ctrl", "⌥": "alt", "⇧": "shift" }, main = pc ? "ctrl" : "cmd"
const plain = { esc: "escape", tab: "tab", "⌫": "delete", "⏎": "return", "←": "left", "↑": "up", "↓": "down", "→": "right" }
const press = key => { send({ key: [...mods, key].join("+") }); mods.clear(); document.querySelectorAll("#keys [data-mod]").forEach(b => b.setAttribute("aria-pressed", false)) }
const quick = { [L("Copy", "Kopyala")]: main + "+c", [L("Paste", "Yapıştır")]: main + "+v", [L("Undo", "Geri al")]: main + "+z" }
function key(title, act, mod) {
  const b = document.createElement("button")
  b.textContent = title
  if (mod) { b.dataset.mod = mod; b.setAttribute("aria-pressed", false) }
  b.onpointerdown = e => e.preventDefault()
  b.onclick = () => act(b)
  $("keys").append(b)
}
for (const t of ["esc", "tab", "⌫", "⏎"]) key(t, () => press(plain[t]))
for (const t in sticky) key(t, b => { const m = sticky[t], on = !mods.has(m); on ? mods.add(m) : mods.delete(m); b.setAttribute("aria-pressed", on) }, sticky[t])
for (const t of ["←", "↑", "↓", "→"]) key(t, () => press(plain[t]))
for (const t in quick) key(t, () => send({ key: quick[t] }))
$("text").addEventListener("beforeinput", e => {
  if (!mods.size || !e.data) return
  e.preventDefault()
  press(e.data === " " ? "space" : e.data.slice(-1).toLowerCase())
})
let ear = null, box = null, before = "", after = null, starting = false
const grow = area => { area.style.height = "auto"; area.style.height = Math.min(area.scrollHeight, 150) + "px" }
for (const id of ["text", "goal"]) $(id).addEventListener("input", () => grow($(id)))
function mute() { ear?.stream.getTracks().forEach(t => t.stop()); ear?.context.close(); ear = null }
function quit() { mute(); box = after = null; $("mic").classList.remove("on"); $("mic").setAttribute("aria-pressed", false) }
async function listen() {
  if (starting) return
  if (ear) { mute(); send({ voice: "stop" }); return }
  if (box) { send({ voice: "cancel" }); return quit() }
  if ($("write").hidden && $("work").hidden) open("write")
  starting = true
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, noiseSuppression: true, autoGainControl: true } })
    const context = new (window.AudioContext || window.webkitAudioContext)(), source = context.createMediaStreamSource(stream), node = context.createScriptProcessor(4096, 1, 1), step = context.sampleRate / 16000
    await context.resume()
    ear = { stream, context, node }
    box = $("work").hidden ? $("text") : $("goal")
    before = box.value.trim() ? box.value.trim() + " " : ""
    send({ voice: "start" })
    let place = 0
    node.onaudioprocess = e => {
      if (!ear || line?.readyState !== 1) return
      const wave = e.inputBuffer.getChannelData(0), out = []
      for (; place < wave.length; place += step) { let sum = 0, n = 0; for (let i = Math.floor(place); i < Math.min(wave.length, Math.floor(place + step)); i++) { sum += wave[i]; n++ } out.push(Math.max(-1, Math.min(1, n ? sum / n : 0)) * 32767) }
      place -= wave.length
      line.send(Int16Array.from(out).buffer)
    }
    source.connect(node); node.connect(context.destination)
    $("mic").classList.add("on"); $("mic").setAttribute("aria-pressed", true)
    tell(L("Listening. Press the microphone again when you are done.", "Dinliyorum. Bitince mikrofona tekrar bas."))
    buzz()
  } catch {
    quit()
    tell(L("I could not use the microphone. Allow it for Telegram in the phone's settings, or send a voice message in the chat.", "Mikrofonu açamadım. Telefon ayarlarından Telegram'a mikrofon izni ver ya da sohbette sesli mesaj at."))
  }
  starting = false
}
function hear(text, end) {
  if (!box) return
  if (text) { box.value = before + text; grow(box); box.scrollTop = 1e6 }
  if (!end) return
  const next = after
  if (!text) tell(L("I heard no words.", "Bir söz duyamadım."))
  quit()
  if (text) next?.()
}
const settled = act => () => { if (!box) return act(); after = act; if (ear) { mute(); send({ voice: "stop" }) } }
$("mic").onpointerdown = e => e.preventDefault()
$("mic").onclick = listen
const type = enter => { const text = $("text").value; if (text || enter) send({ type: text, enter }); $("text").value = ""; grow($("text")) }
$("put").onclick = settled(() => type(false)); $("send").onclick = settled(() => type(true))
$("give").onclick = settled(() => { const text = $("goal").value.trim(); if (text) { send({ job: text }); $("goal").value = ""; grow($("goal")) } })

let quiet
function tell(text, act) {
  const news = $("news")
  news.textContent = text; news.hidden = false; news.onclick = () => { news.hidden = true; act?.() }
  clearTimeout(quiet)
  if (!act) quiet = setTimeout(() => news.hidden = true, 4500)
}
function card(news) {
  let box = document.querySelector(`[data-card="${Number(news.id)}"]`), fresh = !box
  if (!box) { box = document.createElement("div"); box.className = "card"; box.dataset.card = news.id; $("cards").append(box); while ($("cards").children.length > 12) $("cards").firstChild.remove() }
  box.textContent = news.text
  if (news.buttons.length) {
    const row = document.createElement("div"); row.className = "row"
    for (const [title, data] of news.buttons) { const b = document.createElement("button"); b.textContent = title; b.onclick = () => { row.remove(); send({ tap: data, on: news.id }) }; row.append(b) }
    box.append(row)
  }
  if (!fresh) return
  $("cards").scrollTop = 1e6
  if ($("work").hidden && !news.old) { $("jobs").classList.add("new"); tell(news.text.split("\n")[0], () => { if ($("work").hidden) open("work") }) }
}

try { app?.ready(); app?.expand(); app?.setHeaderColor?.("#000000"); app?.disableVerticalSwipes?.(); if (app?.isVersionAtLeast?.("8.0")) app.requestFullscreen?.() } catch {}
for (const name of ["safeAreaChanged", "contentSafeAreaChanged", "viewportChanged", "fullscreenChanged"]) app?.onEvent?.(name, size)
addEventListener("resize", size); visualViewport?.addEventListener("resize", () => { all.style.maxHeight = all.side ? "none" : visualViewport.height + "px"; size() })
size(); join()
</script>
</body>
</html>
"""#
}
