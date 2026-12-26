"""Films the real app on a real Mac desktop: python3 mac.py <Kavra> <folder> <en|tr>"""
import json, os, pathlib, shutil, subprocess, sys, time
from datetime import datetime, timedelta, timezone

program, out, language = sys.argv[1], pathlib.Path(sys.argv[2]).resolve(), sys.argv[3]
out.mkdir(parents=True, exist_ok=True); tr = language == "tr"; home = pathlib.Path.home()
say = lambda en, local: local if tr else en
door = home / "Library/Application Support/Kavra/door"
projects = home / ".claude/projects/shop"; shutil.rmtree(projects, ignore_errors=True); projects.mkdir(parents=True)
shop = home / say("shop", "magaza"); blog = home / "blog"; shop.mkdir(exist_ok=True); blog.mkdir(exist_ok=True)
ago = lambda seconds: (datetime.now(timezone.utc) - timedelta(seconds=seconds)).strftime("%Y-%m-%dT%H:%M:%S.000Z")
row = lambda kind, seconds, message, cwd=shop, id="a": json.dumps({"type": kind, "timestamp": ago(seconds), "sessionId": id, "cwd": str(cwd), "requestId": f"{id}{seconds}", "message": message}) + "\n"
answer = lambda seconds, tokens, cwd=shop, id="a": row("assistant", seconds, {"id": f"m{id}{seconds}", "stop_reason": "end_turn", "content": [], "usage": {"input_tokens": tokens, "output_tokens": tokens // 9}}, cwd, id)
works = [(say("Add a discount code box to the cart", "Sepete indirim kodu kutusu ekle"), shop, 900), (say("Make the menu fit on a phone", "Menüyü telefona sığdır"), blog, 9000), (say("Find the bug on the login page", "Giriş sayfasındaki hatayı bul"), shop, 80000)]
for at, tokens in enumerate([300, 700, 250, 900, 650, 1100]): (projects / f"o{at}.jsonl").write_text(row("user", (6 - at) * 86400, {"content": "x"}, id=f"o{at}").replace('"x"', '""') + answer((6 - at) * 86400 - 9, tokens * 1000, id=f"o{at}"))
for at, (text, cwd, seconds) in enumerate(works): (projects / f"w{at}.jsonl").write_text(row("user", seconds, {"content": text}, cwd, f"w{at}") + answer(seconds - 60, 420000 - at * 100000, cwd, f"w{at}"))
tools = home / "film-bin"; tools.mkdir(exist_ok=True); claude = tools / "claude"
claude.write_text("#!/bin/sh\necho 'Current session: 36% used, resets 11pm (UTC)'\necho 'Current week (all models): 23% used, resets 11pm (UTC)'\n"); claude.chmod(0o755)
for name in [".zprofile", ".zshrc", ".bash_profile"]:
    with (home / name).open("a") as file: file.write(f'\nexport PATH="{tools}:$PATH"\n')

mouse = pathlib.Path("/tmp/mouse.js"); mouse.write_text("""
ObjC.import('CoreGraphics'); ObjC.import('stdlib')
function run(words) {
  const [x, y, time, press] = words.map(Number), from = $.CGEventGetLocation($.CGEventCreate($())), begin = Date.now()
  const go = (x, y) => $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent($(), $.kCGEventMouseMoved, { x, y }, 0))
  while (Date.now() - begin < time) { let t = (Date.now() - begin) / time; t = t * t * (3 - 2 * t); const at = [from.x + (x - from.x) * t, from.y + (y - from.y) * t]; $.CGWarpMouseCursorPosition({ x: at[0], y: at[1] }); go(...at); delay(0.008) }
  $.CGWarpMouseCursorPosition({ x, y }); go(x, y)
  if (press) for (const kind of [$.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) { delay(0.09); $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent($(), kind, { x, y }, 0)) }
}""")
glide = lambda x, y, time=700, press=0: subprocess.run(["osascript", "-l", "JavaScript", str(mouse), *map(str, [int(x), int(y), time, press])], check=False)
wall = pathlib.Path("wall.png").resolve(); subprocess.run(["osascript", "-e", f'tell application "System Events" to tell every desktop to set picture to "{wall}"'], check=False)
subprocess.run(["defaults", "write", "com.apple.dock", "autohide", "-bool", "true"]); subprocess.run(["killall", "Dock"]); time.sleep(3)
for key in ["season", "updates", "counted"]: subprocess.run(["defaults", "write", "com.ramazan.kavra", key, "-bool", "false"])
print(subprocess.run("brew install displayplacer >/dev/null 2>&1; displayplacer list | head -60", shell=True, capture_output=True, text=True).stdout)
for mode in ["1440x900", "1470x956", "1280x800", "1680x1050", "1280x720"]:
    done = subprocess.run(f"id=$(displayplacer list | awk '/Persistent screen id/{{print $4; exit}}'); displayplacer \"id:$id res:{mode} scaling:on\" || displayplacer \"id:$id res:{mode} scaling:off\"", shell=True, capture_output=True, text=True); print(mode, done.returncode, done.stdout[-200:], done.stderr[-200:])
    if done.returncode == 0: break
time.sleep(4)
words = ["-door", "YES", "-toured", "YES", "-language", language, "-AppleLanguages", f"({language})"]
app = subprocess.Popen([program, *words]); time.sleep(25)
size = subprocess.run(["osascript", "-e", 'tell application "Finder" to get bounds of window of desktop'], capture_output=True, text=True).stdout.strip(); print("screen", size)
wide = int(size.split(",")[2]) if "," in size else 1024
print(subprocess.run(["ffmpeg", "-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""], capture_output=True, text=True).stderr[:900])

def scene(name, act):
    film = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", "-f", "avfoundation", "-capture_cursor", "1", "-framerate", "30", "-i", "Capture screen 0:none", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "8", str(out / f"{name}-{language}.mkv")], stdin=subprocess.PIPE)
    time.sleep(2.5)
    try: act()
    except Exception as trouble: print(f"::warning::{name}: {trouble!r}")
    time.sleep(1); film.stdin.write(b"q"); film.stdin.flush()
    try: film.wait(20)
    except subprocess.TimeoutExpired: film.kill()

def look(name): subprocess.run(["screencapture", "-x", str(out / f"{name}-{language}.png")])
def home_scene():
    glide(wide * .62, 420, 300); time.sleep(.8); glide(wide / 2, 10, 900); time.sleep(2.2); look("panel")
    glide(wide / 2 - 160, 90, 600); time.sleep(1.2); glide(wide / 2 + 150, 100, 700); time.sleep(1.5); glide(wide * .7, 480, 800); time.sleep(1.5)
def ask(tool, more):
    hook = subprocess.Popen([program, "--door"], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL); hook.stdin.write(json.dumps({"tool_name": tool, "cwd": str(shop), "transcript_path": "", "tool_input": more}).encode()); hook.stdin.close(); return hook
def ask_scene():
    glide(wide * .7, 480, 200); hook = ask("Bash", {"command": "npm install stripe && npm run build", "description": say("Add the payment library and build the shop", "Ödeme kütüphanesini ekle ve mağazayı derle")}); time.sleep(2.6); look("ask")
    glide(wide / 2 - 220, 161, 900, 1); time.sleep(1.6); print("allowed", hook.poll())
    for file in door.glob("*.json"): file.with_suffix(".answer").write_text('{"allow": true}')
    time.sleep(1.2); hook = ask("AskUserQuestion", {"questions": [{"question": say("Where should the discount code go?", "İndirim kodu nerede dursun?"), "header": "x", "multiSelect": False, "options": [{"label": say("In the cart", "Sepette"), "description": say("People see it before they pay", "Ödemeden önce görülür")}, {"label": say("On the payment page", "Ödeme sayfasında"), "description": say("One step less in the cart", "Sepette bir adım az")}]}]}); time.sleep(2.4); look("question")
    glide(wide / 2 - 60, 98, 800, 1); time.sleep(1.8); print("answered", hook.poll()); glide(wide * .7, 480, 500)
scene("panel", home_scene); scene("ask", ask_scene)
app.terminate()
