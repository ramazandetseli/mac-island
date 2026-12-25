let settings = {}, state = { apps: [], snapshot: { rows: [], days: [0, 0, 0, 0, 0, 0, 0], sessions: [], projects: 0 }, lefts: [], marks: {}, media: null }
const save = change => invoke("save", { change })
const still = matchMedia("(prefers-reduced-motion: reduce)")

// ---- movement: a few springs, and a frame loop that sleeps when they rest
class Spring {
  constructor(value, stiff = 320, damp = 30) { Object.assign(this, { value, goal: value, speed: 0, stiff, damp }) }
  step(time) {
    if (still.matches) { this.value = this.goal; this.speed = 0; return false }
    for (let left = time; left > 0; left -= 1 / 240) {
      const slice = Math.min(left, 1 / 240)
      this.speed += ((this.goal - this.value) * this.stiff - this.speed * this.damp) * slice
      this.value += this.speed * slice
    }
    if (Math.abs(this.goal - this.value) < .0008 && Math.abs(this.speed) < .008) { this.value = this.goal; this.speed = 0; return false }
    return true
  }
}
const grow = new Spring(0, 420, 38), down = new Spring(0, 260, 32), rise = new Spring(0, 300, 27)
let awake = false, last = 0
function wake() { if (!awake) { awake = true; last = performance.now(); requestAnimationFrame(frame) } }
function frame(now) {
  const time = Math.min(.05, (now - last) / 1000); last = now
  const busy = [grow, down, rise].map(spring => spring.step(time)).some(Boolean)
  draw()
  if (busy) requestAnimationFrame(frame); else { awake = false; hits() }
}

// ---- where everything is when nothing is magnified
const nodes = new Map()
let rest = { items: [], width: 0, left: 0, tall: 0 }, mouse = null, held = null
const edge = 8
const magnified = () => settings.icon * settings.grow

function arrange() {
  const { icon, gap } = settings, pad = Math.max(8, gap), items = []
  let at = pad
  const put = (key, width, kind) => { items.push({ key, kind, from: at, to: at + width }); at += width + gap }
  if (settings.start) put("start", icon, "app")
  for (const app of state.apps) put(app.key, icon, "app")
  put("line", 1, "line")
  if (settings.island) put("pill", pillWidth, "pill")
  if (settings.clock) put("clock", clockWidth, "clock")
  if (!settings.island && !settings.clock) { items.pop(); at -= 1 + gap }
  const width = at - gap + pad
  rest = { items, width, left: Math.round((innerWidth - width) / 2), tall: icon + 18 }
}

// ---- magnification: every point of the bar moves by the growth between it and the mouse, so nothing jumps
function bulge(distance) {
  const reach = settings.icon * 2.6 + settings.gap, near = Math.max(-reach, Math.min(reach, distance))
  return (settings.grow - 1) * grow.value * (near / 2 + reach / (2 * Math.PI) * Math.sin(Math.PI * near / reach))
}
function spread(x) {
  if (mouse == null || !grow.value) return x
  let sum = 0
  for (const item of rest.items) {
    if (item.kind !== "app") continue
    const [low, high] = x < mouse ? [x, mouse] : [mouse, x]
    const from = Math.max(item.from, low), to = Math.min(item.to, high)
    if (to > from) sum += bulge(to - mouse) - bulge(from - mouse)
  }
  return x < mouse ? x - sum : x + sum
}

let place = {}
function draw() {
  const floor = innerHeight - edge, drop = down.value * (rest.tall + edge + 4)
  $("stage").style.transform = drop ? `translateY(${drop}px)` : ""
  const left = rest.left + spread(0), right = rest.left + spread(rest.width)
  Object.assign($("bar").style, { width: right - left + "px", height: rest.tall + "px", transform: `translate(${left}px, ${-edge}px)` })
  for (const item of rest.items) {
    const from = rest.left + spread(item.from), to = rest.left + spread(item.to), node = nodes.get(item.key)
    item.x = from; item.wide = to - from
    if (item.kind === "app") {
      const size = to - from, carried = held?.moving && held.key === item.key
      const x = carried ? held.x - size / 2 : from, y = carried ? Math.min(0, held.y - (floor - 11 - size / 2)) : 0
      node.box.style.transform = `translate(${x}px, ${-(edge + 11) + y}px) scale(${size / settings.icon})`
      node.box.style.zIndex = carried ? 2 : ""
      node.lights.style.transform = `translate(${from}px, ${-(edge + 4)}px)`; node.lights.style.width = size + "px"
      node.lights.style.opacity = carried ? 0 : 1
    } else if (item.kind === "line") Object.assign(node.box.style, { transform: `translate(${from}px, ${-(edge + 11)}px)`, height: settings.icon + "px" })
    else Object.assign(node.box.style, { transform: `translate(${from}px, ${-(edge + 5)}px)`, width: to - from + "px", height: rest.tall - 10 + "px" })
  }
  drawIsland(floor)
  drawName(floor)
}

// ---- the island: Kavra's notch, turned upside down, growing out of the bar
const island = {
  opened: false,
  open(on) {
    if (on === island.opened) return
    island.opened = on
    if (on) { Panel.render(); menu.close(); invoke("fresh") }
    rise.goal = on ? 1 : 0; wake(); hits()
  },
}
function drawIsland(floor) {
  const item = rest.items.find(item => item.key === "pill"), t = rise.value
  $("island").style.display = item ? "" : "none"
  if (!item) return
  const mix = (a, b) => a + (b - a) * t
  const top = floor - rest.tall + 5, bottom = floor - 5, x = item.x, w = item.wide, round = Math.min((bottom - top) / 2, settings.round * .62)
  const wide = Math.min(Panel.width, innerWidth - 24), goal = Math.max(12, Math.min(innerWidth - 12 - wide, x + w / 2 - wide / 2))
  const X = mix(x, goal), W = mix(w, wide), base = mix(top + round, floor - rest.tall - 9), roof = mix(top, floor - rest.tall - 9 - Panel.height)
  const R = mix(round, 24), f = Math.max(0, Math.min(13, x - X, X + W - x - w)), lift = Math.min(R, Math.max(0, base - roof) / 2)
  const shape = `M${x} ${bottom - round}V${base + f}Q${x} ${base} ${x - f} ${base}H${Math.min(x - f, X + lift)}Q${X} ${base} ${X} ${base - lift}V${roof + R}Q${X} ${roof} ${X + R} ${roof}H${X + W - R}Q${X + W} ${roof} ${X + W} ${roof + R}V${base - lift}Q${X + W} ${base} ${Math.max(x + w + f, X + W - lift)} ${base}H${x + w + f}Q${x + w} ${base} ${x + w} ${base + f}V${bottom - round}Q${x + w} ${bottom} ${x + w - round} ${bottom}H${x + round}Q${x} ${bottom} ${x} ${bottom - round}Z`
  $("shape").setAttribute("d", shape)
  const share = mix(state.snapshot.working ? .62 : .3, .5), line = `M${X + W / 2 - W * share / 2} ${roof + .7}H${X + W / 2 + W * share / 2}`
  $("edge").setAttribute("d", line); $("glow").setAttribute("d", line)
  const light = $("horizon"); light.setAttribute("gradientUnits", "userSpaceOnUse"); light.setAttribute("x1", X + W / 2 - W * share / 2); light.setAttribute("x2", X + W / 2 + W * share / 2)
  const panel = $("panel").style, shown = Math.max(0, (t - .45) / .55)
  Object.assign(panel, { width: wide + "px", height: Panel.height + "px", transform: `translate(${goal}px, ${roof}px)`, opacity: Math.min(1, shown), visibility: shown > 0 ? "visible" : "hidden", clipPath: `inset(0 ${Math.max(0, goal + wide - X - W)}px ${Math.max(0, Panel.height - (base - roof))}px ${Math.max(0, X - goal)}px round ${R}px)` })
  place = { panel: [goal, roof, wide, base - roof + 12], name: [x, top, w, bottom - top] }
}

// ---- names above the icons
let named = null
function drawName(floor) {
  const node = $("name"), item = named && rest.items.find(item => item.key === named)
  if (!item || !settings.names || held?.moving || !menu.closed || island.opened) return node.style.opacity = 0
  const width = node.offsetWidth, x = Math.max(6, Math.min(innerWidth - width - 6, item.x + item.wide / 2 - width / 2))
  node.style.transform = `translate(${x}px, ${floor - 11 - item.wide - node.offsetHeight - 12}px)`; node.style.opacity = 1
}
function call(key) {
  if (key === named) return
  named = key
  const app = state.apps.find(app => app.key === key)
  $("name").textContent = key === "start" ? L("Start", "Başlat") : app?.name ?? ""
}

// ---- menus
const menu = {
  closed: true,
  close() { if (menu.closed) return; menu.closed = true; $("menu").hidden = true; hits() },
  show(key, rows) {
    island.open(false)
    $("menu").replaceChildren(...rows.map(row => row ? make("button", { role: "menuitem", title: row[0], onclick: () => { menu.close(); row[1]() } }, row[0]) : make("hr")))
    menu.closed = false; $("menu").hidden = false
    const item = rest.items.find(item => item.key === key), box = $("menu").getBoundingClientRect()
    const x = Math.max(8, Math.min(innerWidth - box.width - 8, item.x + item.wide / 2 - box.width / 2)), y = innerHeight - edge - 11 - Math.max(settings.icon, item.kind === "app" ? item.wide : 0) - box.height - 14
    $("menu").style.transform = `translate(${x}px, ${y}px)`
    draw(); hits()
  },
  app(app) {
    const windows = app.windows.map(window => [window.title, () => invoke("focus", { window: window.id })])
    menu.show(app.key, [...windows, windows.length && null, [app.windows.length ? L("New window", "Yeni pencere") : L("Open", "Aç"), () => launch(app)],
      [app.pinned ? L("Remove from the bar", "Bardan çıkar") : L("Keep in the bar", "Barda tut"), () => invoke("pin", { key: app.key, on: !app.pinned })],
      app.windows.length && [app.windows.length > 1 ? L("Close all windows", "Tüm pencereleri kapat") : L("Close window", "Pencereyi kapat"), () => app.windows.forEach(window => invoke("close", { window: window.id }))],
    ].filter(row => row !== 0))
  },
  bar(key) {
    menu.show(key, [[L("Quick settings", "Hızlı ayarlar"), () => invoke("press", { what: "quick" })], [L("Notifications", "Bildirimler"), () => invoke("press", { what: "news" })],
      [L("Show the desktop", "Masaüstünü göster"), () => invoke("press", { what: "desktop" })],
      ...(settings.taskbar ? [[L("Windows taskbar for 15 seconds", "Windows çubuğunu 15 saniye göster"), () => invoke("peek")]] : []),
      null, [L("Bar settings", "Bar ayarları"), () => invoke("open_settings")], [L("Quit Kavra", "Kavra'yı kapat"), () => invoke("quit")]])
  },
}

// ---- apps
function launch(app) {
  const node = nodes.get(app.key)?.box
  if (node && !app.windows.length) { node.classList.add("opening"); setTimeout(() => node.classList.remove("opening"), 1500) }
  invoke("launch", { key: app.key })
}
function press(app) {
  if (!app.windows.length) return launch(app)
  if (app.windows.length > 1) return menu.show(app.key, app.windows.map(window => [window.title, () => invoke("focus", { window: window.id })]))
  invoke("toggle", { window: app.windows[0].id })
}

function render() {
  const keep = new Set(["line", "pill", "clock"])
  if (settings.start) keep.add("start")
  for (const app of state.apps) keep.add(app.key)
  for (const [key, node] of nodes) if (!keep.has(key)) { node.box.remove(); node.lights?.remove(); nodes.delete(key) }
  const add = (key, about) => {
    if (nodes.has(key)) return nodes.get(key)
    const box = make("button", { class: "app", tabindex: -1 }), lights = make("div", { class: "lights" })
    box.dataset.key = key; about(box); $("apps").append(box, lights)
    nodes.set(key, { box, lights }); return nodes.get(key)
  }
  if (settings.start) { const node = add("start", box => box.append(sign("grid"))); node.box.setAttribute("aria-label", L("Start", "Başlat")) }
  for (const app of state.apps) {
    const node = add(app.key, () => {})
    if (node.icon !== app.icon) { node.icon = app.icon; node.box.replaceChildren(app.icon ? make("img", { src: app.icon, alt: "", draggable: "false" }) : app.name.slice(0, 1).toUpperCase()); node.box.classList.toggle("blank", !app.icon) }
    node.box.setAttribute("aria-label", app.name)
    const count = Math.min(3, app.windows.length)
    if (node.lights.childElementCount !== count) node.lights.replaceChildren(...Array.from({ length: count }, () => make("i")))
    node.lights.classList.toggle("front", app.front)
  }
  if (!nodes.has("line")) { const box = make("div", { class: "line" }); $("apps").append(box); nodes.set("line", { box }) }
  nodes.set("pill", { box: $("pill") }); nodes.set("clock", { box: $("clock") })
  $("pill").style.display = settings.island ? "" : "none"; $("clock").style.display = settings.clock ? "" : "none"
  for (const node of document.querySelectorAll(".app")) { node.style.width = node.style.height = settings.icon + "px"; node.style.fontSize = settings.icon * .5 + "px" }
  fill(); arrange(); draw(); hits()
}

let pillWidth = 60, clockWidth = 50
function fill() {
  const parts = settings.limits ? state.lefts.map(left => [left.tool, Panel.least(left)]).filter(([, value]) => value != null).slice(0, 3) : []
  const total = state.snapshot.rows.reduce((sum, row) => sum + row.today.input + row.today.output, 0)
  const title = tool => state.snapshot.rows.find(row => row.tool === tool)?.title ?? tool
  $("pill").replaceChildren(...(parts.length ? parts.map(([tool, value]) => make("span", { class: Panel.tint(value), title: title(tool) }, state.marks[tool] ? make("img", { src: state.marks[tool], alt: title(tool) }) : make("em", {}, title(tool)), percent(value)))
    : [make("span", {}, total ? short(total) : "Kavra")]))
  $("pill").setAttribute("aria-label", L("Kavra: work, tokens and limits", "Kavra: işler, token'lar ve limitler"))
  const now = new Date(), locale = turkish ? "tr" : "en"
  $("clock").children[0].textContent = now.toLocaleTimeString(locale, { hour: L("numeric", "2-digit"), minute: "2-digit" })
  $("clock").children[1].textContent = now.toLocaleDateString(locale, { weekday: "short", day: "numeric", month: "short" })
  const measure = node => { const old = node.style.width; node.style.width = "auto"; const width = Math.ceil(node.getBoundingClientRect().width); node.style.width = old; return width }
  pillWidth = Math.max(54, measure($("pill")) + 24); clockWidth = measure($("clock")) + 6
}

function dress() {
  const auto = matchMedia("(prefers-color-scheme: light)").matches ? "day" : "night"
  document.body.dataset.look = settings.look === "auto" ? auto : settings.look
  const [r, g, b] = [1, 3, 5].map(at => parseInt(settings.tint.slice(at, at + 2), 16))
  document.body.dataset.ink = settings.look === "custom" && r * .3 + g * .59 + b * .11 > 150 ? "dark" : ""
  for (const [name, value] of [["--solid", settings.solid], ["--tint", settings.tint], ["--round", settings.round + "px"]]) document.body.style.setProperty(name, value)
}

// ---- the parts of the window that take the mouse; everything else lets it through
let sent = ""
function hits() {
  const floor = innerHeight, areas = [], tall = grow.goal ? Math.max(rest.tall, magnified() + 11) : rest.tall
  if (!down.goal) areas.push([rest.left + spread(0) - 6, floor - edge - tall - 4, spread(rest.width) - spread(0) + 12, tall + edge + 4])
  if (island.opened && place.panel) areas.push(place.panel)
  if (!menu.closed) { const box = $("menu").getBoundingClientRect(); areas.push([box.x, box.y, box.width, box.height + 16]) }
  if (held?.moving) areas.push([0, 0, innerWidth, innerHeight])
  const next = JSON.stringify(areas.map(area => area.map(Math.round)))
  if (next !== sent) { sent = next; invoke("hits", { areas: JSON.parse(next) }) }
}

// ---- hiding
let near = false, covered = false, full = false, gone = null
function decide() {
  const wanted = full || settings.hide === "always" || settings.hide === "covered" && covered
  const hide = wanted && !near && mouse == null && !island.opened && menu.closed && !held && (full || !settings.welcome)
  clearTimeout(gone)
  if (hide === !!down.goal) return
  if (hide) gone = setTimeout(() => { down.goal = 1; wake(); hits() }, 450)
  else { down.goal = 0; wake(); hits() }
}

// ---- mouse
function away() { mouse != null && (grow.goal = 0); mouse = held ? mouse : null; near = false; call(null); wake(); hits(); decide() }
addEventListener("pointermove", event => {
  if (held) return drag(event)
  const inside = event.clientY > innerHeight - edge - Math.max(rest.tall, grow.value * magnified() + 11) - 4 && event.clientX > rest.left + spread(0) - 6 && event.clientX < rest.left + spread(rest.width) + 6
  if (!inside || island.opened) { if (grow.goal) { grow.goal = 0; call(null); wake(); hits() } return }
  mouse = event.clientX - rest.left
  const under = rest.items.find(item => item.kind === "app" && event.clientX >= item.x - settings.gap / 2 && event.clientX <= item.x + item.wide + settings.gap / 2)
  if (!grow.goal && settings.grow > 1) { grow.goal = 1; hits() }
  call(under?.key ?? null); decide(); wake()
})
document.addEventListener("pointerleave", away)
addEventListener("pointerdown", event => {
  const key = event.target.closest(".app")?.dataset.key
  if (!event.target.closest("#menu")) menu.close()
  if (!event.target.closest("#panel, #pill")) island.open(false)
  if (event.button === 0 && key && key !== "start") held = { key, startX: event.clientX, startY: event.clientY, moving: false }
})
function drag(event) {
  held.x = event.clientX; held.y = event.clientY
  if (!held.moving) {
    if (Math.hypot(event.clientX - held.startX, event.clientY - held.startY) < 7) return
    held.moving = true; grow.goal = 0; hits()
  }
  held.out = innerHeight - event.clientY > rest.tall + 110
  const item = rest.items.find(item => item.key === held.key), over = rest.items.find(other => other.kind === "app" && other.key !== "start" && other !== item && Math.abs(event.clientX - rest.left - (other.from + other.to) / 2) < settings.icon / 2)
  if (over) { const list = state.apps, from = list.findIndex(app => app.key === held.key), to = list.findIndex(app => app.key === over.key); list.splice(to, 0, ...list.splice(from, 1)); arrange() }
  nodes.get(held.key).box.style.opacity = held.out ? .45 : 1
  wake()
}
addEventListener("pointerup", event => {
  const was = held; held = null
  if (was?.moving) {
    nodes.get(was.key).box.style.opacity = 1
    if (was.out) invoke("pin", { key: was.key, on: false }); else invoke("order", { keys: state.apps.map(app => app.key) })
    mouse = null; draw(); hits(); decide(); return
  }
  const key = event.target.closest(".app")?.dataset.key, app = state.apps.find(app => app.key === key)
  if (event.button === 0 && key === "start") invoke("press", { what: "start" })
  if (app && event.button === 0 && was?.key === key) press(app)
  if (app && event.button === 1) launch(app)
})
addEventListener("contextmenu", event => {
  event.preventDefault()
  const key = event.target.closest(".app")?.dataset.key, app = state.apps.find(app => app.key === key)
  if (app) menu.app(app); else if (event.target.closest("#panel, #menu")) return; else menu.bar(event.target.closest("#clock") && settings.clock ? "clock" : key === "start" ? "start" : rest.items.at(-1).key)
})
$("pill").onclick = () => { grow.goal = 0; island.open(!island.opened) }
$("clock").onclick = () => invoke("press", { what: "news" })

// ---- news from the Rust side
listen("settings", event => { const old = settings; settings = event.payload; dress(); render(); if (island.opened && old.welcome && !settings.welcome) island.open(false); decide() })
listen("apps", event => { if (held?.moving) return; state.apps = event.payload; render() })
listen("facts", event => { Object.assign(state, event.payload); render(); if (island.opened && !Panel.note) Panel.render() })
listen("media", event => { state.media = event.payload; if (island.opened) Panel.render() })
listen("covered", event => { covered = event.payload; decide() })
listen("full", event => { full = event.payload; if (full) { island.open(false); menu.close(); down.goal = 1; wake(); hits() } decide() })
listen("near", event => { near = event.payload; decide() })
listen("away", () => { if (!held) away() })
listen("elsewhere", () => { menu.close(); if (!settings.welcome) island.open(false); decide() })
matchMedia("(prefers-color-scheme: light)").addEventListener("change", dress)
addEventListener("resize", () => { arrange(); draw(); hits() })
setInterval(() => { const old = pillWidth + clockWidth; fill(); if (old !== pillWidth + clockWidth) { arrange(); draw(); hits() } }, 5000)

invoke("begin").then(first => {
  settings = first.settings; Object.assign(state, first.state); dress(); render()
  if (settings.welcome) setTimeout(() => island.open(true), 700)
  decide()
})
