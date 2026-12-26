// Everything Kavra can do, in one list. Each computer tells which of these it can do right now, and the bot asks only that.
// Nothing here decides by the kind of computer: "on" is only used to explain what is missing. A new system needs a new word there and nothing else.

export const languages = { en: "English", tr: "Türkçe" }
export const say = (language, english, turkish) => language === "tr" ? turkish : english

const everywhere = ["mac", "windows"], mac = ["mac"], windows = ["windows"]
const recording = ["Allow Kavra under Privacy, Screen Recording on the computer.", "Bilgisayarda Gizlilik, Ekran Kaydı bölümünden Kavra'ya izin ver."]
const access = ["Allow Kavra under Privacy, Accessibility on the computer.", "Bilgisayarda Gizlilik, Erişilebilirlik bölümünden Kavra'ya izin ver."]
const camera = ["Allow Kavra to use the camera in the computer's privacy settings.", "Bilgisayarın gizlilik ayarlarından Kavra'ya kamera izni ver."]
const speech = ["Allow Kavra under Privacy, Speech Recognition on the computer.", "Bilgisayarda Gizlilik, Konuşma Tanıma bölümünden Kavra'ya izin ver."]

/// menu: it has a button under the chat. because: why other systems do not have it. permission: what to allow when that is all that is missing.
export const features = [
  { id: "live_screen_view", name: ["Live screen", "Canlı ekran"], menu: true, on: everywhere, permission: recording },
  { id: "selfie", name: ["Selfie", "Selfie"], menu: true, on: mac, permission: camera },
  { id: "screenshot", name: ["Photo of the screen", "Ekran fotoğrafı"], menu: true, on: everywhere, permission: recording },
  { id: "system_monitoring", name: ["Status", "Durum"], menu: true, on: everywhere },
  { id: "process_management", name: ["Jobs", "İşler"], menu: true, on: everywhere },
  { id: "weekly_report", name: ["My week", "Karnem"], menu: true, on: everywhere },
  { id: "file_management", name: ["Shelf", "Raf"], menu: true, on: everywhere },
  { id: "music_control", name: ["Music", "Müzik"], menu: true, on: everywhere },
  { id: "lock_computer", name: ["Lock", "Kilitle"], menu: true, on: everywhere },
  { id: "remote_control", name: ["Control the live screen", "Canlı ekranı yönetme"], on: everywhere, permission: access },
  { id: "screen_jobs", name: ["Claude uses the screen", "Claude ekranı kullanır"], on: mac, permission: access },
  { id: "voice_message", name: ["Voice messages", "Sesli mesaj"], on: mac, permission: speech },
  { id: "clipboard", name: ["Text to the clipboard", "Panoya yazı"], on: everywhere },
  { id: "file_receive", name: ["Files to the computer", "Bilgisayara dosya"], on: everywhere },
  { id: "lip_reading", name: ["Lip reading", "Dudak okuma"], on: mac, permission: camera },
  { id: "body_taps", name: ["Taps on the case", "Kasaya vuruş"], on: mac, because: ["It needs the motion sensor of a MacBook.", "MacBook'taki hareket sensörü gerekiyor."] },
  { id: "own_bar", name: ["Kavra's own bar", "Kavra'nın barı"], on: windows, because: ["The Mac's Dock cannot be replaced.", "Mac'in Dock'u değiştirilemiyor."] },
  { id: "own_search", name: ["Kavra's own search", "Kavra araması"], on: windows },
]
const states = ["on", "off", "switched_off", "permission", "hardware", "setup", "unsupported"]
const systems = { mac: ["a Mac", "Mac"], windows: ["Windows", "Windows"], linux: ["Linux", "Linux"] }

export const named = (feature, language) => say(language, ...feature.name)
export const find = id => features.find(one => one.id === id)

/// Keeps only what this list knows, so a computer cannot put words of its own into the bot.
export function tidy(raw) {
  if (!Object.hasOwn(systems, raw?.os ?? "") || typeof raw.features !== "object" || !raw.features) return null
  const kept = features.filter(one => states.includes(raw.features[one.id])).map(one => [one.id, raw.features[one.id]])
  return { os: raw.os, version: /^\d+(\.\d+){1,3}$/.test(raw.version ?? "") ? raw.version : "", features: Object.fromEntries(kept) }
}

export const open = (feature, about) => about.features[feature.id] === "on"

/// Why it is locked, in one or two sentences.
export function why(feature, about, computer, language) {
  const name = named(feature, language), state = about.features[feature.id]
  if (state === "off") return say(language,
    `${name} is not allowed for your phone on ${computer}. ${about.os === "mac" ? "Open Phone connection in Kavra's menu there and press Allow everything." : "Open Phone in Kavra's settings there and switch it on."}`,
    `${computer}, telefonuna ${name} için izin vermemiş. ${about.os === "mac" ? "Orada Kavra'nın menüsünden Telefon bağlantısı'nı aç, Her şeye izin ver'e bas." : "Orada Kavra'nın ayarlarından Telefon'u aç, izni ver."}`)
  if (state === "switched_off") return say(language, `${name} is switched off in Kavra on ${computer}.`, `${name}, ${computer} üzerindeki Kavra'da kapalı.`)
  if (state === "permission") return say(language, `${name} waits for a permission on ${computer}. `, `${name} için ${computer} üzerinde izin gerekiyor. `) + (feature.permission ? say(language, ...feature.permission) : "")
  if (state === "hardware") return say(language, `${computer} does not have the hardware for this: ${name}.`, `${computer} bunun için gereken donanıma sahip değil: ${name}.`)
  if (state === "setup") return say(language, `${name} needs Claude Code on ${computer}. Install it there and sign in.`, `${name} için ${computer} üzerinde Claude Code gerekiyor. Orada kurup giriş yap.`)
  if (state === "unsupported" || !feature.on.includes(about.os)) {
    const others = feature.on.filter(system => system !== about.os).map(system => say(language, ...systems[system]))
    return say(language, `${name} is only on ${others.join(" and ")} for now.`, `${name} şimdilik sadece ${others.join(" ve ")} bilgisayarlarda var.`) + (feature.because ? " " + say(language, ...feature.because) : "")
  }
  return say(language, `Kavra on ${computer} is too old for this: ${name}. Update it there.`, `${computer} üzerindeki Kavra bunun için eski: ${name}. Orada güncelle.`)
}

/// The buttons under the chat. A locked one stays where it is and says why when it is pressed.
export function keyboard(about, language) {
  const keys = features.filter(one => one.menu).map(one => ({ text: (open(one, about) ? "" : "🔒 ") + named(one, language) }))
  return { keyboard: Array.from({ length: Math.ceil(keys.length / 2) }, (_, at) => keys.slice(at * 2, at * 2 + 2)), resize_keyboard: true, is_persistent: true }
}

/// Which button a text comes from. The other language counts too, because an old keyboard may still be there.
export function pressed(text) {
  const bare = String(text ?? "").replace(/^🔒\s*/u, "").trim()
  if (/^\/(job|is|iş)(\s|$)/iu.test(bare)) return find("process_management")
  return features.find(one => one.menu && one.name.includes(bare))
}
