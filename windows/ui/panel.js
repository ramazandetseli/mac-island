const Panel = {
  width: 610, height: 376,
  ago(at) {
    const minutes = Math.max(0, Math.round((Date.now() / 1000 - at) / 60))
    if (minutes < 1) return L("now", "şimdi")
    if (minutes < 60) return L(`${minutes} min ago`, `${minutes} dk önce`)
    if (minutes < 1440) return L(`${Math.floor(minutes / 60)} h ago`, `${Math.floor(minutes / 60)} sa önce`)
    return L(minutes < 2880 ? "yesterday" : `${Math.floor(minutes / 1440)} days ago`, `${Math.floor(minutes / 1440)} gün önce`)
  },
  least(left) {
    const now = Date.now() / 1000
    const all = [left?.five, left?.week].filter(Boolean).map(window => window.renews && window.renews < now ? 100 : window.left)
    return all.length ? Math.min(...all) : null
  },
  tint: value => value <= 10 ? "out" : value <= 25 ? "low" : "",
  detail(left) {
    const part = (title, window) => window && `${title} ${percent(window.left)}` + (window.renews ? L(", renews ", ", yenilenme ") + new Intl.DateTimeFormat(turkish ? "tr" : "en", window.renews - Date.now() / 1000 > 72000 ? { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" } : { hour: "2-digit", minute: "2-digit" }).format(window.renews * 1000) : "")
    return [part(L("5 hours:", "5 saat:"), left.five), part(L("Week:", "Hafta:"), left.week)].filter(Boolean).join("\n")
  },
  folder: path => path.split(/[\\/]/).filter(Boolean).pop() ?? "",

  hello() {
    return make("div", { class: "hello" },
      make("h2", {}, L("This is Kavra Bar", "Kavra Bar'a hoş geldin")),
      make("p", {}, L("Your pinned apps are already here. Right-click one to pin or remove it, drag to change the order, and drop a program on the bar to add it.",
        "Sabitlediğin uygulamalar geldi bile. Sabitlemek ya da çıkarmak için sağ tıkla, sırasını değiştirmek için sürükle, yeni bir program eklemek için barın üstüne bırak.")),
      make("p", {}, L("This is your only bar now. The Windows taskbar comes back when you close Kavra, and right-clicking the clock brings it up for 15 seconds, for example for the icons beside the clock.",
        "Artık altta tek bar bu. Windows'un çubuğu Kavra'yı kapatınca geri gelir. Saatin yanındaki simgeler lazım olursa saate sağ tıkla, 15 saniyeliğine çağır.")),
      make("div", {},
        make("button", { class: "main strong", onclick: () => save({ welcome: false }) }, L("Good", "Tamam")),
        make("button", { class: "main", onclick: () => save({ taskbar: false, welcome: false }) }, L("Keep the Windows taskbar too", "Windows çubuğu da kalsın"))))
  },

  render() {
    const box = $("panel")
    if (settings.welcome) { Panel.height = 262; return box.replaceChildren(Panel.hello()) }
    const { snapshot, lefts, media } = state, latest = snapshot.sessions[0]
    Panel.height = 118 + Math.max(170, 25 + snapshot.sessions.length * 45, 131 + snapshot.rows.length * 23)
    const total = snapshot.rows.reduce((sum, row) => sum + row.today.input + row.today.output, 0)
    const works = snapshot.sessions.map(work => make(work.cwd ? "button" : "div", { class: "work", onclick: work.cwd ? () => invoke("open_folder", { path: work.cwd }) : undefined, title: work.cwd || undefined },
      make("b", {}, work.prompt.split("\n")[0]),
      make("span", {}, [snapshot.rows.find(row => row.tool === work.tool)?.title ?? work.tool, Panel.folder(work.cwd), Panel.ago(work.at), work.file].filter(Boolean).join(", "))))
    const rows = snapshot.rows.map(row => {
      const today = row.today.input + row.today.output, left = lefts.find(left => left.tool === row.tool), least = Panel.least(left)
      return make("tr", { title: left ? Panel.detail(left) : undefined },
        make("td", { class: row.week ? "" : "quiet" }, row.title), make("td", { class: today ? "" : "quiet" }, today ? short(today) : "–"),
        make("td", {}, row.week ? short(row.week) : "–"), make("td", { class: least == null ? "quiet" : Panel.tint(least) }, least == null ? "–" : percent(least)))
    })
    const city = make("canvas", { id: "city", width: 262 * 2, height: 92 * 2 })
    Panel.city(city, snapshot.days)
    const button = (name, title, act, off) => { const node = make("button", { class: "tool", title, "aria-label": title, onclick: act }, sign(name)); if (off) node.style.opacity = .35; return node }
    box.replaceChildren(
      make("header", {}, make("h2", {}, latest ? Panel.folder(latest.cwd) || L("Latest work", "Son işler") : "Kavra"),
        button("share", L("Make a picture of my week", "Haftamın karnesini hazırla"), Panel.share, !snapshot.days.some(Boolean)),
        button("gear", L("Settings", "Ayarlar"), () => { island.open(false); invoke("open_settings") })),
      make("div", {}, make("h3", {}, L("Latest work", "Son işler")), ...(works.length ? works : [make("p", { class: "none" }, L("Start an AI coding tool in any project. Your work shows up here.", "Bir projede yapay zeka aracı başlat. İşin burada görünür."))])),
      make("div", {}, make("table", {}, make("thead", {}, make("tr", {}, ...[L("Tokens", "Token"), L("Today", "Bugün"), L("7 days", "7 gün"), L("Left", "Kalan")].map(text => make("th", {}, text)))), make("tbody", {}, ...rows)), city),
      make("footer", {}, make("p", {}, ...(Panel.note ? [Panel.note] : media ? [make("b", {}, media.title), media.artist ? ` ${media.artist}` : ""] : [L(`${short(total)} tokens today`, `Bugün ${short(total)} token`)])),
        ...(media ? [button("back", L("Previous", "Önceki"), () => invoke("play", { what: "back" })), button(media.playing ? "pause" : "play", L("Play or pause", "Çal, durdur"), () => invoke("play", { what: "toggle" })), button("next", L("Next", "Sıradaki"), () => invoke("play", { what: "next" }))] : [])))
  },

  city(box, days) {
    const ink = box.getContext("2d")
    ink.scale(2, 2)
    if (days.some(Boolean)) {
      const { house, step } = City.draw(ink, days, { left: 0, ground: 74, width: 262, columns: 4, pane: 4, tall: 4, gap: 3, rise: 3, side: 3, most: 36, glow: 0 })
      ink.textAlign = "center"; ink.font = '10px "Segoe UI Variable Text", "Segoe UI", sans-serif'
      for (let day = 0; day < 7; day++) { ink.fillStyle = day === 6 ? "#edf2fa" : "#949eb0"; ink.fillText(Card.days[Card.date(day).getDay()], day * step + house / 2, 88) }
    }
    const light = ink.createLinearGradient(0, 0, 262, 0)
    light.addColorStop(0, "#ffb357"); light.addColorStop(.5, "#edf2fa"); light.addColorStop(1, "#7dbaff")
    ink.globalAlpha = .5; ink.fillStyle = light; ink.fillRect(0, 74, 262, 1)
  },

  async share() {
    if (!state.snapshot.days.some(Boolean)) return
    const icons = {}
    await Promise.all(state.snapshot.rows.filter(row => state.marks[row.tool]).map(async row => { const image = new Image(); image.src = state.marks[row.tool]; await image.decode().catch(() => {}); icons[row.tool] = image }))
    const box = await Card.draw(state.snapshot, icons)
    const saved = await invoke("share", { picture: box.toDataURL("image/png").split(",")[1] }).then(() => true, () => false)
    Panel.say(saved ? L("Your week is on the clipboard and in Pictures.", "Karnen panoda ve Resimler klasöründe.") : L("I could not save the picture.", "Resmi kaydedemedim."))
  },
  say(text) { Panel.note = text; Panel.render(); clearTimeout(Panel.timer); Panel.timer = setTimeout(() => { Panel.note = null; Panel.render() }, 5000) },
}
