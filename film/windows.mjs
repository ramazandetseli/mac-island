// Films the real app on a real Windows desktop: node windows.mjs <kavra.exe> <folder> <en|tr>
import { spawn, spawnSync } from "node:child_process"
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { createInterface } from "node:readline"
import { generateKeyPairSync, sign } from "node:crypto"
import { createRequire } from "node:module"
import { join, resolve } from "node:path"
import { tmpdir } from "node:os"
import { base, last, nap, relay, said, tell, until } from "../relay/stage.mjs"

const [program, out, language] = [resolve(process.argv[2]), resolve(process.argv[3]), process.argv[4]], tr = language === "tr", say = (en, local) => tr ? local : en
mkdirSync(out, { recursive: true })
const home = join(tmpdir(), "film-" + language), shop = join(home, say("shop", "magaza"))
rmSync(home, { recursive: true, force: true })
for (const place of [shop, join(home, say("blog", "blog")), join(home, "bin"), join(home, ".claude/projects/shop"), join(home, "Kavra")]) mkdirSync(place, { recursive: true })
const ago = time => new Date(Date.now() - time * 1000).toISOString()
const line = (type, time, message, cwd = shop, id = "a") => JSON.stringify({ type, timestamp: ago(time), sessionId: id, cwd, requestId: id + time, message }) + "\n"
const answer = (time, tokens, cwd, id) => line("assistant", time, { id: "m" + id + time, stop_reason: "end_turn", content: [], usage: { input_tokens: tokens, output_tokens: Math.round(tokens / 9) } }, cwd, id)
const works = [[say("Add a discount code box to the cart", "Sepete indirim kodu kutusu ekle"), shop, 900], [say("Make the menu fit on a phone", "Menüyü telefona sığdır"), join(home, "blog"), 9000], [say("Find the bug on the login page", "Giriş sayfasındaki hatayı bul"), shop, 80000]]
const past = [6, 5, 4, 3, 2, 1].map((day, at) => line("user", day * 86400, { content: "x" }, shop, "past") + answer(day * 86400 - 9, [300, 700, 250, 900, 650, 1100][at] * 1000, shop, "past")).join("")
works.forEach(([text, cwd, time], at) => writeFileSync(join(home, `.claude/projects/shop/w${at}.jsonl`), (at === 2 ? past : "") + line("user", time, { content: text }, cwd, "w" + at) + answer(time - 60, 420000 - at * 100000, cwd, "w" + at)))
writeFileSync(join(home, "bin/claude.cmd"), "@echo Current session: 36%% used, resets 11pm (UTC)\r\n@echo Current week (all models): 23%% used, resets 11pm (UTC)\r\n")
writeFileSync(join(home, ".claude/settings.json"), "{}")
writeFileSync(join(home, "Kavra/settings.json"), JSON.stringify({ language, welcome: false, taskbar: true, tour: 0, edition: 3, season: false, door: true, updates: false, market: false }))
const seal = generateKeyPairSync("ed25519"), raw = seal.publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("hex")
const env = { ...process.env, USERPROFILE: home, KAVRA_HOME: home, PATH: join(home, "bin") + ";" + process.env.PATH, KAVRA_CHECK_PORT: "9333", KAVRA_BATTERY: "82", KAVRA_AIR: say("Home|Office|Guest|Cafe|eduroam", "Ev|Okul|Misafir|Kafe|eduroam"), KAVRA_RELAY: base, KAVRA_SEAL: raw }

const mouse = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", new URL("hand.ps1", import.meta.url).pathname.slice(1)], { stdio: ["pipe", "pipe", "inherit"] }), heard = [], waits = []
createInterface({ input: mouse.stdout }).on("line", text => { const done = waits.shift(); done ? done(text) : heard.push(text) })
const hand = (...words) => new Promise(done => { waits.push(done); mouse.stdin.write(words.join("|") + "\n") })
const state = () => { for (let left = 30; left; left--) try { return JSON.parse(readFileSync(join(home, "Kavra/state.json"), "utf8")) } catch { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 30) } return {} }
const is = async (test, what, time = 15000) => { for (const end = Date.now() + time; Date.now() < end; await nap(100)) { const found = test(state()); if (found) return found } console.log("::warning::not there: " + what); return null }
const item = key => state().items?.find(item => item.key === key) ?? state().items?.find(item => item.key.includes(key))
const spot = (where, name) => { const all = where === "find" ? state().find?.spots : state()[where]; return all?.find(spot => spot.name.includes(name))?.at }
const glide = (at, time = 700) => hand("glide", Math.round(at[0]), Math.round(at[1]), time)
const click = async () => { await hand("down"); await nap(70); await hand("up"); await nap(120) }
// The icons grow under the way there, so the hand corrects itself like an eye does.
const reach = async (find, time = 700) => { await glide(find(), time); await nap(350); const now = find(); if (now) await glide(now, 160); await nap(250) }

await fetch(base)
console.log(spawnSync("powershell", ["-NoProfile", "-Command", "Set-DisplayResolution -Width 1280 -Height 800 -Force"], { encoding: "utf8" }).stderr?.slice(0, 200))
await nap(2500); const [wide, high] = (await hand("size")).split(" ").map(Number); console.log("screen", wide, high)
spawnSync("powershell", ["-NoProfile", "-Command", "Get-ChildItem \"$env:PUBLIC/Desktop\",\"$env:USERPROFILE/Desktop\" -Filter *.lnk | Remove-Item -Force; Get-ChildItem \"$env:ProgramData/Microsoft/Windows/Start Menu/Programs\",\"$env:APPDATA/Microsoft/Windows/Start Menu/Programs\" -Recurse -Include Python*,IDLE*,R*,Blend*,*Private*,*MozillaMaint* | Remove-Item -Force -Recurse"]); await hand("wall", resolve("wall.png")); await hand("clear"); await hand("shut", "System Properties"); await nap(1500)
spawnSync("taskkill", ["/F", "/FI", "IMAGENAME eq SystemProperties*"]); await hand("shut", "Performance Options"); await hand("shut", "System Properties"); await nap(800)
spawnSync("taskkill", ["/IM", "notepad.exe", "/F"]); const notes = spawn("notepad.exe", { detached: true, stdio: "ignore" }); notes.unref(); await nap(2500); await hand("clear"); await nap(800)
const kavra = spawn(program, { env, stdio: "ignore" }); await is(now => now.pill?.join().includes("64"), "the limit", 60000); await nap(4000); await hand("glide", wide * .5, high * .45, 200); await nap(1200)

const scene = async (name, act) => {
  const film = spawn("ffmpeg", ["-y", "-loglevel", "error", "-f", "gdigrab", "-framerate", "30", "-draw_mouse", "1", "-i", "desktop", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "8", "-pix_fmt", "yuv444p", join(out, `${name}-${language}.mkv`)], { stdio: ["pipe", "inherit", "inherit"] })
  await hand("shut", "Performance Options"); await nap(1300); try { await act() } catch (trouble) { console.log("::warning::" + name + ": " + trouble.stack) } await nap(900)
  film.stdin.write("q"); await new Promise(done => film.on("exit", done)); await hand("glide", wide * .5, high * .45, 200); await nap(900)
}
await scene("bar", async () => {
  const row = state().items.filter(item => item.key.includes(":")); await glide(row[0].at, 800); await nap(200); await glide(row.at(-1).at, 1500); await nap(200)
  await reach(() => item("island").at, 600); await click(); await is(now => now.rise === 1, "the panel"); await nap(900)
  await glide(state().panel.filter(spot => spot.name === "work")[0].at, 600); await nap(1000); await glide(state().panel.filter(spot => spot.name === "work")[1].at, 500); await nap(1300); await glide([wide * .5, high * .3], 600); await click()
})
await scene("search", async () => {
  await hand("key", 0x5B); await is(now => now.find, "the search"); await nap(1100); await hand("type", say("note", "not")); await nap(1300); await hand("keys", "{BACKSPACE 9}"); await nap(300); await hand("type", "1250*18"); await nap(1400); await hand("keys", "{ESC}"); await nap(200); await hand("keys", "{ESC}")
})
await hand("clear"); await nap(1500)
const near = by => { const { at: [x, y], wide } = item("tray"); return [x - wide / 2 + by, y] }
await scene("quick", async () => {
  if (state().tray[1] !== null) {
    await reach(() => near(34)); await click(); await is(now => now.quick?.some(spot => spot.name === "volume"), "the volume"); await nap(900)
    const [x, y] = spot("quick", "volume"); await glide([x + 90, y], 500); await hand("down"); await glide([x - 55, y], 900); await glide([x + 20, y], 700); await hand("up"); await nap(700)
  }
  await reach(() => near(10)); await click(); await is(now => now.quick?.some(spot => spot.name.startsWith("air ")), "the networks"); await nap(900)
  await glide(state().quick.filter(spot => spot.name.startsWith("air "))[2].at, 500); await click(); await is(now => now.quick?.some(spot => spot.name === "join"), "the password"); await nap(400); await hand("type", "guzelbirsifre"); await nap(900); await hand("keys", "{ESC}")
})
const ask = (input, tool = "Bash") => { const hook = spawn(program, ["--door"], { env, stdio: ["pipe", "ignore", "ignore"] }); hook.stdin.end(JSON.stringify({ tool_name: tool, cwd: shop, transcript_path: join(home, "log.jsonl"), tool_input: input })); return hook }
await scene("ask", async () => {
  ask({ command: "npm install stripe && npm run build", description: say("Add the payment library and build the shop", "Ödeme kütüphanesini ekle ve mağazayı derle") }); await is(now => now.ask && now.rise === 1, "the question"); await nap(1700)
  await glide(spot("panel", "allow"), 800); await nap(300); await click(); await is(now => !now.ask, "allowed"); await nap(900)
  ask({ questions: [{ question: say("Where should the discount code go?", "İndirim kodu nerede dursun?"), multiSelect: false, options: [{ label: say("In the cart", "Sepette"), description: say("People see it before they pay", "Ödemeden önce görülür") }, { label: say("On the payment page", "Ödeme sayfasında"), description: say("One step less in the cart", "Sepette bir adım az") }] }] }, "AskUserQuestion")
  await is(now => now.panel?.some(spot => spot.name === "option") && now.rise === 1, "a question with answers"); await nap(1500); await glide(spot("panel", "option"), 700); await nap(300); await click(); await nap(400); const chosen = spot("panel", "chosen"); if (chosen) { await glide(chosen, 400); await click() } await nap(700)
})
// The phone: the same page that Telegram opens, in a window as big as a phone.
kavra.kill(); await nap(1500); const ann = { id: 11, first_name: "Ann", language_code: language }
const pair = spawn(program, ["--pair"], { env, stdio: ["ignore", "pipe", "ignore"] }); let words = ""; pair.stdout.on("data", part => words += part); await until(() => words.includes("start="), 40000)
await tell(ann, { text: "/start " + words.trim().split("start=")[1] }); await nap(3000); pair.kill(); await nap(1500)
const file = join(home, "Kavra/phone.json"); writeFileSync(file, JSON.stringify({ ...JSON.parse(readFileSync(file, "utf8")), full: true })); const app = spawn(program, { env, stdio: "ignore" }); await is(now => now.items?.length, "again", 40000); await nap(9000)
await tell(ann, { text: say("Live screen", "Canlı ekran") }); await until(() => JSON.stringify(said).includes("web_app"), 20000)
const link = said.findLast(one => JSON.stringify(one.body?.reply_markup ?? "").includes("web_app"))?.body.reply_markup.inline_keyboard[0][0].web_app.url
if (link) {
  const opened = () => { const fields = { auth_date: String(Math.floor(Date.now() / 1000)), query_id: "AA", user: JSON.stringify({ id: 11, first_name: "Ann" }) }, text = "123456789:WebAppData\n" + Object.keys(fields).sort().map(name => `${name}=${fields[name]}`).join("\n"); return new URLSearchParams({ ...fields, signature: sign(null, Buffer.from(text), seal.privateKey).toString("base64url"), hash: "0".repeat(64) }).toString() }
  const { chromium } = createRequire(new URL("../windows/check/check.mjs", import.meta.url))("playwright-core")
  await reach(() => item("notepad").at, 500); await click(); await nap(1500); await hand("glide", wide * .5, high * .3, 300)
  const browser = await chromium.launch({ channel: "msedge" }), page = await browser.newPage({ viewport: { width: 400, height: 660 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true })
  await page.route("https://telegram.org/**", route => route.fulfill({ contentType: "text/javascript", body: `window.Telegram = { WebApp: { initData: ${JSON.stringify(opened())}, ready() {}, expand() {}, onEvent() {}, isVersionAtLeast: () => false } }` }))
  await page.goto(link); const seen = await page.waitForFunction(() => typeof picture !== "undefined" && picture && wide > 0, null, { timeout: 25000 }).then(() => true, () => false); console.log("live", seen); await nap(1500)
  const shots = join(out, "live-" + language); mkdirSync(shots, { recursive: true }); let count = 0, on = true
  const shooting = (async () => { const begin = Date.now(); while (on) { await page.screenshot({ path: join(shots, `${String(count++).padStart(4, "0")}.jpg`), type: "jpeg", quality: 92 }) } writeFileSync(join(shots, "rate.txt"), String(count / ((Date.now() - begin) / 1000))) })()
  const place = (x, y) => page.evaluate(([x, y]) => { const box = film.getBoundingClientRect(), wideNow = box.width, highNow = box.width * high / wide; return [box.left + x * wideNow, box.top + (box.height - highNow) / 2 + y * highNow] }, [x, y])
  try {
    await nap(1200); const island = item("island").at; let at = await place(island[0] / wide, island[1] / high); console.log("tap", at); await page.touchscreen.tap(...at); await nap(2600)
    at = await place(.5, .25); await page.touchscreen.tap(...at); await nap(1000); await page.locator("#board").click(); await nap(1200)
    for (const letter of say("Written from my phone", "Telefonumdan yazdım")) { await page.keyboard.insertText(letter); await nap(40) }
    await nap(500); await page.locator("#put").click(); await nap(2600)
  } catch (trouble) { console.log("::warning::live: " + trouble.stack) }
  on = false; await shooting; await browser.close()
}
app.kill(); mouse.stdin.end(); await relay.close(); process.exit()
