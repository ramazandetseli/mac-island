//! What Claude Code waits for: a permission, or the answer to a question. The same as Door.swift on the Mac.
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub text: String,
    pub many: bool,
    pub options: Vec<Choice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub id: String,
    pub process: u32,
    pub tool: String,
    pub project: String,
    pub about: String,
    pub detail: String,
    pub deletes: bool,
    pub questions: Vec<Question>,
}

/// Nothing in here leaves the question to the terminal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub allow: Option<bool>,
    pub answers: Option<Map<String, Value>>,
}

impl Ask {
    pub fn read(raw: &Value, id: String, process: u32) -> Option<Ask> {
        let tool = raw["tool_name"].as_str().filter(|tool| *tool != "ExitPlanMode")?;
        let fields = &raw["tool_input"];
        let text = |name: &str| fields[name].as_str().unwrap_or("").to_string();
        let signed = |name: &str, sign: &str| text(name).split('\n').map(|line| format!("{sign} {line}")).collect::<Vec<_>>().join("\n");
        let mut questions = Vec::new();
        let detail = match tool {
            "AskUserQuestion" => {
                for one in fields["questions"].as_array()? {
                    let options: Vec<Choice> = one["options"].as_array()?.iter().map(|option| Choice { label: option["label"].as_str().unwrap_or("").into(), about: option["description"].as_str().unwrap_or("").into() }).collect();
                    questions.push(Question { text: one["question"].as_str()?.into(), many: one["multiSelect"] == true, options: Some(options).filter(|options| !options.is_empty())? });
                }
                if questions.is_empty() {
                    return None;
                }
                String::new()
            }
            "Bash" | "PowerShell" => text("command"),
            "Edit" => format!("{}\n{}\n{}", text("file_path"), signed("old_string", "−"), signed("new_string", "+")),
            "Write" => format!("{}\n{}", text("file_path"), text("content")),
            _ => {
                let known: Vec<String> = ["url", "file_path", "notebook_path", "query"].into_iter().map(text).filter(|value| !value.is_empty()).collect();
                if known.len() == fields.as_object().map_or(0, Map::len) { known.join("\n") } else { serde_json::to_string_pretty(fields).unwrap_or_default() }
            }
        };
        Some(Ask {
            id,
            process,
            project: raw["cwd"].as_str().unwrap_or("").rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or("").into(),
            about: visible(&text("description")),
            deletes: deletes(&text("command")),
            detail: visible(&detail),
            tool: tool.into(),
            questions,
        })
    }
}

/// What Claude Code reads. Nothing means that the terminal goes on asking.
pub fn reply(answer: &Answer, fields: &Value) -> Option<String> {
    let decision = if let Some(answers) = &answer.answers {
        let mut input = fields.as_object().cloned().unwrap_or_default();
        input.insert("answers".into(), Value::Object(answers.clone()));
        json!({ "behavior": "allow", "updatedInput": input })
    } else if answer.allow? {
        json!({ "behavior": "allow" })
    } else {
        json!({ "behavior": "deny", "message": "The user pressed Refuse in Kavra." })
    };
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }).to_string())
}

/// Whether the terminal has already answered, from Claude Code's own log.
pub fn settled(log: &str, tool: &str, input: &Value) -> bool {
    let mut call = None;
    let mut done = std::collections::HashSet::new();
    for line in log.lines().filter(|line| line.contains("tool_")) {
        let Ok(row) = serde_json::from_str::<Value>(line) else { continue };
        for part in row["message"]["content"].as_array().into_iter().flatten() {
            if part["type"] == "tool_use" && part["name"] == tool && part["input"] == *input {
                call = part["id"].as_str().map(String::from);
            }
            if part["type"] == "tool_result" {
                done.extend(part["tool_use_id"].as_str().map(String::from));
            }
        }
    }
    call.is_some_and(|call| done.contains(&call))
}

/// A command as it looks after a shell has wrapped it in its own quotes.
pub fn bare(text: &str) -> String {
    text.chars().filter(|letter| !"'\"\\`^".contains(*letter) && !letter.is_whitespace()).collect()
}

/// Letters that nobody sees, or that turn a line around, could hide what a command really does. So they are named.
pub fn visible(text: &str) -> String {
    let hides = |letter: char| (letter.is_control() && letter != '\n' && letter != '\t') || matches!(letter as u32, 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x206f | 0xfeff | 0xe0000..=0xe007f);
    text.replace("\r\n", "\n").chars().map(|letter| if hides(letter) { format!("⟨{:04X}⟩", letter as u32) } else { letter.to_string() }).collect()
}

/// Whether a command can delete something. Rather too careful than not enough.
pub fn deletes(command: &str) -> bool {
    const PATTERNS: [&str; 15] = [
        r"(^|[^\w.-])(rm|rmdir|unlink|shred|srm|trash|truncate|mkfs\S*|diskutil|sudo|doas|dd)(\s|;|&|\||\)|$)",
        r"(^|[^\w.-])(del|erase|rd|ri|format|diskpart|remove-item|clear-content|clear-recyclebin)(\.exe)?(\s|;|&|\||\)|$)",
        r"::delete\(|\.delete\(",
        r"\s-delete\b",
        r"\bgit\b[^;&|]*\b(clean|restore)\b",
        r"\bgit\b[^;&|]*\breset\b[^;&|]*--(hard|merge)",
        r"\bgit\b[^;&|]*\bcheckout\b[^;&|]*\s(--|\.|-f|--force)(\s|$)",
        r"\bgit\b[^;&|]*\bstash\s+(drop|clear)",
        r"\bgit\b[^;&|]*\bbranch\b[^;&|]*\s(-d|--delete)",
        r"\bgit\b[^;&|]*\bpush\b[^;&|]*(\s-f\b|--force|--delete|--mirror)",
        r"\bos\.(remove|unlink|rmdir|removedirs)\b|\brmtree\b|\.unlink\(|\b(rm|rmdir|unlink)sync\b|\bfs(\.promises)?\.(rm|rmdir|unlink)\b|\bfileutils\.rm",
        r"\bdrop\s+(table|database|schema)\b|\btruncate\s+table\b",
        r"\brsync\b[^;&|]*--delete",
        r"\brobocopy\b[^;&|]*/\s*(mir|purge|mov|move)\b",
        r"\breg(\.exe)?\s+delete\b",
    ];
    static ALL: std::sync::LazyLock<Vec<regex_lite::Regex>> = std::sync::LazyLock::new(|| PATTERNS.iter().filter_map(|one| regex_lite::Regex::new(&format!("(?i){one}")).ok()).collect());
    let plain: String = command.chars().filter(|letter| !"\\'\"`^".contains(*letter)).collect();
    let plain = plain.replace("$(", " ( ").replace('/', " / ");
    [command, &plain].iter().any(|text| ALL.iter().any(|one| one.is_match(text)))
}

const FLAG: &str = "--door";

/// Claude Code's settings with Kavra's line in them, or without it. Nothing when they are not as expected.
pub fn settings(old: Option<&[u8]>, program: Option<&str>) -> Option<Value> {
    let mut root = match old.filter(|old| !old.is_empty()) {
        Some(old) => serde_json::from_slice::<Value>(old.strip_prefix(b"\xef\xbb\xbf").unwrap_or(old)).ok()?,
        None => json!({}),
    };
    let top = root.as_object_mut()?;
    let hooks = top.entry("hooks").or_insert(json!({})).as_object_mut()?;
    let groups = hooks.entry("PermissionRequest").or_insert(json!([])).as_array_mut()?;
    let ours = |hook: &Value| hook["args"].as_array().is_some_and(|args| args.iter().any(|arg| arg == FLAG));
    groups.retain(|group| !group["hooks"].as_array().is_some_and(|all| all.iter().any(ours)));
    if let Some(program) = program {
        // Started without a shell, so no shell has to understand the path.
        groups.push(json!({ "matcher": "", "hooks": [{ "type": "command", "command": program, "args": [FLAG], "timeout": 3600 }] }));
    }
    if groups.is_empty() {
        hooks.remove("PermissionRequest");
    }
    if hooks.is_empty() {
        top.remove("hooks");
    }
    Some(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks() {
        let raw = json!({ "tool_name": "Bash", "cwd": "C:\\x\\shop", "tool_input": { "command": "npm run build", "description": "Build" } });
        let ask = Ask::read(&raw, "1".into(), 5).unwrap();
        assert_eq!((ask.project.as_str(), ask.detail.as_str(), ask.about.as_str(), ask.deletes), ("shop", "npm run build", "Build", false));
        let edit = Ask::read(&json!({ "tool_name": "Edit", "tool_input": { "file_path": "a.js", "old_string": "a\nb", "new_string": "c" } }), "1".into(), 5).unwrap();
        assert_eq!(edit.detail, "a.js\n− a\n− b\n+ c");
        let fetch = Ask::read(&json!({ "tool_name": "WebFetch", "tool_input": { "url": "https://x", "prompt": "y" } }), "1".into(), 5).unwrap();
        assert!(fetch.detail.contains("prompt"));
        assert_eq!(visible("rm\u{202e} x\u{200b}\r\n\tç"), "rm⟨202E⟩ x⟨200B⟩\n\tç", "nothing hides in a command");
        assert!(Ask::read(&json!({ "tool_name": "ExitPlanMode" }), "1".into(), 5).is_none());
        assert!(Ask::read(&json!({ "tool_name": "AskUserQuestion", "tool_input": { "questions": [{ "question": "?", "options": [] }] } }), "1".into(), 5).is_none());
        let fields = json!({ "questions": [{ "question": "Which?", "multiSelect": true, "options": [{ "label": "A", "description": "a" }] }] });
        let ask = Ask::read(&json!({ "tool_name": "AskUserQuestion", "tool_input": fields }), "1".into(), 5).unwrap();
        assert!(ask.questions[0].many && ask.questions[0].options[0].about == "a");
        let answers = json!({ "Which?": "A" }).as_object().cloned();
        let said: Value = serde_json::from_str(&reply(&Answer { allow: None, answers }, &fields).unwrap()).unwrap();
        assert_eq!(said["hookSpecificOutput"]["decision"]["updatedInput"]["answers"]["Which?"], "A");
        assert_eq!(said["hookSpecificOutput"]["decision"]["updatedInput"]["questions"], fields["questions"]);
        assert!(reply(&Answer { allow: Some(false), answers: None }, &fields).unwrap().contains("deny"));
        assert!(reply(&Answer::default(), &fields).is_none());
    }

    #[test]
    fn dangers() {
        for bad in ["rm -rf dist", "del /q x", "Remove-Item -Recurse x", "cmd /c \"rd /s x\"", "git reset --hard", "r\\m x", "ls; RM x", "git push -f", "[IO.File]::Delete('x')", "$(rm x)", "git branch -D x", "robocopy a b /MIR", "/bin/rm x", "find . -delete"] {
            assert!(deletes(bad), "{bad}");
        }
        for good in ["npm run build", "git status", "echo format-table", "dotnet format-x", "cargo test", "git push", "python order.py", "ls C:/rd-notes"] {
            assert!(!deletes(good), "{good}");
        }
    }

    #[test]
    fn terminal() {
        let input = json!({ "command": "ls" });
        let call = json!({ "message": { "content": [{ "type": "tool_use", "name": "Bash", "id": "t", "input": input }] } }).to_string();
        let done = json!({ "message": { "content": [{ "type": "tool_result", "tool_use_id": "t" }] } }).to_string();
        assert!(!settled(&call, "Bash", &input));
        assert!(settled(&format!("{call}\n{done}"), "Bash", &input));
        assert!(!settled(&format!("{call}\n{done}"), "Bash", &json!({ "command": "pwd" })));
    }

    #[test]
    fn line_in_the_settings() {
        let mine = br#"{"model":"opus","hooks":{"PermissionRequest":[{"matcher":"Bash","hooks":[{"type":"command","command":"mine"}]}]}}"#;
        let on = settings(Some(mine), Some("C:\\x\\kavra.exe")).unwrap();
        assert_eq!(on["hooks"]["PermissionRequest"].as_array().unwrap().len(), 2);
        let twice = settings(Some(on.to_string().as_bytes()), Some("C:\\y\\kavra.exe")).unwrap();
        assert_eq!(twice["hooks"]["PermissionRequest"].as_array().unwrap().len(), 2);
        assert_eq!(settings(Some(twice.to_string().as_bytes()), None).unwrap(), serde_json::from_slice::<Value>(mine).unwrap());
        assert_eq!(settings(None, None).unwrap(), json!({}));
        assert!(settings(Some(b"{ broken"), Some("x")).is_none() && settings(Some(b"[]"), Some("x")).is_none() && settings(Some(br#"{"hooks":5}"#), Some("x")).is_none());
    }
}
