// Connects the built app to the relay like a person does: node play.mjs <Kavra>
import { spawn } from "node:child_process"
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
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
say({ type: "result", subtype: "success", result: [goal, process.env.KAVRA_JOB, looked.includes("deny"), free === "", allowed.includes('"allow"'), words.includes("--resume")].join(" ") })
`)
  Object.assign(more, { USERPROFILE: home, KAVRA_HOME: home, PATH: join(home, "bin") + ";" + process.env.PATH })
}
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
if (windows) await ask({ text: "Live screen" }, says("only on a Mac"), "Windows says what only a Mac has")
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
  writeFileSync(join(project, "keep.txt"), "mine too")
  await ask({ data: pressed("Undo") }, says("back to how it was"), "undo asks first"); await ask({ data: pressed("Yes, undo") }, one => one.method === "editMessageText" && one.body.text.includes("What was there in between"), "it is undone")
  say(readFileSync(join(project, "keep.txt"), "utf8") === "mine" && existsSync(join(home, "Kavra/undone")) && readdirSync(join(home, "Kavra/undone"), { recursive: true }).some(name => name.endsWith("keep.txt")), "and nothing is lost")
}
app.kill(); await end()
