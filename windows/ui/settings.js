let settings = {}, version = "", tab = "features", found = null
let pending = null
let draft = { bug: false, text: "", contact: "", log: false, sent: "" }
let claude = false, phone = null, code = null, trouble = ""
function save(change) {
  Object.assign(settings, change)
  if (pending) return Object.assign(pending, change)
  pending = { ...change }
  setTimeout(() => { invoke("save", { change: pending }); pending = null }, 30)
}
const tabs = { features: L("Features", "Özellikler"), look: L("Appearance", "Görünüm"), act: L("Behaviour", "Davranış"), apps: L("Apps", "Uygulamalar"), search: L("Search", "Arama"), phone: L("Phone", "Telefon"), word: L("Write to us", "Bize yaz"), kavra: "Kavra" }

const row = (title, control, note) => make("div", { class: "row" }, make("strong", {}, title), control, note && make("small", {}, note))
function slide(title, name, low, high, step, show, note) {
  const out = make("output", {}, show(settings[name]))
  const input = make("input", { type: "range", min: low, max: high, step, value: settings[name], "aria-label": title })
  const paint = () => input.style.setProperty("--at", (input.value - low) / (high - low) * 100 + "%")
  input.oninput = () => { paint(); out.textContent = show(+input.value); save({ [name]: +input.value }) }
  paint(); return row(title, make("div", { class: "slide" }, input, out), note)
}
function flip(title, name, note) {
  const input = make("input", { type: "checkbox", "aria-label": title }); input.checked = settings[name]
  input.onchange = () => save({ [name]: input.checked }); return row(title, input, note)
}
function pick(title, name, options, note) {
  const box = make("div", { class: "pick" }, ...Object.entries(options).map(([value, text]) => make("button", { "aria-pressed": settings[name] === value, onclick: () => { save({ [name]: value }); render() } }, text)))
  return row(title, box, note)
}

// What only the Kavra bar has.
const bar = () => [
    pick(L("Hide the bar", "Barı gizle"), "hide", { never: L("Never", "Hiç"), covered: L("Under windows", "Pencere altında"), always: L("Always", "Her zaman") }, L("A hidden bar comes back when the mouse touches the bottom of the screen. If it never hides, windows leave room for it.", "Gizli bar, fareyi ekranın en altına değdirince gelir. Hiç gizlenmezse pencereler ona yer bırakır.")),
    flip(L("Start button", "Başlat düğmesi"), "start"), flip(L("Clock", "Saat"), "clock"), flip(L("Network, sound and battery", "İnternet, ses ve pil"), "tray", L("A click opens Kavra's own panel for the sound or the Wi-Fi. The battery is only there on a laptop.", "Tıklayınca Kavra'nın ses ya da Wi-Fi paneli açılır. Pil sadece laptopta görünür.")), flip(L("Line that shows the desktop", "Masaüstünü gösteren çizgi"), "desk", L("At the right end of the bar. A second click brings the windows back.", "Barın en sağında. İkinci tıklama pencereleri geri getirir.")), flip(L("Names above the icons", "İkonların üstünde ad"), "names"),
]

function door() {
  const input = make("input", { type: "checkbox", "aria-label": L("Answer Claude Code from the island", "Claude Code'a adadan cevap ver") }), note = make("small", {}, L("When it asks for permission or has a question, the answer is one click away. The terminal still asks too. This adds one line to Claude Code's settings, and turning it off takes it out.", "İzin isteyince ya da soru sorunca cevabı adadan verirsin. Terminal de sormaya devam eder. Claude Code'un ayarına bir satır ekler, kapatınca o satırı siler."))
  input.checked = settings.door
  input.onchange = async () => { if (!await invoke("door", { on: input.checked })) { input.checked = !input.checked; note.textContent = L("Claude Code's settings file could not be changed. Is it broken or open elsewhere?", "Claude Code'un ayar dosyası değiştirilemedi. Bozuk ya da başka yerde açık olabilir mi?") } else settings.door = input.checked }
  return make("div", { class: "row" }, make("strong", {}, L("Answer Claude Code from the island", "Claude Code'a adadan cevap ver")), input, note)
}
// The list of prices, with a symbol from finance.yahoo.com for each.
let assets = null
function prices() {
  const box = make("div", { class: "assets" }), keep = () => invoke("save_assets", { list: assets.filter(asset => asset.symbol.trim()) })
  const show = () => box.replaceChildren(...(assets ?? []).map(asset => {
    const field = (name, hint) => { const input = make("input", { type: "text", value: asset[name], placeholder: hint, "aria-label": hint, spellcheck: "false" }); input.onchange = () => { asset[name] = input.value.trim(); keep() }; return input }
    return make("div", {}, field("name", L("Name", "Ad")), field("symbol", L("Symbol, such as THYAO.IS", "Kod, mesela THYAO.IS")), make("button", { class: "soft", onclick: () => { assets = assets.filter(one => one !== asset); keep(); show() } }, L("Remove", "Çıkar")))
  }), assets?.length < 8 ? make("button", { class: "soft", onclick: () => { assets.push({ name: "", symbol: "" }); show(); box.querySelectorAll("div:last-of-type input")[0]?.focus() } }, L("Add a price", "Fiyat ekle")) : "")
  if (assets) show(); else invoke("assets").then(all => { assets = all; show() })
  return make("details", { class: "row" }, make("summary", {}, L("Change the list", "Listeyi değiştir")), box)
}
// The page is made anew in the other language, and stays where it was.
const tongue = () => row(L("Language", "Dil"), make("div", { class: "pick" }, ...Object.entries({ auto: L("As in Windows", "Windows gibi"), en: "English", tr: "Türkçe" }).map(([value, text]) => make("button", { "aria-pressed": settings.language === value, onclick: async () => {
  const other = await invoke("tongue", { language: value }); location.search = `?lang=${other ? "tr" : "en"}&tab=${tab}`
} }, text))), L("Only for this computer. In Telegram, /language changes the bot's.", "Sadece bu bilgisayar için. Telegram'da botun dilini /dil ile değiştirirsin."))
const link = (title, text, act, note) => row(title, make("button", { class: "soft", onclick: act }, text), note)

const pages = {
  features: () => [make("h1", {}, tabs.features), make("p", {}, L("Turn on what you want and off what you do not. The same switches are on the island: right-click it.", "İstediğini aç, istemediğini kapat. Aynı düğmeler adada da var: üstüne sağ tıkla.")),
    tongue(),
    claude && door(),
    flip(L("Show what is left of my limits", "Kalan limitlerimi göster"), "limits", L("Claude's comes from Claude Code's own usage command, Codex's from its logs. Nothing leaves your computer except that command's own request to Anthropic.", "Claude'unki Claude Code'un kendi kullanım komutundan, Codex'inki kendi kayıtlarından gelir. O komutun Anthropic'e sorusu dışında bilgisayarından bir şey çıkmaz.")),
    flip(L("Tell me when a job is done", "İş bitince haber ver"), "done", L("The island says which project is done.", "Hangi projenin bittiği adada yazar.")),
    flip(L("Snow around New Year", "Yılbaşında kar yağsın"), "season", L("From 15 December to 3 January, now and then and when the mouse comes to the bar.", "15 Aralık ile 3 Ocak arasında, ara ara ve fare bara gelince.")),
    flip(L("Show music", "Müziği göster"), "music", L("The song and its buttons, in the open island.", "Çalan şarkı ve düğmeleri, ada açılınca görünür.")),
    flip(L("Show prices", "Piyasayı göster"), "market", L("Exchange rates, gold and stocks from Yahoo Finance, while the island is open.", "Döviz, altın ve borsa, ada açıkken Yahoo Finance'ten gelir.")),
    prices(),
    tabs.phone && link(L("Phone", "Telefon"), phone?.connected ? L("Connected", "Bağlı") : L("Connect", "Bağla"), () => { tab = "phone"; render() }, L("News, limits and your week in Telegram.", "Haberler, limitler ve karnen Telegram'da.")),
    flip(L("Tell me about new versions", "Yeni sürüm çıkınca haber ver"), "updates"),
    flip(L("Open when Windows starts", "Windows açılınca başlat"), "autostart"),
    link(L("Tour", "Tur"), L("Show me around", "Tekrar göster"), () => save({ tour: 1, welcome: false }))],
  look() {
    const looks = { night: [L("Night", "Gece"), "#11141c"], day: [L("Day", "Gündüz"), "#f4f6fa"], dusk: [L("Dusk", "Alacakaranlık"), "linear-gradient(180deg,#1d2444,#4a3a55 70%,#a9694a)"], auto: [L("Follow Windows", "Windows gibi"), "linear-gradient(90deg,#11141c 50%,#f4f6fa 50%)"], custom: [L("Your colour", "Kendi rengin"), settings.tint] }
    const picker = make("input", { type: "color", value: settings.tint, "aria-label": L("Your colour", "Kendi rengin") }); picker.oninput = () => save({ tint: picker.value, look: "custom" }); picker.onchange = render
    if (!settings.taskbar) return [make("h1", {}, tabs.look), make("p", {}, L("These belong to the Kavra bar. Your Windows taskbar looks as Windows draws it.", "Bunlar Kavra barı için. Windows çubuğunu Windows nasıl çiziyorsa öyle durur.")),
      row(L("Kavra bar", "Kavra barı"), make("button", { class: "soft", onclick: () => { save({ taskbar: true, welcome: false }); render() } }, L("Use it", "Kullan")))]
    return [make("h1", {}, tabs.look), make("p", {}, L("Every change shows on the bar at once.", "Her değişiklik anında barda görünür.")),
      make("div", { class: "row" }, make("strong", {}, L("Colour", "Renk")), settings.look === "custom" ? picker : null,
        make("div", { class: "looks" }, ...Object.entries(looks).map(([key, [name, back]]) => { const node = make("button", { "aria-pressed": settings.look === key, onclick: () => { save({ look: key }); render() } }, make("i"), name); node.style.setProperty("--back", back); return node }))),
      slide(L("Icon size", "İkon boyu"), "icon", 24, 64, 1, value => value + " px"),
      slide(L("Growth under the mouse", "Üstüne gelince büyüme"), "grow", 1, 2.4, .05, value => value === 1 ? L("off", "kapalı") : "×" + value.toFixed(2).replace(".", L(".", ","))),
      slide(L("Space between icons", "İkon arası boşluk"), "gap", 2, 20, 1, value => value + " px"),
      slide(L("Corners", "Köşe yuvarlaklığı"), "round", 0, 36, 1, value => value + " px"),
      slide(L("Solidity", "Doluluk"), "solid", .15, 1, .01, value => percent(Math.round(value * 100)), L("Lower lets more of the wallpaper through.", "Düşürdükçe arkadaki duvar kağıdı daha çok görünür."))]
  },
  act: () => [make("h1", {}, tabs.act), make("p", {}, L("How Kavra stands at the bottom of your screen.", "Kavra ekranın altında nasıl dursun.")),
    row(L("Mode", "Mod"), make("div", { class: "pick" }, ...[[false, L("Windows taskbar", "Windows çubuğu")], [true, L("Kavra bar", "Kavra barı")]].map(([value, text]) => make("button", { "aria-pressed": settings.taskbar === value, onclick: () => { save({ taskbar: value, welcome: false }); render() } }, text))),
      settings.taskbar ? L("Kavra is your only bar. The Windows taskbar comes back when you close Kavra.", "Tek barın Kavra. Kapatınca Windows çubuğu geri gelir.") : L("Your taskbar stays as it is, and Kavra is a small island beside the clock.", "Çubuğun olduğu gibi kalır, Kavra saatin yanında küçük bir ada olur.")),
    ...(settings.taskbar ? bar() : [])],
  apps() {
    const list = make("div"), search = make("input", { type: "search", placeholder: L("Search your apps", "Uygulamalarında ara") })
    const show = () => {
      const word = search.value.toLocaleLowerCase()
      const rows = (found ?? []).filter(app => app.name.toLocaleLowerCase().includes(word)).sort((a, b) => b.pinned - a.pinned || a.name.localeCompare(b.name)).slice(0, 60)
      list.replaceChildren(...(found ? rows.length ? rows.map(app => {
        const icon = app.icon ? make("img", { src: app.icon, alt: "" }) : make("u", {}, app.name.slice(0, 1).toUpperCase())
        if (!app.icon && !app.asked) { app.asked = true; invoke("icon", { key: app.key }).then(url => { if (url) { app.icon = url; icon.replaceWith(make("img", { src: url, alt: "" })) } }) }
        return make("div", { class: "app" }, icon, make("b", {}, app.name), make("button", { class: "soft", onclick: async () => { app.pinned = !app.pinned; await invoke("pin", { key: app.key, on: app.pinned, name: app.name }); show() } }, app.pinned ? L("Remove", "Çıkar") : L("Add", "Ekle")))
      }) : [make("p", {}, L("No app has this name.", "Bu adda uygulama yok."))] : [make("p", {}, L("Looking for your apps…", "Uygulamaların aranıyor…"))]))
    }
    search.oninput = show; if (!found) invoke("all_apps").then(all => { found = all; show() }); show()
    return [make("h1", {}, tabs.apps), make("p", {}, L("Pick what stays on the bar. To change the order, drag the icons on the bar.", "Barda hangileri dursun, seç. Sırayı değiştirmek için barda sürükle.")), search, list]
  },
  search: () => [make("h1", {}, tabs.search), make("p", {}, L("Kavra's own Start. Type a few letters and press Enter: an app, a project, a file, a Windows setting, a sum or a web search.", "Kavra'nın kendi Başlat'ı. Birkaç harf yaz, Enter'a bas: uygulama, proje, dosya, Windows ayarı, hesap ya da internet araması.")),
    flip(L("Use Kavra's search", "Kavra'nın aramasını kullan"), "launcher", L("The start button on the Kavra bar opens it. Turned off, the button opens the Windows menu.", "Kavra barındaki başlat düğmesi bunu açar. Kapatırsan düğme Windows'un menüsünü açar.")),
    flip(L("The Windows key opens it too", "Windows tuşu da bunu açsın"), "winkey", L("With the Kavra bar, the key alone or with S opens this search instead of the one of Windows. Other shortcuts, such as Windows and D, stay as they are.", "Kavra barı açıkken tuş tek başına ya da S ile Windows'un araması yerine bunu açar. Windows ve D gibi öbür kısayollar aynı kalır.")),
    pick(L("Search the web with", "İnternette ara"), "engine", { google: "Google", duck: "DuckDuckGo", yandex: "Yandex", bing: "Bing" }),
    flip(L("Find my projects", "Projelerimi bul"), "find_projects", L("The folders you last used with an AI tool.", "Yapay zeka araçlarıyla en son çalıştığın klasörler.")),
    flip(L("Find my files", "Dosyalarımı bul"), "find_files", L("By name, in Desktop, Documents and Downloads. The names stay in Kavra's memory and go nowhere.", "Masaüstü, Belgeler ve İndirilenler'de ada göre. İsimler Kavra'nın belleğinde kalır, hiçbir yere gitmez."))],
  phone() {
    const button = (text, act, strong) => make("button", { class: strong ? "strong" : "soft", onclick: act }, text)
    if (phone?.connected) {
      const input = make("input", { type: "checkbox", "aria-label": L("Jobs and the screen", "İş verme ve ekran") }); input.checked = phone.full
      input.onchange = async () => { await invoke("phone_allow", { on: input.checked }); look() }
      return [make("h1", {}, L("Your phone is connected", "Telefonun bağlı")), make("p", {}, L("Write to the bot in Telegram, or press its buttons. It only answers about your own computers.", "Telegram'da bota yaz ya da düğmelerine bas. Sana sadece kendi bilgisayarlarını anlatır.")),
        row(L("Person", "Bağlı kişi"), make("span", {}, phone.person)), row("Bot", button("@" + phone.bot, () => invoke("telegram", { link: "https://t.me/" + phone.bot }))),
        row(L("Jobs and the screen", "İş verme ve ekran"), input, L("Off, it gets news when a job is done, limits, your week, music and the lock. On, you can give Claude Code jobs and see the screen. Each command asks on the phone first. Whoever runs the shared bot could in theory do the same, so turn it on only if you trust them.", "Kapalıyken iş bitince haber alır, limitlere, karneye ve müziğe bakar, bilgisayarı kilitler. Açıkken Claude Code'a iş verebilir, ekranı görebilirsin. Her komut önce telefonda sorulur. Ortak botu işleten kişi de teoride aynısını yapabilir, güveniyorsan aç.")),
        row(L("Disconnect", "Bağlantıyı kaldır"), button(L("Disconnect", "Kaldır"), async () => { await invoke("phone_forget"); look() }))]
    }
    if (code) {
      const picture = document.createElementNS("http://www.w3.org/2000/svg", "svg"), dots = document.createElementNS("http://www.w3.org/2000/svg", "path")
      picture.setAttribute("viewBox", `-3 -3 ${code.size + 6} ${code.size + 6}`); picture.setAttribute("class", "code"); picture.setAttribute("role", "img"); picture.setAttribute("aria-label", L("The code for your phone", "Telefonun için kod")); dots.setAttribute("d", code.path); picture.append(dots)
      return [make("h1", {}, L("Scan this with your phone", "Bunu telefonunla okut")), make("p", {}, L("Point the camera at it, open Telegram and press Start. This page changes by itself when it worked. The code works for 10 minutes.", "Kamerayı koda tut, Telegram'ı aç, Başlat'a bas. Olunca bu sayfa kendiliğinden değişir. Kod 10 dakika geçerli.")),
        picture, make("div", { class: "row" }, button(L("Open Telegram on this computer", "Bu bilgisayarda Telegram'ı aç"), () => invoke("telegram", { link: code.link })), button(L("Cancel", "Vazgeç"), async () => { code = null; await invoke("phone_forget"); look() }))]
    }
    return [make("h1", {}, L("Take Kavra with you", "Kavra'yı telefonuna al")), make("p", {}, L("Kavra's Telegram bot tells you when a job is done and when a limit runs low.", "Kavra'nın Telegram botu iş bitince ve limit azalınca sana yazar.")),
      make("ol", {}, make("li", {}, L("Press Connect. A code comes.", "Bağla'ya bas, bir kod çıkar.")), make("li", {}, L("Scan it with your phone's camera.", "Telefonunun kamerasıyla okut.")), make("li", {}, L("Press Start in Telegram. That is all.", "Telegram'da Başlat'a bas. Bu kadar."))),
      make("div", { class: "row" }, button(L("Connect", "Bağla"), async event => {
        event.target.disabled = true; code = await invoke("phone_connect"); trouble = code ? "" : L("The bot's server did not answer. This network may block it.", "Botun sunucusu cevap vermedi. Bu ağ engelliyor olabilir."); render()
      }, true)), trouble && make("p", { class: "trouble" }, trouble),
      make("p", {}, L("The bot is shared, but everybody only reaches their own computer. Messages pass through a small server that does not keep them. Whoever runs it could in theory read them, so the screen stays closed until you open it.", "Bot ortak ama herkes yalnız kendi bilgisayarına ulaşır. Mesajlar, onları saklamayan küçük bir sunucudan geçer. Sunucuyu işleten kişi teoride okuyabilir, bu yüzden ekran sen açana kadar kapalı kalır."))].filter(Boolean)
  },
  word() {
    const field = (tag, more) => make(tag, { ...more, class: "write" })
    const text = field("textarea", { rows: 6, maxlength: 2000, placeholder: draft.bug ? L("What happened, and what did you do before?", "Ne oldu, öncesinde ne yapmıştın?") : L("What would make Kavra better?", "Kavra'da ne olsa güzel olur?"), "aria-label": L("Your message", "Mesajın") }); text.value = draft.text; text.oninput = () => { draft.text = text.value; send.disabled = draft.text.trim().length < 3 }
    const contact = field("input", { type: "text", maxlength: 100, placeholder: L("Telegram name or mail, if you want an answer", "Cevap istersen Telegram adın ya da e-postan"), "aria-label": L("How to answer you", "Sana nasıl ulaşayım") }); contact.value = draft.contact; contact.oninput = () => draft.contact = contact.value
    const shown = make("pre", { class: "log", hidden: "" }), log = make("input", { type: "checkbox", "aria-label": L("Add the end of the log", "Kayıtların sonunu ekle") }); log.checked = draft.log
    const peek = async () => { shown.hidden = !log.checked; if (log.checked) shown.textContent = await invoke("log") || L("The log is empty.", "Kayıt boş.") }; log.onchange = () => { draft.log = log.checked; peek() }; if (draft.bug) peek()
    const note = make("small", {}, draft.sent), send = make("button", { class: "strong", onclick: async () => {
      send.disabled = true; note.textContent = L("Sending…", "Gönderiyorum…")
      const done = await invoke("word", { bug: draft.bug, text: draft.text, contact: draft.contact, log: draft.bug && draft.log })
      if (done) { draft = { ...draft, text: "", sent: L("Thank you, it has arrived.", "Teşekkürler, ulaştı.") }; render(); draft.sent = "" } else { note.textContent = L("That did not go through. Is there internet?", "Gönderemedim. İnternet var mı?"); send.disabled = false }
    } }, L("Send", "Gönder")); send.disabled = draft.text.trim().length < 3
    const kinds = make("div", { class: "pick" }, ...[[false, L("An idea", "Öneri")], [true, L("A bug", "Hata")]].map(([bug, name]) => make("button", { "aria-pressed": draft.bug === bug, onclick: () => { draft.bug = bug; render() } }, name)))
    return [make("h1", {}, tabs.word), make("p", {}, L("It goes straight to the person who builds Kavra, with your Kavra version and that it is Windows. Nothing else goes along.", "Doğrudan Kavra'yı geliştirene gider. Yanında sadece Kavra sürümün ve Windows olduğu gider.")), kinds, text, contact,
      draft.bug && row(L("Add the end of the log", "Kayıtların sonunu ekle"), log, L("It helps to find the bug. Your name and folder are taken out. This is what would go along:", "Hatayı bulmaya yarar. Adın ve klasörün çıkarılır. Gidecek olan bu:")), draft.bug && shown, make("div", { class: "send" }, send, note)]
  },
  kavra: () => [make("h1", {}, "Kavra"), make("p", {}, L("The black island in the bar. Click it to see your latest work, tokens and what is left of your limits.", "Bardaki siyah ada. Tıklayınca son işlerin, token'ların ve kalan limitlerin açılır.")),
    flip(L("Show the island", "Adayı göster"), "island"),
    flip(L("Count me in", "Kullananlar arasında say"), "count", L("Once a day Kavra tells its server that one more computer uses it, with the version and that it is Windows. No name, no number, nothing about you.", "Kavra günde bir kez sunucusuna bir bilgisayarın daha onu kullandığını söyler. Sürüm ve Windows olduğu gider. Ad, numara ya da seninle ilgili bir şey gitmez.")),
    row(L("Version", "Sürüm") + " " + version, make("button", { class: "soft", onclick: async event => {
      const button = event.target; button.disabled = true; button.textContent = L("Looking…", "Bakılıyor…")
      button.textContent = { newer: L("There is a new one, see the island", "Yenisi var, adaya bak"), current: L("Up to date", "Güncel") }[await invoke("look")] ?? L("GitHub did not answer", "GitHub cevap vermedi"); button.disabled = false
    } }, L("Look for a new one", "Yenisi var mı, bak"))),
    row(L("Kavra on GitHub", "GitHub'da Kavra"), make("button", { class: "soft", onclick: () => invoke("site") }, L("Open", "Aç"))),
    row(L("Quit Kavra", "Kavra'yı kapat"), make("button", { class: "soft", onclick: () => invoke("quit") }, L("Quit", "Kapat")))],
}

function render() {
  $("tabs").replaceChildren(...Object.entries(tabs).map(([key, name]) => make("button", { role: "tab", "aria-selected": key === tab, onclick: () => { tab = key; render(); $("page").scrollTop = 0 } }, name)))
  $("page").replaceChildren(...pages[tab]().filter(Boolean))
}
async function look() {
  const now = await invoke("phone_now"), changed = JSON.stringify(now) !== JSON.stringify(phone)
  phone = now; if (phone?.connected || !phone) { if (code && (phone?.connected || changed)) code = null }
  if (changed && (tab === "phone" || tab === "features")) render()
}
setInterval(() => { if (tab === "phone" && document.visibilityState === "visible") look() }, 1500)
listen("settings", event => { const other = JSON.stringify(event.payload) !== JSON.stringify(settings); if (other && !document.activeElement?.matches("input[type=range], input[type=color]")) { settings = event.payload; render() } })
invoke("begin").then(first => { settings = first.settings; version = first.version; claude = first.claude; if (!first.phone) { delete tabs.phone; delete tabs.word } { const wanted = asked.get("tab") ?? first.tab; if (tabs[wanted]) tab = wanted } look(); render() })
