// A small Telegram and the real relay on this computer, for the tests.
import { createServer } from "node:http"
import { createHash } from "node:crypto"
import { createTestHarness } from "wrangler"

export const KEY = "123456789:abcdefghijklmnopqrstuvwxyzABCDEFGHI"
export const stage = { message: 100, hook: null, short: "", commands: [], bad: 0 }
export const say = (good, text) => { console.log((good ? "ok   " : "FAIL ") + text); if (!good) stage.bad++ }
export const nap = time => new Promise(done => setTimeout(done, time))
export const until = async (test, time = 4000) => { for (const end = Date.now() + time; Date.now() < end; await nap(20)) if (test()) return true; return false }

export const said = []
const server = createServer(async (request, answer) => {
  const parts = []; for await (const part of request) parts.push(part)
  const raw = Buffer.concat(parts), [, bot, method] = request.url.split("/"), send = result => answer.end(JSON.stringify({ ok: true, result }))
  if (request.url === `/file/bot${KEY}/voice/a%20b.oga`) return answer.end("a voice")
  if (request.url === "/releases") return answer.end(JSON.stringify([{ assets: [{ name: "Kavra-mac.dmg", download_count: 4 }, { name: "Kavra-windows.exe", download_count: 7 }] }, { assets: [{ name: "Kavra-windows.exe", download_count: 1 }] }]))
  if (bot !== "bot" + KEY) { answer.statusCode = 401; return answer.end('{"ok":false,"error_code":401}') }
  const type = request.headers["content-type"] ?? "", body = type.startsWith("application/json") ? JSON.parse(raw) : raw.toString("latin1")
  said.push({ method, body, type })
  if (method === "getMe") return send({ id: 123456789, username: "KavraTestBot" })
  if (method === "getWebhookInfo") return send({ url: stage.hook?.url ?? "" })
  if (method === "setWebhook") { stage.hook = body; return send(true) }
  if (method === "getMyShortDescription") return send({ short_description: stage.short })
  if (method === "setMyShortDescription" && !body.language_code) stage.short = body.short_description
  if (method === "getMyCommands") return send(stage.commands)
  if (method === "setMyCommands" && !body.language_code && !body.scope) stage.commands = body.commands
  if (method === "getFile") return send({ file_path: "voice/a b.oga" })
  send(method.startsWith("send") ? { message_id: ++stage.message } : true)
}).listen(0, "127.0.0.1")
await new Promise(done => server.on("listening", done))

/// The person 77 runs this bot.
const ownerCode = chat => createHash("sha256").update(`kavra owner ${KEY} ${chat}`).digest("base64url").slice(0, 20)
export const relay = createTestHarness({ workers: [{ configPath: new URL("./wrangler.jsonc", import.meta.url), vars: { TELEGRAM: `http://127.0.0.1:${server.address().port}`, GITHUB: `http://127.0.0.1:${server.address().port}/releases`, OWNER: ownerCode(77) }, secrets: { BOT_KEY: KEY } }] })
export const base = (await relay.listen()).url.origin

let count = 1000
/// Someone writes in Telegram, or presses a button there.
export const tell = async (person, more, word = stage.hook.secret_token) => fetch(base + "/hook", { method: "POST", headers: { "X-Telegram-Bot-Api-Secret-Token": word }, body: JSON.stringify({ update_id: more.update ?? ++count, ...(more.data ? { callback_query: { id: "q" + count, from: person, data: more.data, message: { message_id: 5, chat: { id: person.id, type: "private" } } } } : { message: { message_id: ++stage.message, from: person, chat: { id: person.id, type: more.group ? "group" : "private" }, date: Math.floor(Date.now() / 1000), ...more } }) }) })
export const last = method => said.findLast(one => one.method === method)
export const end = async () => { console.log(stage.bad ? `${stage.bad} FAILED` : "ALL OK"); await relay.close(); server.close(); process.exit(stage.bad ? 1 : 0) }
