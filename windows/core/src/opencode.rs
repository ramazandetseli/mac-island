use crate::{store::Base, Session, Spend, Tokens, Tool};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub fn read(path: &Path, since: i64) -> Option<(Vec<Spend>, Vec<Session>)> {
    let base = Base::open(path)?;
    let link = base.link();
    let start = since * 1000;
    let json = |text: String| serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    let mut sessions: HashMap<String, Session> = HashMap::new();

    let mut ask = link
        .prepare(
            "SELECT m.session_id, m.type, m.time_created, CAST(m.data AS TEXT), s.directory FROM session_message m JOIN session_v2 s ON s.id = m.session_id
             WHERE m.time_created >= ? AND s.parent_id IS NULL AND m.type IN ('user', 'assistant', 'idle') ORDER BY m.time_created",
        )
        .ok()?;
    let mut rows = ask.query([start]).ok()?;
    while let Some(row) = rows.next().ok()? {
        let (Ok(id), Ok(kind), Ok(time)) = (row.get::<_, String>(0), row.get::<_, String>(1), row.get::<_, i64>(2)) else { continue };
        let session = sessions.entry(id.clone()).or_insert_with(|| Session::new(Tool::OpenCode, &id));
        session.cwd = row.get(4).unwrap_or_default();
        let at = time / 1000;
        if kind == "user" {
            if let Some(text) = json(row.get(3).unwrap_or_default())["text"].as_str() {
                session.begin(text, at);
            }
        }
        if kind == "idle" {
            session.done = true;
        }
        session.at = session.at.max(at);
    }

    let mut spends = Vec::new();
    if let Ok(mut ask) = link.prepare("SELECT id, time_created, CAST(data AS TEXT) FROM session_message WHERE time_created >= ? AND type IN ('assistant', 'compaction')") {
        let mut rows = ask.query([start]).ok()?;
        while let Some(row) = rows.next().ok()? {
            let raw = json(row.get(2).unwrap_or_default());
            let raw = &raw["tokens"];
            if !raw.is_object() {
                continue;
            }
            let count = |value: &Value| value.as_f64().unwrap_or(0.0).max(0.0) as u64;
            spends.push(Spend {
                key: format!("opencode:{}", row.get::<_, String>(0).unwrap_or_default()),
                at: row.get::<_, i64>(1).unwrap_or(0) / 1000,
                tokens: Tokens {
                    input: count(&raw["input"]) + count(&raw["cache"]["write"]),
                    output: count(&raw["output"]) + count(&raw["reasoning"]),
                    cached: count(&raw["cache"]["read"]),
                },
            });
        }
    }
    Some((spends, sessions.into_values().collect()))
}
