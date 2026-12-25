use crate::{store::Base, Session, Spend, Tokens, Tool};
use std::collections::HashMap;

type Fields = HashMap<u32, Vec<(u64, Vec<u8>)>>;

/// Splits a protobuf message into its fields without knowing its schema.
pub fn fields(bytes: &[u8]) -> Option<Fields> {
    fn varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
        let mut value = 0u64;
        let mut shift = 0;
        while *at < bytes.len() && shift < 64 {
            let byte = bytes[*at];
            *at += 1;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(value);
            }
            shift += 7;
        }
        None
    }
    let mut result = Fields::new();
    let mut at = 0;
    while at < bytes.len() {
        let key = varint(bytes, &mut at)?;
        let field = u32::try_from(key >> 3).ok().filter(|field| *field > 0 && *field < 1 << 29)?;
        match key & 7 {
            0 => {
                let value = varint(bytes, &mut at)?;
                result.entry(field).or_default().push((value, Vec::new()));
            }
            2 => {
                let length = usize::try_from(varint(bytes, &mut at)?).ok()?;
                let end = at.checked_add(length).filter(|end| *end <= bytes.len())?;
                result.entry(field).or_default().push((0, bytes[at..end].to_vec()));
                at = end;
            }
            1 => at += 8,
            5 => at += 4,
            _ => return None,
        }
    }
    Some(result)
}

fn inner(root: &Fields, field: u32) -> Option<Fields> {
    fields(&root.get(&field)?.first()?.1)
}

fn seconds(bytes: &[u8]) -> Option<i64> {
    let value = fields(bytes)?.get(&1)?.first()?.0;
    (1_600_000_001..5_000_000_000).contains(&value).then_some(value as i64)
}

struct Call {
    id: String,
    at: Option<i64>,
    step: Option<i64>,
    tokens: Tokens,
}

fn call(row: &[u8]) -> Option<Call> {
    let root = fields(row)?;
    let chat = inner(&root, 1)?;
    let usage = inner(&chat, 4)?;
    let count = |field: u32| usage.get(&field).and_then(|all| all.first()).map_or(0, |one| one.0.min(1 << 40));
    let tokens = Tokens { input: count(2) + count(4), output: count(3).max(count(9) + count(10)), cached: count(5) };
    if tokens.fresh() + tokens.cached == 0 {
        return None;
    }
    let id = usage.get(&11).and_then(|all| String::from_utf8(all.first()?.1.clone()).ok()).unwrap_or_default();
    let at = inner(&chat, 9).and_then(|times| seconds(&times.get(&4)?.first()?.1));
    let step = root.get(&2).and_then(|all| all.first()).and_then(|(number, bytes)| match bytes.as_slice() {
        [] => Some((*number).min(1 << 40) as i64),
        [low, high, ..] if *low >= 0x80 => Some(i64::from(low & 0x7f) | i64::from(high & 0x7f) << 7),
        [low, ..] => Some(i64::from(*low)),
    });
    Some(Call { id, at, step, tokens })
}

pub fn spends(base: &Base, name: &str, modified: i64) -> Option<Vec<Spend>> {
    let link = base.link();
    let mut ask = link.prepare("SELECT idx, data FROM gen_metadata ORDER BY idx").ok()?;
    let mut rows = ask.query([]).ok()?;
    let mut result = Vec::new();
    while let Some(row) = rows.next().ok()? {
        let Some(call) = row.get::<_, Vec<u8>>(1).ok().and_then(|data| call(&data)) else { continue };
        let at = call.at.or_else(|| {
            let data: Vec<u8> = link.query_row("SELECT metadata FROM steps WHERE idx = ?", [call.step?], |row| row.get(0)).ok()?;
            seconds(&fields(&data)?.get(&1)?.first()?.1)
        });
        let id = if call.id.is_empty() { format!("row{}", row.get::<_, i64>(0).unwrap_or(0)) } else { call.id };
        result.push(Spend { key: format!("antigravity:{name}:{id}"), at: at.unwrap_or(modified), tokens: call.tokens });
    }
    Some(result)
}

pub fn talk(base: &Base, name: &str) -> Option<Session> {
    let link = base.link();
    let data: Vec<u8> = link.query_row("SELECT step_payload FROM steps WHERE step_type = 14 ORDER BY idx DESC LIMIT 1", [], |row| row.get(0)).ok()?;
    let root = fields(&data)?;
    let prompt = inner(&root, 19).and_then(|words| Some(String::from_utf8_lossy(&words.get(&2)?.first()?.1).trim().to_string())).filter(|text| !text.is_empty())?;
    let mut session = Session::new(Tool::Antigravity, name);
    session.begin(&prompt, inner(&root, 5).and_then(|times| seconds(&times.get(&1)?.first()?.1)).unwrap_or(0));
    let folder = link.query_row("SELECT data FROM trajectory_metadata_blob LIMIT 1", [], |row| row.get::<_, Vec<u8>>(0)).ok().and_then(|data| {
        let root = fields(&data)?;
        let mut links: Vec<Vec<u8>> = root.get(&7).into_iter().flatten().map(|one| one.1.clone()).collect();
        links.extend(inner(&root, 1).and_then(|first| first.get(&1).cloned()).into_iter().flatten().map(|one| one.1));
        links.into_iter().filter_map(|bytes| String::from_utf8(bytes).ok()).find(|text| text.starts_with("file://"))
    });
    session.cwd = folder.map(|link| from_link(&link)).unwrap_or_default();
    Some(session)
}

/// Turns `file:///c%3A/work/site` into `c:/work/site` and `file:///home/me` into `/home/me`.
fn from_link(link: &str) -> String {
    let raw = link.trim_start_matches("file://").as_bytes();
    let mut bytes = Vec::with_capacity(raw.len());
    let mut at = 0;
    while at < raw.len() {
        let code = (raw[at] == b'%').then(|| raw.get(at + 1..at + 3)).flatten().and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
        bytes.push(code.unwrap_or(raw[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if text.as_bytes().get(2) == Some(&b':') { text[1..].into() } else { text }
}

#[cfg(test)]
mod tests {
    #[test]
    fn links() {
        assert_eq!(super::from_link("file:///c%3A/i%C5%9F/site"), "c:/iş/site");
        assert_eq!(super::from_link("file:///home/me"), "/home/me");
        assert_eq!(super::from_link("file:///a%zz%"), "/a%zz%");
    }
}
