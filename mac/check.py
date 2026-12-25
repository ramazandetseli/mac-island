"""Uses the built app like Claude Code does: python3 check.py <Kavra> <folder for the photos>"""
import json, os, pathlib, subprocess, sys, time

program, out = sys.argv[1], pathlib.Path(sys.argv[2]).resolve()
out.mkdir(parents=True, exist_ok=True)
door = pathlib.Path.home() / "Library/Application Support/Kavra/door"
report, bad = out / "report.txt", 0

def say(good, text):
    global bad
    bad += not good
    line = ("ok   " if good else "FAIL ") + text
    print(line if good else "::error title=FAIL::" + line, flush=True)
    with report.open("a") as file: file.write("\n" + line)

def until(test, time_out=10):
    end = time.time() + time_out
    while time.time() < end:
        if test(): return True
        time.sleep(0.1)
    return False

def ask(command="npm run build", tool="Bash", transcript="", env=None, **more):
    data = {"tool_name": tool, "cwd": "/x/shop", "transcript_path": str(transcript), "tool_input": more or {"command": command, "description": "Build the shop"}}
    hook = subprocess.Popen([program, "--door"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={**os.environ, **(env or {})})
    hook.stdin.write(json.dumps(data).encode()); hook.stdin.close()
    return hook

def asked(): return [file for file in door.glob("*.json")]
def answer(value): asked()[0].with_suffix(".answer").write_text(json.dumps(value))
def ended(hook, time_out=8):
    try: hook.wait(time_out)
    except subprocess.TimeoutExpired: return None
    return hook.stdout.read().decode()
def photo(name): subprocess.run(["screencapture", "-x", str(out / name)])

subprocess.run([program, "--demo", str(out), "-AppleLanguages", "(en)"], check=True)
bad += report.read_text().count("FAIL")
say(ended(ask()) == "", "without Kavra the question stays in the terminal")
app = subprocess.Popen([program, "-door", "YES", "-toured", "YES", "-AppleLanguages", "(en)"])
say(until((door / "here").exists, 20), "Kavra waits for questions")
time.sleep(2)

hook = ask(); say(until(asked), "a question arrives"); time.sleep(2); photo("door.png"); answer({"allow": True})
said = ended(hook); say('"behavior":"allow"' in (said or ""), f"allowed: {said}"); say(not asked(), "and it is cleared away")
hook = ask(); until(asked); answer({"allow": False}); say('"behavior":"deny"' in (ended(hook) or ""), "refused")
hook = ask(); until(asked); answer({}); say(ended(hook) == "", "left to the terminal")
questions = [{"question": "Which one?", "header": "One", "multiSelect": False, "options": [{"label": "A", "description": ""}, {"label": "B", "description": ""}]}]
hook = ask(tool="AskUserQuestion", questions=questions); until(asked); answer({"answers": {"Which one?": "B"}})
said = json.loads(ended(hook) or "{}").get("hookSpecificOutput", {}).get("decision", {}); say(said.get("updatedInput") == {"questions": questions, "answers": {"Which one?": "B"}}, f"a question is answered: {said}")
say(ended(ask(env={"KAVRA_JOB": "1"}), 3) == "", "a job from the phone does not ask here")

log = out / "log.jsonl"
row = lambda kind, part: json.dumps({"type": kind, "message": {"content": [part]}}) + "\n"
log.write_text(row("assistant", {"type": "tool_use", "name": "Edit", "id": "t1", "input": {"file_path": "/x/a.js", "old_string": "a", "new_string": "b"}}))
hook = ask(tool="Edit", transcript=log, file_path="/x/a.js", old_string="a", new_string="b"); until(asked); time.sleep(2.5); say(hook.poll() is None, "a question stays while nobody answers")
with log.open("a") as file: file.write(row("user", {"type": "tool_result", "tool_use_id": "t1", "content": "ok"}))
say(ended(hook) == "" and not asked(), "an answer in the terminal closes it here")
hook = ask("sleep 6 && echo 'it works'"); until(asked); time.sleep(1); other = subprocess.Popen(["/bin/sleep", "6"]); time.sleep(3); say(hook.poll() is None, "another program of Claude Code does not close it")
command = subprocess.Popen(["/bin/zsh", "-c", "true && eval 'sleep 6 && echo '\"'\"'it works'\"'\"''"]); say(ended(hook, 5) == "", "a command allowed in the terminal closes it too"); command.kill()
hook = ask(); until(asked); hook.kill(); hook.wait(); say(until(lambda: not asked(), 4), "a question whose Claude Code is gone disappears")
hook = ask(); until(asked); app.terminate(); app.wait(); say(ended(hook, 6) == "", "when Kavra ends, the question stays in the terminal")

app = subprocess.Popen([program, "-toured", "NO", "-AppleLanguages", "(en)"]); time.sleep(5); photo("tour.png"); app.kill()
print(f"{bad} FAILED" if bad else "ALL OK"); sys.exit(bool(bad))
