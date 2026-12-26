// How many people use Kavra, and what they want to say. Nobody is recognised here: a computer only says "one more today", without any number of its own.
import { DurableObject } from "cloudflare:workers"
import { say } from "./features.js"

const DAY = 86_400_000
const systems = { mac: "Mac", windows: "Windows" }
const plain = (text, size) => String(text ?? "").replace(/[^\P{C}\n]/gu, " ").trim().slice(0, size)
const day = time => new Date(time).toISOString().slice(0, 10)
/// The week as "2026-W52", which begins on Monday.
export const week = time => {
  const date = new Date(time), thursday = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate() + 4 - (date.getUTCDay() || 7)))
  return `${thursday.getUTCFullYear()}-W${String(Math.ceil(((thursday - Date.UTC(thursday.getUTCFullYear(), 0, 1)) / DAY + 1) / 7)).padStart(2, "0")}`
}

export class Board extends DurableObject {
  /// One more computer today, and perhaps also the first time this week or this month.
  async alive(raw, now = Date.now()) {
    if (!raw || !Object.hasOwn(systems, raw.os) || !/^\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(raw.version ?? "")) return false
    const keys = [["d:" + day(now), true], ["w:" + week(now), raw.week], ["m:" + day(now).slice(0, 7), raw.month]].filter(([, on]) => on === true).map(([key]) => key)
    for (const key of keys) {
      const now = await this.ctx.storage.get(key) ?? { all: 0, fresh: 0, os: {}, versions: {} }
      now.all++
      if (raw.first === true) now.fresh++
      now.os[raw.os] = (now.os[raw.os] ?? 0) + 1
      if (now.versions[raw.version] || Object.keys(now.versions).length < 40) now.versions[raw.version] = (now.versions[raw.version] ?? 0) + 1
      await this.ctx.storage.put(key, now)
    }
    for (const [start, most] of [["d:", 62], ["w:", 20], ["m:", 24]]) {
      const old = [...(await this.ctx.storage.list({ prefix: start })).keys()].slice(0, -most)
      if (old.length) await this.ctx.storage.delete(old)
    }
    return true
  }

  async numbers(now = Date.now()) {
    const get = async key => await this.ctx.storage.get(key) ?? { all: 0, fresh: 0, os: {}, versions: {} }
    const month = new Date(now), before = new Date(Date.UTC(month.getUTCFullYear(), month.getUTCMonth() - 1, 1))
    return {
      today: await get("d:" + day(now)), week: await get("w:" + week(now)), lastWeek: await get("w:" + week(now - 7 * DAY)),
      month: await get("m:" + day(now).slice(0, 7)), lastMonth: await get("m:" + day(before).slice(0, 7)),
      days: await Promise.all([6, 5, 4, 3, 2, 1, 0].map(async ago => (await get("d:" + day(now - ago * DAY))).all)),
    }
  }

  async owner() { return await this.ctx.storage.get("owner") ?? null }

  async speech() { return await this.ctx.storage.get("speech") ?? "en" }

  /// The owner has come, and gets what was written before.
  async claim(chat, language) {
    await this.ctx.storage.put("speech", language)
    if (await this.owner() === chat) return []
    await this.ctx.storage.put("owner", chat)
    const waiting = await this.ctx.storage.get("waiting") ?? []
    await this.ctx.storage.delete("waiting")
    return waiting
  }

  /// Keeps a word only while there is nobody to give it to.
  async wait(word) {
    const waiting = await this.ctx.storage.get("waiting") ?? []
    if (waiting.length < 100) await this.ctx.storage.put("waiting", [...waiting, word])
  }

  /// Who wrote the word behind a message, so that the owner can answer it. For a month.
  async remember(message, chat, language) {
    await this.ctx.storage.put("r:" + message, { chat, language, time: Date.now() })
    const old = [...await this.ctx.storage.list({ prefix: "r:" })].filter(([, one]) => Date.now() - one.time > 30 * DAY).map(([key]) => key).slice(0, 100)
    if (old.length) await this.ctx.storage.delete(old)
  }
  async writer(message) { return await this.ctx.storage.get("r:" + message) ?? null }
}

/// What somebody has written, in the shape in which it is passed on.
export function word(raw) {
  const text = plain(raw?.text, 2000)
  if (text.length < 3) return null
  return { kind: raw.kind === "bug" ? "bug" : "idea", text, contact: plain(raw.contact, 100).replaceAll("\n", " "), about: [systems[raw.os], /^[\d.]{1,12}$/.test(raw.version ?? "") ? raw.version : ""].filter(Boolean).join(" "), log: plain(raw.log, 1200) }
}

export const written = (word, language) => [
  word.kind === "bug" ? say(language, "🐞 A bug report", "🐞 Hata bildirimi") : say(language, "💡 An idea", "💡 Öneri"),
  [word.about, word.contact].filter(Boolean).join(", "), "", word.text, ...word.log ? ["", say(language, "Last lines of the log:", "Kayıtların sonu:"), word.log] : [],
].join("\n").slice(0, 4000)

async function downloads(env) {
  const answer = await fetch(env.GITHUB, { headers: { "User-Agent": "Kavra", Accept: "application/vnd.github+json" }, cf: { cacheTtl: 600, cacheEverything: true } }).catch(() => null)
  const all = answer?.ok ? await answer.json().catch(() => null) : null
  if (!Array.isArray(all)) return null
  const count = name => all.flatMap(one => one.assets ?? []).filter(one => one.name === name).reduce((sum, one) => sum + (one.download_count ?? 0), 0)
  return { mac: count("Kavra-mac.dmg"), windows: count("Kavra-windows.exe") }
}

export async function statistics(env, board, language) {
  const [now, got] = [await board.numbers(), await downloads(env)]
  const os = one => one.all ? ` (${Object.entries(one.os).map(([name, count]) => `${systems[name]} ${count}`).join(", ")})` : ""
  const versions = Object.entries(now.week.versions).sort(([, a], [, b]) => b - a).slice(0, 6).map(([version, count]) => `${version}: ${count}`).join(", ")
  return [
    say(language, "People who use Kavra", "Kavra'yı kullananlar"), "",
    say(language, "Today: ", "Bugün: ") + now.today.all + os(now.today),
    say(language, "This week: ", "Bu hafta: ") + now.week.all + os(now.week) + say(language, `, last week ${now.lastWeek.all}`, `, geçen hafta ${now.lastWeek.all}`),
    say(language, "This month: ", "Bu ay: ") + now.month.all + os(now.month) + say(language, `, last month ${now.lastMonth.all}`, `, geçen ay ${now.lastMonth.all}`),
    say(language, "New this month: ", "Bu ay yeni: ") + now.month.fresh,
    say(language, "Last 7 days: ", "Son 7 gün: ") + now.days.join(" "),
    ...versions ? [say(language, "Versions this week: ", "Bu haftanın sürümleri: ") + versions] : [],
    "", got ? say(language, `Downloads: ${got.mac + got.windows} (Mac ${got.mac}, Windows ${got.windows}), updates included`, `İndirme: ${got.mac + got.windows} (Mac ${got.mac}, Windows ${got.windows}), güncellemeler dahil`) : say(language, "GitHub did not say how many downloads there are.", "GitHub indirme sayısını söylemedi."),
    "", say(language, "Counted are versions from 0.28 on, unless somebody has turned the count off. A day changes at midnight UTC.", "0.28 ve sonrası sayılır, sayımı kapatanlar hariç. Gün, Türkiye saatiyle gece 3'te değişir."),
  ].join("\n")
}
