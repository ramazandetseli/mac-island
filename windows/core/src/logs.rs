use crate::limits::Left;
use crate::{antigravity, opencode, store::Base, Row, Session, Snapshot, Spend, Tokens, Tool};
use chrono::{DateTime, Local, NaiveDate, TimeZone};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

struct Usage {
    tool: Tool,
    day: NaiveDate,
    tokens: Tokens,
}

#[derive(Default)]
struct Mark {
    offset: u64,
    rest: Vec<u8>,
    modified: Option<SystemTime>,
    codex: Option<u64>,
    count: u32,
}

/// Follows the logs that AI coding tools keep in the home folder. Each call reads only what is new.
pub struct Reader {
    home: PathBuf,
    ignored: String,
    marks: HashMap<PathBuf, Mark>,
    usage: HashMap<String, Usage>,
    sessions: HashMap<String, Session>,
    opened: HashMap<PathBuf, SystemTime>,
    seen: HashSet<String>,
    pub codex: Option<Left>,
    codex_at: i64,
}

fn seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |past| past.as_secs() as i64)
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn beside(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push("-wal");
    name.into()
}

fn when(value: &Value) -> i64 {
    value.as_str().and_then(|text| DateTime::parse_from_rfc3339(text).ok()).map_or(0, |date| date.timestamp())
}

fn count(value: &Value) -> u64 {
    value.as_f64().unwrap_or(0.0).max(0.0) as u64
}

fn words(content: &Value) -> String {
    let parts: Vec<&str> = match content {
        Value::String(text) => vec![text],
        Value::Array(all) => all.iter().filter_map(|part| part["text"].as_str()).collect(),
        _ => vec![],
    };
    parts.into_iter().filter(|text| !text.starts_with('<')).collect::<Vec<_>>().join("\n")
}

/// Where the Claude app keeps the logs of its tasks. It can be installed as a Store app too.
fn rooms(home: &Path) -> Vec<PathBuf> {
    let inside = |folder: PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect::<Vec<_>>();
    let store = inside(home.join("AppData/Local/Packages")).into_iter().filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("Claude_"))).map(|path| path.join("LocalCache/Roaming"));
    let mut level: Vec<PathBuf> = store.chain([home.join("AppData/Roaming")]).map(|path| path.join("Claude/local-agent-mode-sessions")).collect();
    for _ in 0..3 {
        level = level.into_iter().flat_map(inside).collect();
    }
    level.into_iter().map(|path| path.join(".claude/projects")).filter(|path| path.exists()).collect()
}

impl Reader {
    pub fn new(home: PathBuf, ignored: &str) -> Reader {
        Reader {
            home,
            ignored: ignored.into(),
            marks: HashMap::new(),
            usage: HashMap::new(),
            sessions: HashMap::new(),
            opened: HashMap::new(),
            seen: HashSet::new(),
            codex: None,
            codex_at: 0,
        }
    }

    pub fn read(&mut self, now: DateTime<Local>) -> Snapshot {
        let today = now.date_naive();
        let oldest = today - chrono::Days::new(6);
        let since = Local.from_local_datetime(&oldest.and_hms_opt(0, 0, 0).unwrap_or_default()).earliest().map_or(0, |date| date.timestamp());

        for (tool, root) in [(Tool::Claude, ".claude/projects"), (Tool::Codex, ".codex/sessions"), (Tool::Gemini, ".gemini/tmp"), (Tool::Copilot, ".copilot/session-state")] {
            let mut files = Vec::new();
            walk(&self.home.join(root), since, 0, &mut files);
            files.sort_by_key(|file| file.1);
            for (path, changed) in files {
                if tool == Tool::Gemini && !path.components().any(|part| part.as_os_str() == "chats") {
                    continue;
                }
                self.scan(&path, tool, changed);
            }
        }
        // The Claude app gives each task that works on this computer a folder of its own, with the same logs in it.
        for room in rooms(&self.home) {
            let mut files = Vec::new();
            walk(&room, since, 0, &mut files);
            for (path, changed) in files {
                self.scan(&path, Tool::Claude, changed);
            }
        }
        self.antigravity(since);
        self.opencode(since);
        for session in self.sessions.values_mut().filter(|session| session.tool == Tool::Antigravity) {
            session.done = now.timestamp() - session.at > 45;
        }
        self.usage.retain(|_, usage| usage.day >= oldest);

        let mut days = [0u64; 7];
        let mut rows: BTreeMap<Tool, (Tokens, u64)> = BTreeMap::new();
        for usage in self.usage.values() {
            let ago = (today - usage.day).num_days();
            if !(0..7).contains(&ago) {
                continue;
            }
            let row = rows.entry(usage.tool).or_default();
            if ago == 0 {
                row.0 = row.0.add(usage.tokens);
            }
            row.1 += usage.tokens.fresh();
            days[6 - ago as usize] += usage.tokens.fresh();
        }
        let mut sessions: Vec<Session> = self.sessions.values().filter(|session| !session.prompt.is_empty() && session.cwd != self.ignored).cloned().collect();
        sessions.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
        let working = sessions.first().is_some_and(|session| !session.done && now.timestamp() - session.at < 180);
        let projects = sessions.iter().filter(|session| session.at >= since && !session.cwd.is_empty()).map(|session| session.cwd.to_lowercase().replace('\\', "/")).collect::<HashSet<_>>().len();
        let rows = Tool::ALL
            .into_iter()
            .filter(|tool| rows.contains_key(tool) || tool.homes().iter().any(|path| self.home.join(path).exists()))
            .map(|tool| {
                let (today, week) = rows.get(&tool).copied().unwrap_or_default();
                Row { tool: tool.title().to_lowercase(), title: tool.title().into(), today, week }
            })
            .collect();
        Snapshot { rows, days, sessions: recent(sessions, 5), projects, working }
    }

    fn record(&mut self, key: String, tool: Tool, at: i64, tokens: Tokens) {
        let day = Local.timestamp_opt(at, 0).earliest().map(|date| date.date_naive()).unwrap_or_default();
        let old = self.usage.get(&key).map(|usage| usage.day);
        self.usage.insert(key, Usage { tool, day: old.unwrap_or(day), tokens });
    }

    fn antigravity(&mut self, since: i64) {
        for app in ["antigravity", "antigravity-ide", "antigravity-cli", "antigravity-acp"] {
            for part in ["conversations", "implicit"] {
                let Ok(files) = self.home.join(".gemini").join(app).join(part).read_dir() else { continue };
                for path in files.flatten().map(|file| file.path()).filter(|path| path.extension().is_some_and(|end| end == "db")) {
                    let Some(changed) = modified(&path).max(modified(&beside(&path))).filter(|time| seconds(*time) >= since) else { continue };
                    if self.opened.get(&path) == Some(&changed) {
                        continue;
                    }
                    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    let Some(base) = Base::open(&path) else { continue };
                    let Some(spends) = antigravity::spends(&base, &name, seconds(changed)) else { continue };
                    self.opened.insert(path.clone(), changed);
                    let last = spends.iter().map(|spend| spend.at).max().unwrap_or(0);
                    self.take(Tool::Antigravity, spends);
                    if let Some(mut session) = antigravity::talk(&base, &name) {
                        session.at = session.at.max(last);
                        self.sessions.insert(path.to_string_lossy().into_owned(), session);
                    }
                }
            }
        }
    }

    fn opencode(&mut self, since: i64) {
        let path = self.home.join(".local/share/opencode/opencode.db");
        let Some(changed) = modified(&path).max(modified(&beside(&path))) else { return };
        if seconds(changed) < since || self.opened.get(&path) == Some(&changed) {
            return;
        }
        let Some((spends, sessions)) = opencode::read(&path, since) else { return };
        self.opened.insert(path, changed);
        self.take(Tool::OpenCode, spends);
        for session in sessions {
            self.sessions.insert(format!("opencode:{}", session.id), session);
        }
    }

    fn take(&mut self, tool: Tool, spends: Vec<Spend>) {
        for spend in spends {
            self.record(spend.key, tool, spend.at, spend.tokens);
        }
    }

    fn scan(&mut self, path: &Path, tool: Tool, changed: SystemTime) {
        let mut mark = self.marks.remove(path).unwrap_or_default();
        if mark.modified != Some(changed) {
            mark.modified = Some(changed);
            if path.extension().is_some_and(|end| end == "json") {
                if tool == Tool::Gemini {
                    if let Some(root) = std::fs::read(path).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok()) {
                        self.gemini(root["messages"].as_array().map_or(&[], Vec::as_slice), path);
                    }
                }
            } else {
                self.follow(path, tool, &mut mark);
            }
        }
        self.marks.insert(path.into(), mark);
    }

    fn follow(&mut self, path: &Path, tool: Tool, mark: &mut Mark) {
        let Ok(mut file) = File::open(path) else { return };
        if file.metadata().map_or(0, |about| about.len()) < mark.offset {
            mark.offset = 0;
            mark.rest.clear();
        }
        if file.seek(SeekFrom::Start(mark.offset)).is_err() {
            return;
        }
        let mut chunk = vec![0; 1 << 20];
        while let Ok(size) = file.read(&mut chunk) {
            if size == 0 {
                break;
            }
            mark.offset += size as u64;
            mark.rest.extend_from_slice(&chunk[..size]);
            let Some(end) = mark.rest.iter().rposition(|byte| *byte == b'\n') else { continue };
            let rest = mark.rest.split_off(end + 1);
            let whole = std::mem::replace(&mut mark.rest, rest);
            for line in whole.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) {
                let Ok(row) = serde_json::from_slice::<Value>(line) else { continue };
                match tool {
                    Tool::Claude => self.claude(&row, path),
                    Tool::Codex => self.codex(&row, path, mark),
                    Tool::Copilot => self.copilot(&row, path),
                    Tool::Gemini => match row["$set"]["messages"].as_array() {
                        Some(all) => self.gemini(all, path),
                        None => self.gemini(std::slice::from_ref(&row), path),
                    },
                    _ => {}
                }
            }
        }
    }

    fn session(&mut self, path: &Path, tool: Tool, id: &str) -> &mut Session {
        self.sessions.entry(path.to_string_lossy().into_owned()).or_insert_with(|| Session::new(tool, id))
    }

    fn claude(&mut self, row: &Value, path: &Path) {
        let message = &row["message"];
        if !message.is_object() {
            return;
        }
        let at = when(&row["timestamp"]);
        let kind = row["type"].as_str().unwrap_or("");
        let raw = &message["usage"];
        if kind == "assistant" && raw.is_object() {
            let tokens = Tokens {
                input: count(&raw["input_tokens"]) + count(&raw["cache_creation_input_tokens"]),
                output: count(&raw["output_tokens"]),
                cached: count(&raw["cache_read_input_tokens"]),
            };
            let id = message["id"].as_str().or(row["uuid"].as_str()).unwrap_or("");
            let key = format!("claude:{id}:{}", row["requestId"].as_str().unwrap_or(""));
            if self.usage.get(&key).is_none_or(|old| tokens.output >= old.tokens.output) {
                self.record(key, Tool::Claude, at, tokens);
            }
        }
        if row["isSidechain"].as_bool().unwrap_or(false) || path.components().any(|part| part.as_os_str() == "subagents") {
            return;
        }
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let session = self.session(path, Tool::Claude, row["sessionId"].as_str().unwrap_or(&name));
        if session.cwd.is_empty() {
            session.cwd = row["cwd"].as_str().unwrap_or("").into();
        }
        if kind == "user" {
            let hidden = ["isMeta", "isCompactSummary"].iter().any(|name| row[*name].as_bool().unwrap_or(false));
            let text = words(&message["content"]);
            if hidden || text.is_empty() {
                return;
            }
            if text.starts_with("[Request interrupted") {
                session.done = true;
            } else {
                session.begin(&text, at);
            }
        } else if kind == "assistant" {
            for block in message["content"].as_array().into_iter().flatten() {
                if matches!(block["name"].as_str(), Some("Edit" | "MultiEdit" | "Write")) {
                    if let Some(file) = block["input"]["file_path"].as_str() {
                        session.touch(file, at);
                    }
                }
            }
            if let Some(reason) = message["stop_reason"].as_str() {
                session.done = reason == "end_turn";
            }
            session.at = session.at.max(at);
        }
    }

    fn codex(&mut self, row: &Value, path: &Path, mark: &mut Mark) {
        let body = &row["payload"];
        if !body.is_object() {
            return;
        }
        let at = when(&row["timestamp"]);
        let session = self.session(path, Tool::Codex, "");
        match (row["type"].as_str().unwrap_or(""), body["type"].as_str().unwrap_or("")) {
            ("session_meta", _) => {
                if session.id.is_empty() {
                    session.id = body["id"].as_str().unwrap_or("").into();
                }
                if session.cwd.is_empty() {
                    session.cwd = body["cwd"].as_str().unwrap_or("").into();
                }
            }
            ("turn_context", _) => {
                if let Some(cwd) = body["cwd"].as_str() {
                    session.cwd = cwd.into();
                }
            }
            ("event_msg", "user_message") => {
                let text = body["message"].as_str().unwrap_or("");
                session.begin(text.rsplit("## My request for Codex:").next().unwrap_or(text), at);
            }
            ("event_msg", "task_complete" | "turn_complete" | "turn_aborted") => {
                session.done = true;
                session.at = session.at.max(at);
            }
            ("event_msg", "token_count") => {
                if at >= self.codex_at {
                    if let Some(left) = Left::from_codex(&body["rate_limits"], at) {
                        self.codex = Some(left);
                        self.codex_at = at;
                    }
                }
                let last = &body["info"]["last_token_usage"];
                let total = count(&body["info"]["total_token_usage"]["total_tokens"]);
                if !last.is_object() || mark.codex == Some(total) {
                    return;
                }
                mark.codex = Some(total);
                mark.count += 1;
                let cached = count(&last["cached_input_tokens"]);
                let tokens = Tokens { input: count(&last["input_tokens"]).saturating_sub(cached), output: count(&last["output_tokens"]), cached };
                self.record(format!("codex:{}:{}", path.display(), mark.count), Tool::Codex, at, tokens);
            }
            ("response_item", _) if body["name"].as_str() == Some("apply_patch") => {
                for line in body["input"].as_str().unwrap_or("").lines() {
                    if let Some(file) = line.strip_prefix("*** Update File: ").or_else(|| line.strip_prefix("*** Add File: ")) {
                        session.touch(file, at);
                    }
                }
            }
            _ => {}
        }
    }

    fn copilot(&mut self, row: &Value, path: &Path) {
        let body = &row["data"];
        if !body.is_object() {
            return;
        }
        let at = when(&row["timestamp"]);
        let name = path.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
        let session = self.session(path, Tool::Copilot, &name);
        match row["type"].as_str().unwrap_or("") {
            "session.start" => {
                if let Some(id) = body["sessionId"].as_str() {
                    session.id = id.into();
                }
                if let Some(cwd) = body["context"]["cwd"].as_str() {
                    session.cwd = cwd.into();
                }
            }
            "user.message" => {
                if let Some(text) = body["content"].as_str().filter(|text| !text.is_empty()) {
                    session.begin(text, at);
                }
            }
            "session.usage_record" => {
                session.at = session.at.max(at);
                let raw = &body["usage"];
                if !raw.is_object() {
                    return;
                }
                let cached = count(&raw["cacheReadTokens"]);
                let tokens = Tokens { input: count(&raw["inputTokens"]).saturating_sub(cached), output: count(&raw["outputTokens"]), cached };
                let id = row["id"].as_str().map_or_else(|| at.to_string(), String::from);
                self.record(format!("copilot:{}:{id}", path.display()), Tool::Copilot, at, tokens);
            }
            "tool.execution_start" if matches!(body["toolName"].as_str(), Some("edit" | "create")) => {
                if let Some(file) = body["arguments"]["path"].as_str() {
                    session.touch(file, at);
                }
            }
            "assistant.turn_end" | "session.shutdown" => session.done = true,
            "assistant.turn_start" => session.done = false,
            _ => {}
        }
    }

    fn gemini(&mut self, messages: &[Value], path: &Path) {
        let key = path.to_string_lossy().into_owned();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut session = self.sessions.remove(&key).unwrap_or_else(|| Session::new(Tool::Gemini, &name));
        if session.cwd.is_empty() {
            let root = path.parent().and_then(Path::parent).map(|folder| folder.join(".project_root"));
            session.cwd = root.and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default().trim().into();
        }
        for message in messages {
            let (Some(id), Some(kind)) = (message["id"].as_str(), message["type"].as_str()) else { continue };
            let mark = format!("gemini:{key}:{id}");
            let at = when(&message["timestamp"]);
            if kind == "user" {
                let text = words(&message["content"]);
                if !text.is_empty() && self.seen.insert(mark) {
                    session.begin(&text, at);
                }
            } else if kind == "gemini" {
                let raw = &message["tokens"];
                if raw.is_object() {
                    let cached = count(&raw["cached"]);
                    let tokens = Tokens {
                        input: count(&raw["input"]).saturating_sub(cached) + count(&raw["tool"]),
                        output: count(&raw["output"]) + count(&raw["thoughts"]),
                        cached,
                    };
                    self.record(mark, Tool::Gemini, at, tokens);
                }
                let calls = message["toolCalls"].as_array().map_or(&[][..], Vec::as_slice);
                for call in calls.iter().filter(|call| matches!(call["name"].as_str(), Some("replace" | "write_file"))) {
                    if let Some(file) = call["args"]["file_path"].as_str() {
                        session.touch(file, at);
                    }
                }
                session.done = calls.is_empty() && !words(&message["content"]).is_empty();
                session.at = session.at.max(at);
            }
        }
        self.sessions.insert(key, session);
    }
}

fn walk(folder: &Path, since: i64, depth: u8, found: &mut Vec<(PathBuf, SystemTime)>) {
    let Ok(files) = folder.read_dir() else { return };
    for file in files.flatten() {
        let Ok(kind) = file.file_type() else { continue };
        let path = file.path();
        if kind.is_dir() && depth < 8 {
            walk(&path, since, depth + 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|end| end == "jsonl" || end == "json") {
            if let Some(changed) = modified(&path).filter(|time| seconds(*time) >= since) {
                found.push((path, changed));
            }
        }
    }
}

/// The newest work, with at least one row for each tool.
fn recent(all: Vec<Session>, limit: usize) -> Vec<Session> {
    let mut tools = HashSet::new();
    let (first, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|session| tools.insert(session.tool));
    let mut result: Vec<Session> = first.into_iter().take(limit).collect();
    let room = limit - result.len();
    result.extend(rest.into_iter().take(room));
    result.sort_by(|a, b| b.at.cmp(&a.at));
    result
}
