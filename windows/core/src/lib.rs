pub mod antigravity;
pub mod dock;
pub mod limits;
pub mod logs;
pub mod opencode;
pub mod release;
pub mod store;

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
