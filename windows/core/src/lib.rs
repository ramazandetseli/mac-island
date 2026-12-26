pub mod air;
pub mod alive;
pub mod antigravity;
pub mod choices;
pub mod dock;
pub mod door;
pub mod jobs;
pub mod limits;
pub mod live;
pub mod logs;
pub mod market;
pub mod opencode;
pub mod release;
pub mod risk;
pub mod search;
pub mod season;
pub mod store;
pub mod wire;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Claude,
    Codex,
    Antigravity,
    Cursor,
    OpenCode,
    Copilot,
    Gemini,
}

impl Tool {
    pub const ALL: [Tool; 7] = [Tool::Claude, Tool::Codex, Tool::Antigravity, Tool::Cursor, Tool::OpenCode, Tool::Copilot, Tool::Gemini];

    pub fn title(self) -> &'static str {
        match self {
            Tool::Claude => "Claude",
            Tool::Codex => "Codex",
            Tool::Antigravity => "Antigravity",
            Tool::Cursor => "Cursor",
            Tool::OpenCode => "OpenCode",
            Tool::Copilot => "Copilot",
            Tool::Gemini => "Gemini",
        }
    }

    fn homes(self) -> &'static [&'static str] {
        match self {
            Tool::Claude => &[".claude/projects"],
            Tool::Codex => &[".codex/sessions"],
            Tool::Antigravity => &[".gemini/antigravity", ".gemini/antigravity-ide", ".gemini/antigravity-cli"],
            Tool::Cursor => &[".cursor"],
            Tool::OpenCode => &[".local/share/opencode/opencode.db"],
            Tool::Copilot => &[".copilot/session-state"],
            Tool::Gemini => &[".gemini/tmp"],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cached: u64,
}

impl Tokens {
    pub fn fresh(self) -> u64 {
        self.input + self.output
    }

    pub fn add(self, other: Tokens) -> Tokens {
        Tokens { input: self.input + other.input, output: self.output + other.output, cached: self.cached + other.cached }
    }
}

pub struct Spend {
    pub key: String,
    /// Seconds since 1970.
    pub at: i64,
    pub tokens: Tokens,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Session {
    pub tool: Tool,
    pub id: String,
    pub cwd: String,
    pub prompt: String,
    pub file: String,
    pub at: i64,
    pub done: bool,
}

impl Session {
    pub fn new(tool: Tool, id: &str) -> Session {
        Session { tool, id: id.into(), cwd: String::new(), prompt: String::new(), file: String::new(), at: 0, done: false }
    }

    pub fn begin(&mut self, text: &str, at: i64) {
        self.prompt = text.trim().chars().take(400).collect();
        self.file.clear();
        self.done = false;
        self.at = self.at.max(at);
    }

    pub fn touch(&mut self, file: &str, at: i64) {
        self.file = file.rsplit(['/', '\\']).next().unwrap_or(file).into();
        self.at = self.at.max(at);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    pub tool: String,
    pub title: String,
    pub today: Tokens,
    pub week: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub rows: Vec<Row>,
    pub days: [u64; 7],
    pub sessions: Vec<Session>,
    pub projects: usize,
    pub working: bool,
}

/// A name that Windows takes and that cannot lead out of the folder.
pub fn clean(name: &str) -> String {
    let name: String = name.rsplit(['/', '\\']).next().unwrap_or("").chars().filter(|letter| !letter.is_control() && !"<>:\"|?*".contains(*letter)).take(120).collect();
    let name = name.trim_matches([' ', '.']).to_string();
    let stem = name.split('.').next().unwrap_or("").trim().to_uppercase();
    let taken = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if name.is_empty() { "kavra".into() } else if taken { format!("_{name}") } else { name }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        for (raw, good) in [("..\\..\\evil.exe", "evil.exe"), ("a:b?.txt", "ab.txt"), ("con.txt", "_con.txt"), ("..", "kavra"), ("ödev.pdf", "ödev.pdf")] {
            assert_eq!(super::clean(raw), good);
        }
    }
}
