// One Telegram bot for everybody who uses Kavra. It carries each person's messages to that person's own computers, and only there.
// What people write to their computers is not stored or logged. What is kept: which chat belongs to which computer, the computer's name, what it can do, and the person's language.
// Besides that it counts how many computers use Kavra, without knowing which (board.js), and passes on ideas and bug reports.
import { DurableObject } from "cloudflare:workers"
import picture from "./profile.jpg"
import { Board, statistics, word, written } from "./board.js"
import { features, find, keyboard, languages, named, open, pressed, say, tidy, why } from "./features.js"

const MINUTES = 60_000, CODE = 10 * MINUTES
const encoder = new TextEncoder()
const json = (body, status = 200) => Response.json(body, { status })
const no = (status, description) => json({ ok: false, error_code: status, description }, status)
/// The language that Telegram says, until the person chooses one.
const guess = from => from?.language_code?.startsWith("tr") ? "tr" : "en"

const plain = bytes => btoa(String.fromCharCode(...new Uint8Array(bytes))).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")
const hash = async text => plain(await crypto.subtle.digest("SHA-256", encoder.encode(text)))
const random = size => plain(crypto.getRandomValues(new Uint8Array(size)))
const same = async (one, other) => await hash(one) === await hash(other)
const clean = (text, size) => String(text ?? "").replace(/[\p{C}\s]+/gu, " ").trim().slice(0, size)

/// The computer's secret never leaves it except to here. Its address is made from the secret, so nobody can guess it or turn it back.
const address = async secret => (await hash("kavra computer " + secret)).slice(0, 24)
const botNumber = env => Number(env.BOT_KEY.split(":")[0])
const hookWord = env => hash("kavra hook " + env.BOT_KEY)

async function telegram(env, method, body) {
  try {
    return await fetch(`${env.TELEGRAM}/bot${env.BOT_KEY}/${method}`, body?.stream
      ? { method: "POST", headers: { "Content-Type": body.type }, body: body.stream }
      : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body ?? {}) })
  } catch { return no(502, "Telegram did not answer") }
}
const result = async answer => { const said = await answer.json().catch(() => null); return said?.ok ? said.result : null }

export { Board }

// ---- one computer

export class Computer extends DurableObject {
  constructor(state, env) {
    super(state, env)
    // Answers without waking up, so a waiting computer costs nothing.
    state.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"))
  }

  async invite(name) {
    const code = random(18)
    await this.ctx.storage.put("invite", { code: await hash(code), ends: Date.now() + CODE, name })
    if (!await this.ctx.storage.get("owner")) await this.ctx.storage.setAlarm(Date.now() + CODE + MINUTES)
    return code
  }

  /// Nobody came for the code, so this place disappears again.
  async alarm() {
    if (!await this.ctx.storage.get("owner")) await this.clear()
  }

  async clear() {
    for (const socket of this.ctx.getWebSockets()) socket.close(4001, "forgotten")
    await this.ctx.storage.deleteAlarm()
    await this.ctx.storage.deleteAll()
  }

  async accept(code, chat, person, self, language) {
    const invite = await this.ctx.storage.get("invite")
    if (!invite || invite.ends < Date.now() || invite.code !== await hash(code)) return null
    await this.ctx.storage.delete("invite")
    const old = await this.ctx.storage.get("owner")
    if (old && old.chat !== chat) await this.env.PERSON.get(this.env.PERSON.idFromName(String(old.chat))).remove(self)
    const owner = this.env.PERSON.get(this.env.PERSON.idFromName(String(chat))), slot = await owner.add(self, invite.name)
    if (!slot) return { full: true }
    await this.ctx.storage.put("owner", { chat, slot, name: invite.name, person })
    await this.ctx.storage.deleteAlarm()
    this.pass({ paired: { chat, person, language: await owner.speaks(language), bot: botNumber(this.env) } })
    return { name: invite.name }
  }

  async owner() { return await this.ctx.storage.get("owner") ?? null }

  async forget(self) {
    const owner = await this.owner()
    if (owner) await this.env.PERSON.get(this.env.PERSON.idFromName(String(owner.chat))).remove(self)
    await this.clear()
  }

  /// What this computer can do right now. It says so when it connects and whenever that changes.
  async report(raw) {
    const about = tidy(raw)
    if (about) await this.ctx.storage.put("about", about)
    return !!about
  }

  async about() { return await this.ctx.storage.get("about") ?? null }

  here() { return this.ctx.getWebSockets().some(socket => socket.readyState === WebSocket.OPEN) }

  pass(news) {
    let sent = false
    for (const socket of this.ctx.getWebSockets()) try { socket.send(JSON.stringify(news)); sent = true } catch { }
    return sent
  }

  /// The computer waits here for its messages.
  async fetch() {
    for (const old of this.ctx.getWebSockets()) old.close(4000, "another connection")
    const [theirs, ours] = Object.values(new WebSocketPair())
    this.ctx.acceptWebSocket(ours)
    const owner = await this.owner()
    const language = owner && await this.env.PERSON.get(this.env.PERSON.idFromName(String(owner.chat))).speaks()
    ours.send(JSON.stringify({ hello: owner ? { chat: owner.chat, person: owner.person, language, bot: botNumber(this.env) } : null }))
    return new Response(null, { status: 101, webSocket: theirs })
  }

  webSocketMessage() { }
  webSocketClose(socket) { try { socket.close() } catch { } }
}

// ---- one person, who may have several computers

export class Person extends DurableObject {
  async all() { return await this.ctx.storage.get("computers") ?? [] }

  async add(room, name) {
    const all = await this.all(), known = all.find(one => one.room === room)
    if (known) known.name = name
    else {
      if (all.length >= 8) return 0
      const free = [1, 2, 3, 4, 5, 6, 7, 8].find(slot => !all.some(one => one.slot === slot))
      all.push({ room, name, slot: free })
    }
    const slot = all.find(one => one.room === room).slot
    await this.ctx.storage.put({ computers: all, current: slot })
    return slot
  }

  async remove(room) {
    const all = (await this.all()).filter(one => one.room !== room)
    if (!all.length) return this.ctx.storage.deleteAll()
    await this.ctx.storage.put("computers", all)
    const current = await this.ctx.storage.get("current")
    if (!all.some(one => one.slot === current)) await this.ctx.storage.put("current", all[0].slot)
  }

  async count() { return (await this.all()).length }

  room(one) { return this.env.COMPUTER.get(this.env.COMPUTER.idFromName(one.room)) }

  async chosen() { return !!await this.ctx.storage.get("language") }

  /// The person's language: what they chose, or what Telegram said first.
  async speaks(first) {
    const known = await this.ctx.storage.get("language")
    if (known || !first) return known ?? "en"
    await this.ctx.storage.put("language", first)
    return first
  }

  async choose(language, all, current) {
    const states = await Promise.all(all.map(one => this.room(one).here()))
    return {
      text: say(language, "Which computer should I talk to?", "Hangi bilgisayarla konuşayım?"),
      reply_markup: { inline_keyboard: all.map((one, at) => [{ text: `${one.slot === current ? "✓ " : ""}${one.name}${states[at] ? "" : say(language, " (off)", " (kapalı)")}`, callback_data: `~pc:${one.slot}` }]) },
    }
  }

  /// The buttons under the chat, for the chosen computer. Without "always" only when they have changed, so they can travel with the next message.
  async keys(slot, always = false) {
    const [all, current, language] = [await this.all(), await this.ctx.storage.get("current"), await this.speaks()]
    if (slot && slot !== current) return null
    const target = all.find(one => one.slot === current), about = target && await this.room(target).about()
    if (!about) return null
    const keys = keyboard(about, language), shown = await hash(JSON.stringify(keys))
    if (!always && shown === await this.ctx.storage.get("shown")) return null
    await this.ctx.storage.put("shown", shown)
    return keys
  }

  /// Everything the chosen computer can do, and what is locked there.
  async overview(language, target) {
    const about = await this.room(target).about()
    if (!about) return { text: say(language, `Kavra on ${target.name} is too old to say what it can do. Update it there.`, `${target.name} üzerindeki Kavra ne yapabildiğini söyleyemeyecek kadar eski. Orada güncelle.`) }
    const locked = features.filter(one => !open(one, about)), off = !await this.room(target).here()
    const rows = locked.map(one => ({ text: "🔒 " + named(one, language), callback_data: `~why:${target.slot}:${one.id}` }))
    return {
      text: [target.name + (off ? say(language, " (off)", " (kapalı)") : ""), "", ...features.filter(one => open(one, about)).map(one => "✓ " + named(one, language)),
        ...locked.length ? ["", say(language, "Locked here. Press one to see why:", "Burada kilitli olanlar. Nedenini görmek için birine bas:")] : []].join("\n"),
      reply_markup: { inline_keyboard: Array.from({ length: Math.ceil(rows.length / 2) }, (_, at) => rows.slice(at * 2, at * 2 + 2)) },
    }
  }

  tongues(language) {
    return {
      text: say(language, "Which language should I speak?", "Hangi dilde konuşayım?"),
      reply_markup: { inline_keyboard: [Object.entries(languages).map(([code, name]) => ({ text: (code === language ? "✓ " : "") + name, callback_data: `~lang:${code}` }))] },
    }
  }

  async take(update) {
    const seen = await this.ctx.storage.get("seen") ?? []
    if (seen.includes(update.update_id)) return
    await this.ctx.storage.put("seen", [...seen, update.update_id].slice(-20))
    const query = update.callback_query, message = query?.message ?? update.message, from = (query ?? message).from, chat = message.chat.id
    const answer = body => telegram(this.env, "sendMessage", { chat_id: chat, ...body })
    const calm = (text, more) => telegram(this.env, "answerCallbackQuery", { callback_query_id: query.id, ...text && { text: text.slice(0, 200) }, ...more })
    const rewrite = body => telegram(this.env, "editMessageText", { chat_id: chat, message_id: message.message_id, ...body })
    const all = await this.all()
    if (!all.length) {
      await this.ctx.storage.deleteAll()
      return answer({ text: say(guess(from), "This chat has no computer yet. Install Kavra, open its phone page and press Connect: github.com/ramazandetseli/mac-island", "Bu sohbete bağlı bilgisayar yok. Kavra'yı kur, telefon bölümünü aç ve Bağla'ya bas: github.com/ramazandetseli/mac-island"), link_preview_options: { is_disabled: true } })
    }
    let current = await this.ctx.storage.get("current"), language = await this.speaks(guess(from))
    const chosen = () => all.find(one => one.slot === current) ?? all[0]

    // What the bot does itself, without a computer.
    const [own, value, more] = query?.data?.startsWith("~") ? query.data.slice(1).split(":") : []
    if (own === "pc") {
      const next = all.find(one => one.slot === Number(value))
      if (next) await this.ctx.storage.put("current", current = next.slot)
      await calm()
      await rewrite(await this.choose(language, all, current))
      const keys = next && await this.keys(current)
      if (keys) await answer({ text: say(language, `I talk to ${next.name} now. What it cannot do is locked in the buttons below.`, `Artık ${next.name} ile konuşuyorum. Yapamadıkları aşağıdaki düğmelerde kilitli.`), reply_markup: keys })
      return
    }
    if (own === "why") {
      const target = all.find(one => one.slot === Number(value)), feature = find(more), about = target && await this.room(target).about()
      return calm(feature && about ? open(feature, about) ? say(language, "It is open now.", "Şimdi açık.") : why(feature, about, target.name, language) : "", { show_alert: true })
    }
    if (own === "lang") {
      if (Object.hasOwn(languages, value)) await this.ctx.storage.put("language", language = value)
      await calm()
      await rewrite(this.tongues(language))
      await telegram(this.env, "setMyCommands", { commands: commands(language), scope: { type: "chat", chat_id: chat } })
      await Promise.all(all.map(one => this.room(one).pass({ language })))
      const keys = await this.keys(0, true)
      return answer({ text: say(language, "I speak English with you from now on. Every computer you connect here follows.", "Artık seninle Türkçe konuşuyorum. Buraya bağladığın bütün bilgisayarlar da öyle."), ...keys && { reply_markup: keys } })
    }
    const word = !query && message.text?.trim().toLowerCase()
    if (["/pc", "/mac", "/computer", "/bilgisayar"].includes(word)) return answer(await this.choose(language, all, current))
    if (["/language", "/dil"].includes(word)) return answer(this.tongues(language))
    if (["/features", "/ozellikler", "/özellikler"].includes(word)) return answer(await this.overview(language, chosen()))
    if (word === "/menu") {
      const keys = await this.keys(0, true)
      if (keys) return answer({ text: say(language, `Here are the buttons for ${chosen().name}.`, `${chosen().name} için düğmeler aşağıda.`), reply_markup: keys })
    }

    // A button or a reply belongs to the computer whose message it is on, whichever one is chosen now.
    const mark = data => Number(/^([1-8])~/.exec(data ?? "")?.[1])
    let slot = current
    if (query) {
      slot = mark(query.data)
      query.data = query.data?.slice(2)
    } else {
      const buttons = message.reply_to_message?.reply_markup?.inline_keyboard?.flat() ?? []
      slot = buttons.map(button => mark(button.callback_data)).find(Boolean) || current
    }
    const target = all.find(one => one.slot === slot)
    if (!target) return query && calm(say(language, "That computer is no longer connected.", "O bilgisayar artık bağlı değil."))
    const room = this.room(target), about = await room.about(), wanted = about && !query && !message.reply_to_message ? pressed(message.text) : null
    if (wanted && !open(wanted, about) && await room.here()) {
      const keys = await this.keys(slot)
      return answer({ text: "🔒 " + why(wanted, about, target.name, language), ...keys && { reply_markup: keys } })
    }
    // An older Kavra does not say what it can do and takes words that it does not know for text to copy.
    if (!about && !query && pressed(message.text) && await room.here()) {
      const told = await this.ctx.storage.get("told") ?? {}
      if (Date.now() - (told[target.room] ?? 0) > 6 * 60 * MINUTES) {
        await this.ctx.storage.put("told", { ...told, [target.room]: Date.now() })
        await answer({ text: say(language, `Kavra on ${target.name} is an older version, so some buttons and the language do not work there. Update it on that computer: github.com/ramazandetseli/mac-island/releases/latest`, `${target.name} üzerindeki Kavra eski sürüm. Bu yüzden bazı düğmeler ve dil orada çalışmaz. O bilgisayarda güncelle: github.com/ramazandetseli/mac-island/releases/latest`), link_preview_options: { is_disabled: true } })
      }
    }
    if (await room.pass(about ? { update, language, ...wanted && !message.text.startsWith("/") && { feature: wanted.id } } : { update })) return
    const text = say(language, `${target.name} is off, asleep or without Kavra, so nothing happened.`, `${target.name} kapalı, uykuda ya da Kavra açık değil. Bir şey yapmadım.`)
    if (query) return calm(text, { show_alert: true })
    return answer(all.length > 1 ? { text, reply_markup: { inline_keyboard: [[{ text: say(language, "Choose another computer", "Başka bilgisayar seç"), callback_data: `~pc:${current}` }]] } } : { text })
  }
}

// ---- what a computer may ask Telegram

const methods = {
  sendMessage: ["text", "reply_markup", "link_preview_options"],
  editMessageText: ["message_id", "text", "reply_markup", "link_preview_options"],
  answerCallbackQuery: ["callback_query_id", "text"],
  deleteMessage: ["message_id"],
}

/// Marks each button with the computer it belongs to.
function marked(markup, slot) {
  if (!Array.isArray(markup?.inline_keyboard)) return markup
  return { inline_keyboard: markup.inline_keyboard.map(row => row.map(button => button.callback_data === undefined ? button : { ...button, callback_data: `${slot}~${button.callback_data}` })) }
}

async function call(env, owner, method, request) {
  const raw = await request.json().catch(() => null), fields = methods[method]
  if (!raw || !fields) return no(400, "not possible here")
  const body = Object.fromEntries(fields.filter(name => raw[name] !== undefined).map(name => [name, raw[name]]))
  if (method !== "answerCallbackQuery") body.chat_id = owner.chat
  if (body.reply_markup) body.reply_markup = marked(body.reply_markup, owner.slot)
  else if (method === "sendMessage") {
    const keys = await env.PERSON.get(env.PERSON.idFromName(String(owner.chat))).keys(owner.slot)
    if (keys) body.reply_markup = keys
  }
  if (body.text !== undefined && method !== "answerCallbackQuery" && owner.many) body.text = `${owner.name}\n${body.text}`.slice(0, 4096)
  return telegram(env, method, body)
}

/// Pictures and files pass through without being read.
async function upload(env, owner, kind, request) {
  const about = JSON.parse(new TextDecoder().decode(Uint8Array.from(atob(request.headers.get("X-About") ?? ""), letter => letter.charCodeAt(0))) || "{}")
  const size = Number(request.headers.get("Content-Length"))
  if (!request.body || !size || size > 49_500_000) return no(413, "too big")
  const border = "kavra-" + random(18), name = clean(about.name, 120).replaceAll('"', "'") || "kavra"
  const field = (key, value) => `--${border}\r\nContent-Disposition: form-data; name="${key}"\r\n\r\n${value}\r\n`
  const caption = (owner.many ? owner.name + "\n" : "") + String(about.caption ?? "")
  const head = encoder.encode(field("chat_id", owner.chat) + field("caption", caption.slice(0, 1000).replaceAll(border, "")) + `--${border}\r\nContent-Disposition: form-data; name="${kind}"; filename="${name}"\r\nContent-Type: application/octet-stream\r\n\r\n`)
  const foot = encoder.encode(`\r\n--${border}--\r\n`)
  const pipe = new FixedLengthStream(head.length + size + foot.length)
  const moving = (async () => {
    let writer = pipe.writable.getWriter(); await writer.write(head); writer.releaseLock()
    await request.body.pipeTo(pipe.writable, { preventClose: true })
    writer = pipe.writable.getWriter(); await writer.write(foot); await writer.close()
  })().catch(() => { })
  const answer = await telegram(env, kind === "photo" ? "sendPhoto" : "sendDocument", { type: `multipart/form-data; boundary=${border}`, stream: pipe.readable })
  await moving
  return answer
}

async function download(env, id) {
  const about = await result(await telegram(env, "getFile", { file_id: id }))
  if (!about?.file_path) return no(404, "no such file")
  const found = await fetch(`${env.TELEGRAM}/file/bot${env.BOT_KEY}/${about.file_path.split("/").map(encodeURIComponent).join("/")}`).catch(() => null)
  if (!found?.ok) return no(502, "Telegram did not answer")
  return new Response(found.body, { headers: { "Content-Type": "application/octet-stream", "X-Name": encodeURIComponent(about.file_path.split("/").pop()) } })
}

// ---- everybody together

const board = env => env.BOARD.get(env.BOARD.idFromName("board"))
/// Whoever runs this bot is known by a code that only this server can make from the person's number.
const ownerCode = async (env, chat) => (await hash(`kavra owner ${env.BOT_KEY} ${chat}`)).slice(0, 20)

/// Passes on what somebody has written. Without an owner it waits.
async function deliver(env, note, from) {
  const owner = await board(env).owner()
  if (!owner) return board(env).wait({ note, from })
  const language = await board(env).speech()
  const text = written(note, language) + (from ? "\n\n" + say(language, "Reply to this message to answer.", "Cevap vermek için bu mesajı yanıtla.") : "")
  const sent = await result(await telegram(env, "sendMessage", { chat_id: owner, text, link_preview_options: { is_disabled: true } }))
  if (!sent) return board(env).wait({ note, from })
  if (from) await board(env).remember(sent.message_id, from.chat, from.language)
}

const prompts = ["Write your idea or the bug here, as a reply to this message.", "Önerini ya da gördüğün hatayı bu mesajı yanıtlayarak yaz."]

/// The commands that need no computer. Says whether it was one of them.
async function together(env, message, from) {
  const text = message.text?.trim() ?? "", [first, rest] = [text.split(/\s/, 1)[0].toLowerCase(), text.replace(/^\S+\s*/, "")], reply = message.reply_to_message
  const answer = async (body, more) => { await telegram(env, "sendMessage", { chat_id: from.id, ...typeof body === "string" ? { text: body } : body, ...more }); return true }
  const language = async () => { const person = env.PERSON.get(env.PERSON.idFromName(String(from.id))); return await person.chosen() ? person.speaks() : guess(from) }
  const mine = async () => { const code = await ownerCode(env, from.id); return !!env.OWNER && await same(code, env.OWNER) }

  if (["/owner", "/sahip"].includes(first)) {
    const code = await ownerCode(env, from.id)
    if (!await mine()) return answer(say(await language(), `The code of this Telegram account: ${code}\nIt opens nothing by itself. Only whoever builds Kavra can use it.`, `Bu Telegram hesabının kodu: ${code}\nTek başına bir işe yaramaz. Sadece Kavra'yı geliştirenin işine yarar.`))
    const waiting = await board(env).claim(from.id, await language())
    await answer(say(await language(), "This is your bot. /stats shows how many people use Kavra, and what they write comes here.", "Bu bot senin. /istatistik kaç kişinin kullandığını gösterir, yazılanlar da buraya gelir."))
    for (const one of waiting) await deliver(env, one.note, one.from)
    return true
  }
  if (["/stats", "/istatistik"].includes(first) && await mine()) {
    for (const one of await board(env).claim(from.id, await language())) await deliver(env, one.note, one.from)
    return answer(await statistics(env, board(env), await language()))
  }
  if (reply && text && await board(env).owner() === from.id) {
    const writer = await board(env).writer(reply.message_id)
    if (writer) {
      const sent = await result(await telegram(env, "sendMessage", { chat_id: writer.chat, text: say(writer.language, "From the person who builds Kavra:", "Kavra'yı geliştirenden:") + "\n\n" + text.slice(0, 3500) }))
      return answer(sent ? say(await language(), "Sent.", "Gönderdim.") : say(await language(), "This person no longer takes messages.", "Bu kişiye artık mesaj gitmiyor."))
    }
  }
  const asked = reply?.from?.is_bot !== false && prompts.some(prompt => reply?.text?.startsWith(prompt))
  if (asked || ["/feedback", "/oneri", "/öneri", "/bug", "/hata"].includes(first)) {
    const speech = await language(), own = asked ? text : rest
    if (own.length < 3) return answer(say(speech, ...prompts) + "\n" + say(speech, "Your Telegram name goes with it, so that you can get an answer.", "Cevap alabilesin diye Telegram adın da gider."), { reply_markup: { force_reply: true, selective: true } })
    if (env.FEW && !(await env.FEW.limit({ key: "word " + from.id })).success) return answer(say(speech, "That was a lot at once. Try again in a minute.", "Çok hızlı oldu. Bir dakika sonra yeniden dene."))
    const name = clean([from.first_name, from.last_name].filter(Boolean).join(" "), 60) + (from.username ? " @" + clean(from.username, 32) : "")
    const note = word({ kind: ["/bug", "/hata"].includes(first) ? "bug" : "idea", text: own, contact: name })
    if (note) await deliver(env, note, { chat: from.id, language: speech })
    return answer(say(speech, "Thank you, I have passed it on.", "Teşekkürler, ilettim."))
  }
  return false
}

// ---- the doors

async function hook(request, env) {
  if (!await same(request.headers.get("X-Telegram-Bot-Api-Secret-Token") ?? "", await hookWord(env))) return no(403, "not Telegram")
  const update = await request.json().catch(() => null), message = update?.callback_query?.message ?? update?.message
  const from = (update?.callback_query ?? message)?.from
  if (!message || message.chat?.type !== "private" || message.chat.id !== from?.id) return new Response("ok")
  const start = /^\/start ([A-Za-z0-9_-]{24})([A-Za-z0-9_-]{24})$/.exec(message.text ?? "")
  try {
    if (start && !update.callback_query) {
      const person = clean([from.first_name, from.last_name].filter(Boolean).join(" "), 60)
      const done = await env.COMPUTER.get(env.COMPUTER.idFromName(start[1])).accept(start[2], from.id, person, start[1], guess(from))
      const text = done?.name ? null : done?.full ? say(guess(from), "Eight computers are connected already. Disconnect one first.", "Zaten sekiz bilgisayar bağlı. Önce birini çıkar.")
        : say(guess(from), "This link is over. On the computer, press Connect again.", "Bu bağlantının süresi geçmiş. Bilgisayarda yeniden Bağla'ya bas.")
      if (text) await telegram(env, "sendMessage", { chat_id: from.id, text })
    } else if (update.callback_query || !await together(env, message, from)) await env.PERSON.get(env.PERSON.idFromName(String(from.id))).take(update)
  } catch (trouble) { console.error("hook:", trouble?.name) }
  return new Response("ok")
}

// What people see before they press Start.
const profile = {
  name: "Kavra",
  short: ["Follow your AI coding tools from your phone. Free and open source: github.com/ramazandetseli/mac-island", "Yapay zeka araçlarını telefonundan takip et. Ücretsiz, açık kaynak: github.com/ramazandetseli/mac-island"],
  long: [
    "Kavra lives in your MacBook's notch and on your Windows taskbar. Here it tells you when Claude or another AI tool finishes a job and when a limit runs low, and shows your week.\n\nYou only ever reach your own computer.\n\nTo connect: open Kavra on the computer, go to its phone page, press Connect and scan the code.\n\nNo Kavra yet? github.com/ramazandetseli/mac-island",
    "Kavra, MacBook'unun çentiğinde ve Windows çubuğunda yaşar. Burada Claude ya da başka bir yapay zeka aracı işini bitirince ve limitin azalınca haber verir, haftalık karneni gösterir.\n\nSadece kendi bilgisayarına ulaşırsın.\n\nBağlamak için: bilgisayarda Kavra'yı aç, telefon bölümüne gir, Bağla'ya bas, kodu okut.\n\nKavra yok mu? github.com/ramazandetseli/mac-island",
  ],
}

const commands = language => [
  [["menu", "menu"], "Show the buttons", "Düğmeleri göster"],
  [["job", "is"], "Give Claude a job", "Claude'a iş ver"],
  [["features", "ozellikler"], "What this computer can do", "Bu bilgisayar neler yapabiliyor"],
  [["pc", "pc"], "Choose the computer", "Bilgisayar seç"],
  [["language", "dil"], "Change the language (Türkçe, English)", "Dili değiştir (Türkçe, English)"],
  [["feedback", "oneri"], "Send an idea or report a bug", "Öneri ya da hata bildir"],
].map(([names, english, turkish]) => ({ command: say(language, ...names), description: say(language, english, turkish) }))

/// Fills in the bot's picture, name and words. Only when they differ, because Telegram allows few changes a day.
async function introduce(env) {
  const now = await result(await telegram(env, "getMyShortDescription"))
  if (!now) return ["profile"]
  if (now.short_description === profile.short[0]) return []
  const form = new FormData()
  form.append("photo", JSON.stringify({ type: "static", photo: "attach://picture" }))
  form.append("picture", new Blob([picture], { type: "image/jpeg" }), "kavra.jpg")
  const packed = new Response(form)
  const missed = [], set = async (what, method, body) => { if (!await result(await telegram(env, method, body))) missed.push(what) }
  await set("picture", "setMyProfilePhoto", { type: packed.headers.get("Content-Type"), stream: await packed.arrayBuffer() })
  await set("name", "setMyName", { name: profile.name })
  await set("description", "setMyDescription", { description: profile.long[0] })
  await set("description, tr", "setMyDescription", { description: profile.long[1], language_code: "tr" })
  await set("short description, tr", "setMyShortDescription", { short_description: profile.short[1], language_code: "tr" })
  // This one says that everything is done, so it comes last. What is missing is tried again next time.
  if (!missed.length) await set("short description", "setMyShortDescription", { short_description: profile.short[0] })
  return missed
}

/// Opening the address once connects the bot to it.
async function front(url, env) {
  if (!env.BOT_KEY) return new Response("The bot's key is missing. Add it as the secret BOT_KEY.\nBotun anahtarı eksik. BOT_KEY adıyla gizli değer olarak ekle.", { status: 500 })
  const me = await result(await telegram(env, "getMe"))
  if (!me) return new Response("Telegram does not accept the bot's key.\nTelegram botun anahtarını kabul etmiyor.", { status: 500 })
  const place = url.origin + "/hook", now = await result(await telegram(env, "getWebhookInfo"))
  if (now?.url !== place) {
    const set = await result(await telegram(env, "setWebhook", { url: place, secret_token: await hookWord(env), allowed_updates: ["message", "callback_query"], drop_pending_updates: true }))
    if (!set) return new Response("Telegram did not take this address.\nTelegram bu adresi kabul etmedi.", { status: 500 })
  }
  const known = await result(await telegram(env, "getMyCommands"))
  if (known && known.map(one => one.command + one.description).join() !== commands("en").map(one => one.command + one.description).join()) {
    await telegram(env, "setMyCommands", { commands: commands("tr"), language_code: "tr" })
    await telegram(env, "setMyCommands", { commands: commands("en") })
  }
  const missed = await introduce(env)
  return new Response(`Kavra's bot is ready: @${me.username}\nKavra'nın botu hazır: @${me.username}\n${missed.length ? `Telegram did not take yet: ${missed.join(", ")}\n` : "The picture and the words are in place.\nResmi ve açıklaması yerinde.\n"}`)
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url), [, door, more] = url.pathname.split("/")
    if (request.method === "GET" && !door) return front(url, env)
    if (request.method === "POST" && door === "hook") return hook(request, env)

    if (request.method === "POST" && (door === "alive" || door === "word")) {
      // The address is only used to slow down whoever sends too much. It is not kept.
      if (env.FEW && !(await env.FEW.limit({ key: door + " " + request.headers.get("CF-Connecting-IP") })).success) return no(429, "slower, please")
      if (Number(request.headers.get("Content-Length") ?? 0) > 20_000) return no(413, "too big")
      const raw = await request.json().catch(() => null)
      if (door === "alive") return await board(env).alive(raw) ? json({ ok: true }) : no(400, "not a count")
      const note = word(raw)
      if (!note) return no(400, "nothing written")
      await deliver(env, note)
      return json({ ok: true })
    }

    const secret = /^Bearer ([A-Za-z0-9_-]{43})$/.exec(request.headers.get("Authorization") ?? "")?.[1]
    if (!secret) return no(401, "who are you?")
    const room = await address(secret), computer = env.COMPUTER.get(env.COMPUTER.idFromName(room))
    if (env.GATE && !(await env.GATE.limit({ key: door === "pair" ? "pair " + request.headers.get("CF-Connecting-IP") : room })).success) return no(429, "slower, please")

    if (request.method === "GET" && door === "listen") return request.headers.get("Upgrade") === "websocket" ? computer.fetch(request) : no(426, "a web socket, please")
    if (request.method === "POST" && door === "pair") {
      const me = await result(await telegram(env, "getMe"))
      if (!me) return no(502, "the bot is not ready")
      const about = await request.json().catch(() => ({})), code = await computer.invite(clean(about.name, 40) || "Kavra")
      return json({ ok: true, result: { link: `https://t.me/${me.username}?start=${room}${code}`, bot: me.username, id: me.id } })
    }
    if (request.method === "POST" && door === "state") return await computer.report(await request.json().catch(() => null)) ? json({ ok: true, result: true }) : no(400, "not a state")
    if (request.method === "POST" && door === "forget") { await computer.forget(room); return json({ ok: true, result: true }) }
    if (!["call", "photo", "document", "file"].includes(door)) return no(404, "nothing here")

    const owner = await computer.owner()
    if (!owner) return no(401, "not connected")
    if (request.method === "GET" && door === "file" && more) return download(env, decodeURIComponent(more))
    if (request.method !== "POST") return no(405, "not like this")
    owner.many = await env.PERSON.get(env.PERSON.idFromName(String(owner.chat))).count() > 1
    return door === "call" ? call(env, owner, more, request) : upload(env, owner, door, request)
  },
}
