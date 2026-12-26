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
  state(os, features) { return this.ask("state", { os, version: "0.25.0", features }) }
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

// What each computer can do, and the person's language
const full = { live_screen_view: "on", selfie: "permission", screenshot: "on", system_monitoring: "on", process_management: "on", weekly_report: "on", file_management: "on", music_control: "on", lock_computer: "on", body_taps: "on" }
const keys = markup => markup?.keyboard?.flat().map(key => key.text) ?? []
say((await mac.state("mac", full)).ok && (await pc.state("windows", { ...full, live_screen_view: "unsupported", selfie: "unsupported", screenshot: "off", body_taps: "unsupported", rubbish: "on" })).ok, "computers say what they can do")
say((await mac.state("toaster", full)).status === 400 && (await fetch(base + "/state", { method: "POST", body: "{}" })).status === 401, "nonsense and strangers are refused")
await mac.ask("call/sendMessage", { text: "hello" }); sent = last("sendMessage").body
say(keys(sent.reply_markup).join() === "Live screen,🔒 Selfie,Photo of the screen,Status,Jobs,My week,Shelf,Music,Lock", "the next message brings the buttons, with a lock where something is missing: " + keys(sent.reply_markup))
await mac.ask("call/sendMessage", { text: "hello" }); say(!last("sendMessage").body.reply_markup, "and only when they have changed")
await pc.ask("call/sendMessage", { text: "hello" }); say(!last("sendMessage").body.reply_markup, "a computer that is not chosen does not change them")
let count = mac.got().length; await tell(ann, { text: "🔒 Selfie" }); await nap(80); say(mac.got().length === count && last("sendMessage").body.text.includes("waits for a permission on MacBook"), "a locked button says why: " + last("sendMessage").body.text)
await tell(ann, { text: "Live screen" }); await until(() => mac.got().length > count); say(mac.got().at(-1).feature === "live_screen_view" && mac.got().at(-1).language === "en", "an open one arrives as a feature, with the person's language")
await tell(ann, { data: "~pc:2" }); sent = last("sendMessage").body; say(keys(sent.reply_markup).slice(0, 4).join() === "🔒 Live screen,🔒 Selfie,🔒 Photo of the screen,Status", "another computer, other buttons: " + keys(sent.reply_markup))
count = pc.got().length; await tell(ann, { text: "Live screen" }); await nap(80); say(pc.got().length === count && last("sendMessage").body.text.includes("only on a Mac"), "an old button is refused too: " + last("sendMessage").body.text)
await tell(ann, { text: "Photo of the screen" }); say(last("sendMessage").body.text.includes("switch it on"), "not allowed is something else than not possible")
await tell(ann, { text: "/features" }); sent = last("sendMessage").body; const lock = sent.reply_markup.inline_keyboard.flat().find(button => button.text === "🔒 Taps on the case")
await tell(ann, { data: lock.callback_data }); say(sent.text.includes("✓ Jobs") && last("answerCallbackQuery").body.text.includes("motion sensor"), "the whole list explains itself: " + last("answerCallbackQuery").body.text)
await pc.state("windows", { ...full, live_screen_view: "unsupported", selfie: "unsupported" }); await pc.ask("call/sendMessage", { text: "On" }); say(keys(last("sendMessage").body.reply_markup).includes("Photo of the screen"), "what opens on the computer opens in the bot")
await tell(ann, { text: "/language" }); await tell(ann, { data: "~lang:tr" }); sent = last("sendMessage").body
say(keys(sent.reply_markup).includes("🔒 Canlı ekran") && sent.text.includes("Türkçe") && await until(() => mac.news.at(-1).language === "tr" && pc.news.at(-1).language === "tr"), "the language changes, and every computer hears it")
say(last("setMyCommands").body.scope.chat_id === 11 && last("setMyCommands").body.commands.map(one => one.command).join() === "menu,is,ozellikler,pc,dil,oneri", "the commands too, only for this person")
await tell(ann, { text: "Live screen" }); say(last("sendMessage").body.text.includes("sadece Mac"), "a button in the old language still works")
await tell(can, { text: "Karnem" }); await until(() => other.got().at(-1).update.message.text === "Karnem"); say(!("feature" in other.got().at(-1)), "an old Kavra gets everything as before")
say(last("sendMessage").body.text.includes("eski sürüm"), "and its person hears that it is old")
const old = said.length; await tell(can, { text: "Karnem" }); await nap(80); say(said.length === old, "but not each time")
await tell(can, { text: "/language" }); say(last("sendMessage").body.reply_markup.inline_keyboard[0][1].text === "✓ Türkçe", "each person has an own language")
await pc.listen(); await until(() => pc.news.at(-1)?.hello); say(pc.news.at(-1).hello.language === "tr", "a computer hears it when it comes back")
pc.news = []

await mac.ask("forget"); say(await until(() => mac.closed === 4001) && (await mac.ask("call/sendMessage", { text: "x" })).status === 401, "a computer can leave")
await tell(ann, { text: "who is left" }); say(await until(() => pc.got().length === 1), "and the other one takes its place")
await tell(ann, { text: "twice", update: 5000 }); await tell(ann, { text: "twice", update: 5000 })
await nap(100); say(pc.got().length === 2, "what Telegram says twice is done once")
await pc.ask("forget"); await tell(ann, { text: "hi" }); say(last("sendMessage").body.text.includes("no computer yet"), "after the last one nothing is left")
say(!JSON.stringify([mac.news, pc.news, other.news]).includes(KEY), "no computer ever sees the bot's key")

// how many use it, and what they say
const boss = { id: 77, first_name: "Boss", language_code: "tr" }, eve = { id: 33, first_name: "Eve", username: "eve", language_code: "en" }
const post = (door, body) => fetch(`${base}/${door}`, { method: "POST", body: JSON.stringify(body) })
said.length = 0; say((await post("word", { kind: "bug", text: "It stops", os: "windows", version: "0.28.0", log: "panic\nhere" })).status === 200 && !last("sendMessage"), "without an owner a report waits")
await tell(eve, { text: "/owner" }); say(/code of this Telegram account: [\w-]{20}/.test(last("sendMessage").body.text), "anybody can see the own code"); await tell(eve, { text: "/stats" }); say(!said.some(one => one.body.text?.includes("People who use")), "but only the owner sees the numbers")
said.length = 0; await tell(boss, { text: "/sahip" }); await until(() => said.filter(one => one.method === "sendMessage").length === 2); say(said.some(one => one.body.text?.includes("Bu bot senin")) && last("sendMessage").body.chat_id === 77 && /Hata bildirimi\nWindows 0\.28\.0\n\nIt stops\n\nKayıtların sonu:\npanic\nhere/.test(last("sendMessage").body.text), "the owner is known and gets what has waited")
const counts = [{ os: "mac", version: "0.28.0", week: true, month: true, first: true }, { os: "windows", version: "0.28.0", week: true, month: true }, { os: "windows", version: "0.28.1" }]
say((await Promise.all(counts.map(one => post("alive", one)))).every(one => one.status === 200), "computers are counted"); say((await post("alive", { os: "toaster", version: "1.0.0" })).status === 400 && (await post("alive", { os: "mac", version: "<b>" })).status === 400, "nonsense is not")
await tell(boss, { text: "/istatistik" }); const numbers = last("sendMessage").body.text
say(numbers.includes("Bugün: 3 (Mac 1, Windows 2)") && numbers.includes("Bu hafta: 2 (Mac 1, Windows 1), geçen hafta 0") && numbers.includes("Bu ay yeni: 1") && numbers.includes("Son 7 gün: 0 0 0 0 0 0 3") && numbers.includes("İndirme: 12 (Mac 4, Windows 8)"), "the owner sees the numbers: " + numbers.split("\n").slice(2, 9).join(" | "))
await tell(eve, { text: "/feedback" }); say(last("sendMessage").body.reply_markup.force_reply && last("sendMessage").body.chat_id === 33, "the bot asks for the idea"); const question = last("sendMessage").body.text
said.length = 0; await tell(eve, { text: "Make it blue", reply_to_message: { message_id: 1, text: question, from: { is_bot: true } } }); const passed = said.find(one => one.body.chat_id === 77); say(passed?.body.text.includes("Öneri\nEve @eve\n\nMake it blue") && last("sendMessage").body.text.includes("passed it on"), "and passes it on")
const about2 = stage.message - 1; await tell(boss, { text: "Good idea", reply_to_message: { message_id: about2, text: "x" } }); say(said.some(one => one.body.chat_id === 33 && one.body.text.includes("Good idea")), "the owner can answer"); said.length = 0
await tell(eve, { text: "Good idea", reply_to_message: { message_id: about2, text: "x" } }); say(!said.some(one => one.body.chat_id !== 33), "nobody else can write to people")
await tell(eve, { text: "/bug It crashed" }); say(said.some(one => one.body.chat_id === 77 && one.body.text.includes("Hata bildirimi")), "a bug in one line"); say((await post("word", { text: "x" })).status === 400, "an empty word goes nowhere")

await end()
