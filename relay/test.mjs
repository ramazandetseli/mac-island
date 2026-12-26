// Plays Telegram and a few computers around the real relay: npm test
import { base, end, KEY, last, nap, relay, said, say, stage, tell, until } from "./stage.mjs"

class Desk {
  constructor(name) { this.name = name; this.secret = Buffer.from(crypto.getRandomValues(new Uint8Array(32))).toString("base64url"); this.news = [] }
  ask(path, body, more = {}) { return fetch(`${base}/${path}`, { method: "POST", body: typeof body === "string" || body instanceof Uint8Array ? body : JSON.stringify(body ?? {}), ...more, headers: { Authorization: "Bearer " + this.secret, ...more.headers } }) }
  async listen() {
    const answer = await relay.fetch(base + "/listen", { headers: { Authorization: "Bearer " + this.secret, Upgrade: "websocket" } })
    this.socket = answer.webSocket; this.socket.accept(); this.closed = 0
    this.socket.addEventListener("message", event => this.news.push(event.data === "pong" ? "pong" : JSON.parse(event.data)))
    this.socket.addEventListener("close", event => { this.closed = event.code })
  }
  async pair() { return (await (await this.ask("pair", { name: this.name })).json()).result }
  got() { return this.news.filter(one => one.update) }
}
const ann = { id: 11, first_name: "Ann", language_code: "en" }, can = { id: 22, first_name: "Can", last_name: "Öz", language_code: "tr" }

say((await (await fetch(base)).text()).includes("@KavraTestBot") && stage.hook.url === base + "/hook" && stage.hook.secret_token.length === 43, "opening the address connects the bot")
const face = last("setMyProfilePhoto"), about = await new Response(Buffer.from(face?.body ?? "", "latin1"), { headers: { "Content-Type": face?.type ?? "" } }).formData()
say(JSON.parse(about.get("photo")).photo === "attach://picture" && about.get("picture").size > 10_000 && last("setMyName").body.name === "Kavra", "the bot gets its picture and name")
const words = said.filter(one => one.method === "setMyDescription" || one.method === "setMyShortDescription"); say(words.length === 4 && words.every(one => one.body.description?.length <= 512 || one.body.short_description?.length <= 120), "and its words, in two languages, short enough")
said.length = 0; await fetch(base); say(!last("setWebhook") && !last("setMyName") && !last("setMyProfilePhoto"), "and only once")
say((await tell(ann, { text: "hi" }, "wrong")).status === 403, "nobody else can play Telegram")
await tell(ann, { text: "hi" }); say(last("sendMessage").body.text.includes("no computer yet"), "a stranger is told what to do")

const mac = new Desk("MacBook"), pc = new Desk("Masaüstü"), other = new Desk("Can's Mac")
say((await mac.ask("call/sendMessage", { text: "x" })).status === 401, "a computer without a person cannot write")
say((await fetch(base + "/call/sendMessage", { method: "POST" })).status === 401, "nor can someone without a secret")
await mac.listen(); let link = await mac.pair()
say(/^https:\/\/t\.me\/KavraTestBot\?start=[\w-]{48}$/.test(link.link) && link.id === 123456789 && !link.link.includes(mac.secret), "a link is made")
await tell(ann, { text: "/start " + link.link.split("=")[1].replace(/.$/, last => last === "x" ? "y" : "x") }); say(!mac.news.some(one => one.paired), "a wrong code does nothing")
await tell(ann, { text: "/start " + link.link.split("=")[1] }); say(await until(() => mac.news.some(one => one.paired?.chat === 11 && one.paired.person === "Ann")), "the right one connects")
await tell(can, { text: "/start " + link.link.split("=")[1] }); say(last("sendMessage").body.chat_id === 22 && last("sendMessage").body.text.includes("süresi"), "and works only once")
await other.listen(); await tell(can, { text: "/start " + (await other.pair()).link.split("=")[1] }); await until(() => other.news.some(one => one.paired))

await tell(ann, { text: "from Ann" }); await tell(can, { text: "from Can" }); await until(() => mac.got().length && other.got().length)
say(mac.got().map(one => one.update.message.text).join() === "from Ann" && other.got().map(one => one.update.message.text).join() === "from Can", "each person reaches only the own computer")
await tell(ann, { text: "group", group: true }); await nap(100); say(mac.got().length === 1, "groups are ignored")
await mac.ask("call/sendMessage", { chat_id: 22, text: "hello", parse_mode: "HTML", reply_markup: { inline_keyboard: [[{ text: "Go", callback_data: "go:1:2" }, { text: "Open", web_app: { url: "https://x" } }]] } })
let sent = last("sendMessage").body
say(sent.chat_id === 11 && sent.text === "hello" && !("parse_mode" in sent), "a computer writes only to its own person, whatever it asks")
say(sent.reply_markup.inline_keyboard[0][0].callback_data === "1~go:1:2" && sent.reply_markup.inline_keyboard[0][1].web_app, "buttons are marked")
say((await mac.ask("call/getUpdates", {})).status === 400 && (await mac.ask("call/banChatMember", {})).status === 400, "other methods are closed")
await tell(ann, { data: "1~go:1:2" }); await until(() => mac.got().length === 2); say(mac.got()[1].update.callback_query.data === "go:1:2", "a pressed button comes back without the mark")
await tell(can, { data: "1~go:1:2" }); await nap(80); say(mac.got().length === 2, "the same button from another person does not arrive here")

await pc.listen(); await tell(ann, { text: "/start " + (await pc.pair()).link.split("=")[1] }); await until(() => pc.news.some(one => one.paired))
await tell(ann, { text: "to the new one" }); await until(() => pc.got().length); say(mac.got().length === 2, "a second computer is chosen when it connects")
await tell(ann, { data: "1~go:1:2" }); await tell(ann, { text: "again", reply_to_message: { message_id: 1, reply_markup: { inline_keyboard: [[{ text: "Go", callback_data: "1~more:1" }]] } } })
await until(() => mac.got().length === 4); say(mac.got().length === 4 && pc.got().length === 1, "old buttons and replies still go to the first one")
await pc.ask("call/sendMessage", { text: "hello" }); say(last("sendMessage").body.text === "Masaüstü\nhello", "with two computers each says its name")
await tell(ann, { text: "/pc" }); sent = last("sendMessage").body; say(sent.reply_markup.inline_keyboard.flat().map(button => button.text).join() === "MacBook,✓ Masaüstü", "the person sees both")
await tell(ann, { data: "~pc:1" }); await tell(ann, { text: "now the Mac" }); await until(() => mac.got().length === 5); say(mac.got().length === 5, "and can change")
mac.socket.close(); await nap(150); await tell(ann, { text: "anyone?" }); say(last("sendMessage").body.text.startsWith("MacBook is off"), "a computer that is off is not silent")
await tell(ann, { data: "1~go:1:2" }); say(last("answerCallbackQuery").body.show_alert, "nor are its buttons")
await mac.listen(); await until(() => mac.news.at(-1)?.hello); say(mac.news.at(-1).hello.chat === 11, "it comes back by itself")
const before = mac.closed; await mac.listen(); say(before === 0, "a new connection takes over"); mac.socket.send("ping"); say(await until(() => mac.news.at(-1) === "pong"), "and is kept awake")

const picture = crypto.getRandomValues(new Uint8Array(60_000)), label = Buffer.from(JSON.stringify({ name: 'çar"şı.png', caption: "Bak şuna" })).toString("base64")
say((await mac.ask("photo", picture, { headers: { "X-About": label } })).ok, "a picture passes")
const form = last("sendPhoto"), parsed = await new Response(Buffer.from(form.body, "latin1"), { headers: { "Content-Type": form.type } }).formData(), file = parsed.get("photo")
say(parsed.get("chat_id") === "11" && parsed.get("caption") === "MacBook\nBak şuna" && file.name === "çar'şı.png" && Buffer.compare(Buffer.from(await file.arrayBuffer()), Buffer.from(picture)) === 0, "whole, with its words, to its own person")
const voice = await mac.ask("file/abc", undefined, { method: "GET", body: undefined }); say(await voice.text() === "a voice" && decodeURIComponent(voice.headers.get("X-Name")) === "a b.oga", "a file comes without showing the bot's key")

await mac.ask("forget"); say(await until(() => mac.closed === 4001) && (await mac.ask("call/sendMessage", { text: "x" })).status === 401, "a computer can leave")
await tell(ann, { text: "who is left" }); say(await until(() => pc.got().length === 2), "and the other one takes its place")
await tell(ann, { text: "twice", update: 5000 }); await tell(ann, { text: "twice", update: 5000 })
await nap(100); say(pc.got().length === 3, "what Telegram says twice is done once")
await pc.ask("forget"); await tell(ann, { text: "hi" }); say(last("sendMessage").body.text.includes("no computer yet"), "after the last one nothing is left")
say(!JSON.stringify([mac.news, pc.news, other.news]).includes(KEY), "no computer ever sees the bot's key")
await end()
