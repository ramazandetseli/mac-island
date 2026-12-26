// One Telegram bot for everybody who uses Kavra. It carries each person's messages to that person's own computers, and only there.
// Nothing that people write is stored or logged. What is kept: which chat belongs to which computer, and the computer's name.
import { DurableObject } from "cloudflare:workers"
import picture from "./profile.jpg"

const MINUTES = 60_000, CODE = 10 * MINUTES
const encoder = new TextEncoder()
const json = (body, status = 200) => Response.json(body, { status })
const no = (status, description) => json({ ok: false, error_code: status, description }, status)
const say = (from, english, turkish) => from?.language_code?.startsWith("tr") ? turkish : english

const plain = bytes => btoa(String.fromCharCode(...new Uint8Array(bytes))).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")
const hash = async text => plain(await crypto.subtle.digest("SHA-256", encoder.encode(text)))
const random = size => plain(crypto.getRandomValues(new Uint8Array(size)))
const same = async (one, other) => await hash(one) === await hash(other)
const clean = (text, size) => String(text ?? "").replace(/[\p{C}\s]+/gu, " ").trim().slice(0, size)

/// The computer's secret never leaves it except to here. Its address is made from the secret, so nobody can guess it or turn it back.
const address = async secret => (await hash("kavra computer " + secret)).slice(0, 24)
const hookWord = env => hash("kavra hook " + env.BOT_KEY)

async function telegram(env, method, body) {
  try {
    return await fetch(`${env.TELEGRAM}/bot${env.BOT_KEY}/${method}`, body?.stream
      ? { method: "POST", headers: { "Content-Type": body.type }, body: body.stream }
      : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body ?? {}) })
  } catch { return no(502, "Telegram did not answer") }
}
const result = async answer => { const said = await answer.json().catch(() => null); return said?.ok ? said.result : null }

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

  async accept(code, chat, person, self) {
    const invite = await this.ctx.storage.get("invite")
    if (!invite || invite.ends < Date.now() || invite.code !== await hash(code)) return null
    await this.ctx.storage.delete("invite")
    const old = await this.ctx.storage.get("owner")
    if (old && old.chat !== chat) await this.env.PERSON.get(this.env.PERSON.idFromName(String(old.chat))).remove(self)
    const slot = await this.env.PERSON.get(this.env.PERSON.idFromName(String(chat))).add(self, invite.name)
    if (!slot) return { full: true }
    await this.ctx.storage.put("owner", { chat, slot, name: invite.name, person })
    await this.ctx.storage.deleteAlarm()
    this.pass({ paired: { chat, person } })
    return { name: invite.name }
  }

  async owner() { return await this.ctx.storage.get("owner") ?? null }

  async forget(self) {
    const owner = await this.owner()
    if (owner) await this.env.PERSON.get(this.env.PERSON.idFromName(String(owner.chat))).remove(self)
    await this.clear()
  }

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
    ours.send(JSON.stringify({ hello: owner ? { chat: owner.chat, person: owner.person } : null }))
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

  async choose(from, all, current) {
    const states = await Promise.all(all.map(one => this.room(one).here()))
    return {
      text: say(from, "Which computer should I talk to?", "Hangi bilgisayarla konuşayım?"),
      reply_markup: { inline_keyboard: all.map((one, at) => [{ text: `${one.slot === current ? "✓ " : ""}${one.name}${states[at] ? "" : say(from, " (off)", " (kapalı)")}`, callback_data: `~pc:${one.slot}` }]) },
    }
  }

  async take(update) {
    const seen = await this.ctx.storage.get("seen") ?? []
    if (seen.includes(update.update_id)) return
    await this.ctx.storage.put("seen", [...seen, update.update_id].slice(-20))
    const query = update.callback_query, message = query?.message ?? update.message, from = (query ?? message).from, chat = message.chat.id
    const answer = body => telegram(this.env, "sendMessage", { chat_id: chat, ...body })
    const all = await this.all()
    let current = await this.ctx.storage.get("current")
    if (!all.length) {
      await this.ctx.storage.deleteAll()
      return answer({ text: say(from, "This chat has no computer yet. Install Kavra, open its phone page and press Connect: github.com/ramazandetseli/mac-island", "Bu sohbete bağlı bilgisayar yok. Kavra'yı kur, telefon bölümünü aç ve Bağla'ya bas: github.com/ramazandetseli/mac-island"), link_preview_options: { is_disabled: true } })
    }

    if (query?.data?.startsWith("~pc:")) {
      const chosen = all.find(one => one.slot === Number(query.data.slice(4)))
      if (chosen) await this.ctx.storage.put("current", current = chosen.slot)
      await telegram(this.env, "answerCallbackQuery", { callback_query_id: query.id })
      return telegram(this.env, "editMessageText", { chat_id: chat, message_id: message.message_id, ...await this.choose(from, all, current) })
    }
    if (["/pc", "/mac", "/computer"].includes(message.text?.trim().toLowerCase()) && !query) return answer(await this.choose(from, all, current))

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
    if (!target) return query && telegram(this.env, "answerCallbackQuery", { callback_query_id: query.id, text: say(from, "That computer is no longer connected.", "O bilgisayar artık bağlı değil.") })
    if (await this.room(target).pass({ update })) return
    const text = say(from, `${target.name} is off, asleep or without Kavra, so nothing happened.`, `${target.name} kapalı, uykuda ya da Kavra açık değil. Bir şey yapmadım.`)
    if (query) return telegram(this.env, "answerCallbackQuery", { callback_query_id: query.id, text, show_alert: true })
    return answer(all.length > 1 ? { text, reply_markup: { inline_keyboard: [[{ text: say(from, "Choose another computer", "Başka bilgisayar seç"), callback_data: `~pc:${current}` }]] } } : { text })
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
      const done = await env.COMPUTER.get(env.COMPUTER.idFromName(start[1])).accept(start[2], from.id, person, start[1])
      const text = done?.name ? null : done?.full ? say(from, "Eight computers are connected already. Disconnect one first.", "Zaten sekiz bilgisayar bağlı. Önce birini çıkar.")
        : say(from, "This link is over. On the computer, press Connect again.", "Bu bağlantının süresi geçmiş. Bilgisayarda yeniden Bağla'ya bas.")
      if (text) await telegram(env, "sendMessage", { chat_id: from.id, text })
    } else await env.PERSON.get(env.PERSON.idFromName(String(from.id))).take(update)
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
    await telegram(env, "setMyCommands", { commands: [{ command: "pc", description: "Choose the computer" }] })
    await telegram(env, "setMyCommands", { commands: [{ command: "pc", description: "Bilgisayar seç" }], language_code: "tr" })
  }
  const missed = await introduce(env)
  return new Response(`Kavra's bot is ready: @${me.username}\nKavra'nın botu hazır: @${me.username}\n${missed.length ? `Telegram did not take yet: ${missed.join(", ")}\n` : "The picture and the words are in place.\nResmi ve açıklaması yerinde.\n"}`)
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url), [, door, more] = url.pathname.split("/")
    if (request.method === "GET" && !door) return front(url, env)
    if (request.method === "POST" && door === "hook") return hook(request, env)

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
