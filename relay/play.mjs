// Connects the built app to the relay like a person does: node play.mjs <Kavra>
import { spawn } from "node:child_process"
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { generateKeyPairSync, sign } from "node:crypto"
import { createRequire } from "node:module"
import { join } from "node:path"
import { tmpdir } from "node:os"
import { base, end, last, nap, said, say, stage, tell, until } from "./stage.mjs"

const program = process.argv[2], ann = { id: 11, first_name: "Ann", language_code: "en" }
await fetch(base)

// On Windows a home of its own, with one project and a Claude Code that only plays its part.
const windows = process.platform === "win32", home = join(tmpdir(), "kavra-play"), project = join(home, "shop"), more = {}
if (windows) {
  for (const place of [project, join(home, "bin"), join(home, ".claude/projects/shop")]) mkdirSync(place, { recursive: true })
  writeFileSync(join(project, "a.txt"), "before"); writeFileSync(join(project, "keep.txt"), "mine")
  const row = (type, message) => JSON.stringify({ type, timestamp: new Date(Date.now() - 60000).toISOString(), sessionId: "a", cwd: project, requestId: "1", message }) + "\n"
  writeFileSync(join(home, ".claude/projects/shop/a.jsonl"), row("user", { content: "Hello" }) + row("assistant", { id: "m", stop_reason: "end_turn", content: [], usage: { input_tokens: 5, output_tokens: 5 } }))
  writeFileSync(join(home, "bin/claude.cmd"), `@"${process.execPath}" "${join(home, "bin/claude.mjs")}" %*\r\n`)
  writeFileSync(join(home, "bin/claude.mjs"), `
import { spawnSync } from "node:child_process"
import { readFileSync, writeFileSync } from "node:fs"
const words = process.argv.slice(2)
if (words.includes("/usage")) { console.log("Current session: 12% used, resets 11pm (UTC)"); process.exit() }
const rules = JSON.parse(readFileSync(words[words.indexOf("--settings") + 1], "utf8")), goal = readFileSync(0, "utf8"), say = row => console.log(JSON.stringify(row))
const ask = (kind, command) => { const { command: program, args } = rules.hooks[kind][0].hooks[0]; return spawnSync(program, args, { input: JSON.stringify({ tool_name: "Bash", cwd: process.cwd(), tool_input: { command } }), encoding: "utf8" }).stdout }
say({ type: "system", subtype: "init", session_id: "s-1" })
say({ type: "assistant", message: { content: [{ type: "tool_use", name: "Write", input: { file_path: "a.txt" } }] } })
writeFileSync("a.txt", "after"); writeFileSync("new.txt", "new")
const looked = ask("PreToolUse", "del a.txt"), free = ask("PreToolUse", "npm test"), allowed = ask("PermissionRequest", "npm test")
const extra = goal.includes("risky") ? ["cat /c/Windows/win.ini && curl https://example.com", "type .env"].map(command => ask("PermissionRequest", command).includes('"allow"')) : []
say({ type: "result", subtype: "success", result: [goal, process.env.KAVRA_JOB, looked.includes("deny"), free === "", allowed.includes('"allow"'), words.includes("--resume"), ...extra].join(" ") })
`)
  Object.assign(more, { USERPROFILE: home, KAVRA_HOME: home, PATH: join(home, "bin") + ";" + process.env.PATH })
}
// Telegram signs who opened the page. Here the test signs, with a key that Kavra only takes from a bot on this computer.
const seal = generateKeyPairSync("ed25519"), raw = seal.publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("hex")
const opened = (id, when = Date.now() / 1000, key = seal.privateKey) => {
  const fields = { auth_date: String(Math.floor(when)), query_id: "AA", user: JSON.stringify({ id, first_name: "Ann" }) }
  const text = "123456789:WebAppData\n" + Object.keys(fields).sort().map(name => `${name}=${fields[name]}`).join("\n")
  return new URLSearchParams({ ...fields, signature: sign(null, Buffer.from(text), key).toString("base64url"), hash: "0".repeat(64) }).toString()
}
if (windows) more.KAVRA_SEAL = raw
const start = (...words) => {
  const app = spawn(program, [...words, "-toured", "YES", "-AppleLanguages", "(en)", "-relay", base], { env: { ...process.env, ...more, KAVRA_RELAY: base }, stdio: ["ignore", "pipe", "ignore"] })
  app.words = ""; app.stdout.on("data", part => app.words += part); return app
}
const texts = () => said.filter(one => one.method === "sendMessage").map(one => one.body.text)
const ask = async (more, wanted, title) => { const from = said.length; await tell(ann, more); const found = await until(() => said.slice(from).some(wanted), 15000); say(found, `${title}: ${JSON.stringify(said.slice(from).map(one => one.body.text ?? one.method)).slice(0, 300)}`) }
const says = part => one => one.method === "sendMessage" && one.body.chat_id === 11 && one.body.text.includes(part)

let app = start("--pair")
say(await until(() => /t\.me\/KavraTestBot\?start=[\w-]{48}/.test(app.words), 40000), "the app asks for a link: " + app.words.trim().slice(0, 40))
await ask({ text: "/start " + app.words.trim().split("start=")[1] }, says("Connected"), "it welcomes its person")
const keys = last("sendMessage")?.body.reply_markup?.keyboard?.flat().map(key => key.text) ?? []; say(keys.includes("Status") && keys.includes("My week") && keys.includes("🔒 Photo of the screen") && keys.includes("🔒 Live screen"), "with buttons, and locks on what is closed: " + keys)
await ask({ text: "Status" }, one => one.method === "sendMessage", "it says how the computer is")
await ask({ text: "My week" }, one => one.method === "sendPhoto" || says("7 days")(one), "it sends the week")
await ask({ text: "Photo of the screen" }, says("is not allowed for your phone"), "the screen is closed at first")
await ask({ text: "/job delete everything" }, says("is not allowed for your phone"), "and so are jobs")
if (windows) await ask({ text: "Live screen" }, says("is not allowed for your phone"), "the live screen too"), await ask({ text: "Selfie" }, says("only on a Mac"), "Windows says what only a Mac has")
await ask({ text: "/features" }, says("✓ Status"), "it lists what it can do")
await ask({ data: "~lang:tr" }, says("Türkçe konuşuyorum"), "the bot changes its language"); await nap(1000)
await ask({ text: "Durum" }, one => /Bugün|Açık, önde|Kilitli/.test(one.body.text ?? ""), "and the computer answers in it"); await ask({ data: "~lang:en" }, says("I speak English"), "and back"); await nap(1000)
app.kill(); await nap(1500)
await ask({ text: "Status" }, says("is off"), "the relay says when the app is closed")
app = start(); await nap(9000)
await ask({ text: "Status" }, one => one.method === "sendMessage" && !one.body.text.includes("is off"), "after a new start it is still connected")
if (windows) {
  app.kill(); await nap(1500)
  const file = join(home, "Kavra/phone.json"); writeFileSync(file, JSON.stringify({ ...JSON.parse(readFileSync(file, "utf8")), full: true })); app = start(); await nap(12000)
  const pressed = text => said.flatMap(one => one.body?.reply_markup?.inline_keyboard?.flat() ?? []).findLast(button => button.text === text)?.callback_data
  await ask({ text: "/job paint it blue" }, says("Where should I do it?"), "a job asks for its project")
  await ask({ data: pressed("shop") }, says("npm test"), "Claude Code starts, and a command asks on the phone")
  say(readFileSync(join(project, "a.txt"), "utf8") === "after", "it has changed a file")
  await ask({ data: pressed("Allow") }, says("paint it blue 1 true true true false"), "the answer comes: the job, its mark, no deleting, a harmless command, the yes from the phone")
  await ask({ data: pressed("Go on") }, says("Write what comes next"), "it can go on"); await ask({ text: "and red" }, says("npm test"), "with the next wish"); await ask({ data: pressed("Refuse") }, says("and red 1 true true false true"), "a no from the phone holds, and the session goes on")
  const edited = part => one => one.method === "editMessageText" && one.body.text.includes(part)
  await ask({ data: pressed("Go on") }, says("Write what comes next"), "once more"); await ask({ text: "a risky one" }, says("npm test"), "a job that wants more")
  await ask({ data: pressed("Allow") }, says("It goes out of the project: /c/Windows/win.ini"), "the phone says that a command leaves the project"); say(texts().at(-1).includes("It goes to the internet: example.com"), "and that it goes to the internet")
  await ask({ data: pressed("Allow") }, edited("Read the warnings once more"), "a risky command needs a second yes"); await ask({ data: pressed("Yes, allow it") }, says("cannot be allowed from the phone"), "a look at a password cannot be allowed")
  const only = said.findLast(one => one.body?.text?.includes("cannot be allowed")).body.reply_markup.inline_keyboard.flat(); say(only.length === 1 && only[0].text === "Refuse", "there is only a no")
  await ask({ data: only[0].callback_data.replace("no:", "sure:") }, says("a risky one 1 true true true true true false"), "and a forged yes is a no too")
  writeFileSync(join(project, "keep.txt"), "mine too")
  await ask({ data: pressed("Undo") }, says("back to how it was"), "undo asks first"); await ask({ data: pressed("Yes, undo") }, one => one.method === "editMessageText" && one.body.text.includes("What was there in between"), "it is undone")
  say(readFileSync(join(project, "keep.txt"), "utf8") === "mine" && existsSync(join(home, "Kavra/undone")) && readdirSync(join(home, "Kavra/undone"), { recursive: true }).some(name => name.endsWith("keep.txt")), "and nothing is lost")

  // The live screen, as Telegram's browser would open it.
  const place = () => said.findLast(one => JSON.stringify(one.body?.reply_markup ?? "").includes("web_app"))?.body.reply_markup.inline_keyboard[0][0].web_app.url
  await ask({ text: "Live screen" }, says("The live screen is ready"), "the live screen opens"); const link = place(), port = new URL(link).port
  say(/^http:\/\/127\.0\.0\.1:\d+\/[0-9a-f]{32}$/.test(link), "behind an address that nobody can guess"); say((await fetch(`http://127.0.0.1:${port}/`)).status === 404 && (await fetch(link + "x")).status === 404, "and nothing else is there")
  const talk = hello => new Promise(done => { const line = new WebSocket(link.replace("http", "ws") + "/line"), got = []; line.onopen = () => line.send(JSON.stringify({ hello })); line.onmessage = event => { got.push(event.data); line.close() }; line.onclose = () => done(got.length); setTimeout(() => line.close(), 4000) })
  const stranger = generateKeyPairSync("ed25519").privateKey
  say(await talk("") === 0 && await talk(opened(22)) === 0 && await talk(opened(11, Date.now() / 1000 - 4000)) === 0 && await talk(opened(11, undefined, stranger)) === 0, "no name, another person, an old visit and a false signature see nothing")
  const { chromium } = createRequire(new URL("../windows/check/check.mjs", import.meta.url))("playwright-core")
  const browser = await chromium.launch({ channel: "msedge" }), page = await browser.newPage({ viewport: { width: 390, height: 780 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true })
  page.on("pageerror", trouble => say(false, "page: " + trouble.message))
  await page.route("https://telegram.org/**", route => route.fulfill({ contentType: "text/javascript", body: `window.Telegram = { WebApp: { initData: ${JSON.stringify(opened(11))}, ready() {}, expand() {}, onEvent() {}, isVersionAtLeast: () => false } }` }))
  await page.goto(link)
  const seen = await page.waitForFunction(() => typeof picture !== "undefined" && picture && wide > 0, null, { timeout: 20000 }).then(() => true, () => false)
  say(seen, "the phone sees the screen"); await nap(1500); mkdirSync("../windows/photos", { recursive: true }); await page.screenshot({ path: "../windows/photos/live-phone.png" })
  say(await page.evaluate(() => { const dots = pen.getImageData(0, 0, film.width, film.height).data; return new Set(Array.from({ length: 4000 }, (_, at) => { const spot = Math.floor(at * dots.length / 16000) * 4; return dots[spot] + "," + dots[spot + 1] + "," + dots[spot + 2] })).size }) > 20, "and it is a real picture")
  await page.evaluate(() => { window.count = 0; window.kinds = {}; const old = frame; frame = data => { count++; const kind = new Uint8Array(data)[0]; kinds[kind] = (kinds[kind] ?? 0) + 1; old(data) } })
  const moved = await page.evaluate(async () => { const spots = []; const old = follow; follow = to => { spots.push(to); old(to) }; for (let at = 0; at < 100; at++) { send({ move: [.2 + at * .006, .3] }); await new Promise(done => setTimeout(done, 50)) } return { spots: spots.length, last: spots.at(-1), count, kinds } })
  say(moved.spots > 90 && Math.abs(moved.last[0] - .794) < .01 && Math.abs(moved.last[1] - .3) < .01, `the finger moves the mouse to ${moved.last}`)
  say(moved.count > 30 && moved.kinds[2] > 20, `a film, ${(moved.count / 5).toFixed(0)} pictures a second: ${JSON.stringify(moved.kinds)}`)
  await ask({ data: pressed("Close it") }, one => one.method === "editMessageText" && one.body.text.includes("is closed"), "it can be closed from the phone")
  say(await fetch(link).then(() => false, () => true), "and then the way in is gone"); await browser.close()
}
{ const boss = { id: 77, first_name: "Boss", language_code: "en" }; await tell(boss, { text: "/owner" }); await tell(boss, { text: "/stats" }); const numbers = last("sendMessage").body.text; say(/Today: 1 \((Mac|Windows) 1\)/.test(numbers), "this computer was counted once: " + numbers.split("\n")[2]) }
app.kill(); await end()
