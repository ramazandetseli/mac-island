// Connects the built app to the relay like a person does: node play.mjs <Kavra>
import { spawn } from "node:child_process"
import { base, end, last, nap, said, say, stage, tell, until } from "./stage.mjs"

const program = process.argv[2], ann = { id: 11, first_name: "Ann", language_code: "en" }
await fetch(base)
const start = (...more) => {
  const app = spawn(program, [...more, "-toured", "YES", "-AppleLanguages", "(en)", "-relay", base], { env: { ...process.env, KAVRA_RELAY: base }, stdio: ["ignore", "pipe", "ignore"] })
  app.words = ""; app.stdout.on("data", part => app.words += part); return app
}
const texts = () => said.filter(one => one.method === "sendMessage").map(one => one.body.text)
const ask = async (more, wanted, title) => { const from = said.length; await tell(ann, more); const found = await until(() => said.slice(from).some(wanted), 15000); say(found, `${title}: ${JSON.stringify(said.slice(from).map(one => one.body.text ?? one.method)).slice(0, 300)}`) }
const says = part => one => one.method === "sendMessage" && one.body.chat_id === 11 && one.body.text.includes(part)

let app = start("--pair")
say(await until(() => /t\.me\/KavraTestBot\?start=[\w-]{48}/.test(app.words), 40000), "the app asks for a link: " + app.words.trim().slice(0, 40))
await ask({ text: "/start " + app.words.trim().split("start=")[1] }, says("Connected"), "it welcomes its person")
const keys = last("sendMessage")?.body.reply_markup?.keyboard?.flat().map(key => key.text) ?? []; say(keys.includes("Status") && keys.includes("My week"), "with buttons: " + keys)
await ask({ text: "Status" }, one => one.method === "sendMessage", "it says how the computer is")
await ask({ text: "My week" }, one => one.method === "sendPhoto" || says("7 days")(one), "it sends the week")
await ask({ text: "Photo of the screen" }, says("may only look"), "the screen is closed at first")
if (process.platform === "darwin") await ask({ text: "/job delete everything" }, says("may only look"), "and so are jobs")
app.kill(); await nap(1500)
await ask({ text: "Status" }, says("is off"), "the relay says when the app is closed")
app = start(); await nap(9000)
await ask({ text: "Status" }, one => one.method === "sendMessage" && !one.body.text.includes("is off"), "after a new start it is still connected")
app.kill(); await end()
