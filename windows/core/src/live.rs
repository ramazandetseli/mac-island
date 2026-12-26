//! The live screen: who may see it, how fast it goes, and what a finger on the phone means.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

/// Telegram's own public key, from core.telegram.org/bots/webapps
pub const SEAL: [u8; 32] = [
    0xe7, 0xbf, 0x03, 0xa2, 0xfa, 0x46, 0x02, 0xaf, 0x45, 0x80, 0x70, 0x3d, 0x88, 0xdd, 0xa5, 0xbb, 0x59, 0xf3, 0x2e, 0xd8, 0xb0, 0x2a, 0x56, 0xc1, 0x87, 0xfe, 0x7d, 0x34, 0xca, 0xed, 0x24, 0x2d,
];

/// Whether Telegram says that this person opened the page, just now, in this bot.
pub fn trusted(hello: &str, seal: &[u8; 32], bot: i64, chat: i64, since: i64, now: i64) -> bool {
    let mut fields = BTreeMap::new();
    for part in hello.split('&') {
        let Some((name, value)) = part.split_once('=') else { return false };
        let (Some(name), Some(value)) = (plain(name), plain(value)) else { return false };
        if fields.insert(name, value).is_some() {
            return false;
        }
    }
    fields.remove("hash");
    let Some(signature) = fields.remove("signature").and_then(|text| URL_SAFE_NO_PAD.decode(text.trim_end_matches('=')).ok()).and_then(|raw| Signature::from_slice(&raw).ok()) else { return false };
    let rows: Vec<String> = fields.iter().map(|(name, value)| format!("{name}={value}")).collect();
    let text = format!("{bot}:WebAppData\n{}", rows.join("\n"));
    let signed = bot != 0 && VerifyingKey::from_bytes(seal).is_ok_and(|key| key.verify_strict(text.as_bytes(), &signature).is_ok());
    let when = fields.get("auth_date").and_then(|date| date.parse::<i64>().ok()).unwrap_or(0);
    let user = fields.get("user").and_then(|user| serde_json::from_str::<Value>(user).ok()).and_then(|user| user["id"].as_i64());
    signed && when > since - 300 && when < now + 300 && user == Some(chat) && chat != 0
}

fn plain(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let (mut out, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        match bytes[at] {
            b'%' => {
                out.push(u8::from_str_radix(text.get(at + 1..at + 3)?, 16).ok()?);
                at += 2;
            }
            b'+' => out.push(b' '),
            byte => out.push(byte),
        }
        at += 1;
    }
    String::from_utf8(out).ok()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// A place on the screen, from 0 to 1.
    Move(f64, f64),
    Slide(f64, f64),
    Press(bool),
    /// The left button this many times, or the right one once with 0.
    Click(u8),
    Scroll(f64, f64),
    Swipe(String),
    Type(String, bool),
    Key(String),
    /// The next screen, when there is more than one.
    Screen,
}

pub fn act(raw: &Value) -> Option<Act> {
    let pair = |name: &str, low: f64, high: f64| {
        let list = raw[name].as_array().filter(|list| list.len() == 2)?;
        Some((list[0].as_f64()?.clamp(low, high), list[1].as_f64()?.clamp(low, high)))
    };
    if let Some((x, y)) = pair("move", 0.0, 1.0) {
        return Some(Act::Move(x, y));
    }
    if let Some((x, y)) = pair("slide", -2000.0, 2000.0) {
        return Some(Act::Slide(x, y));
    }
    if let Some((x, y)) = pair("scroll", -4000.0, 4000.0) {
        return Some(Act::Scroll(x, y));
    }
    if let Some(down) = raw["press"].as_bool() {
        return Some(Act::Press(down));
    }
    if let Some(count) = raw["click"].as_u64().filter(|count| *count < 4) {
        return Some(Act::Click(count as u8));
    }
    if let Some(way) = raw["swipe"].as_str().filter(|way| ["left", "right", "up", "down"].contains(way)) {
        return Some(Act::Swipe(way.into()));
    }
    if let Some(text) = raw["type"].as_str().filter(|text| text.chars().count() <= 20_000) {
        return Some(Act::Type(text.into(), raw["enter"] == true));
    }
    if let Some(keys) = raw["key"].as_str().filter(|keys| keys.len() < 40) {
        return Some(Act::Key(keys.into()));
    }
    (raw["screen"] == true).then_some(Act::Screen)
}

/// How much the way to the phone can carry. The phone says which picture has arrived, and the time it took says the rest.
pub struct Pace {
    pub bits: u32,
    last: u32,
    seen: u32,
    times: VecDeque<(u32, Instant)>,
    quickest: Duration,
    tuned: Instant,
}

impl Pace {
    pub fn new(now: Instant) -> Pace {
        Pace { bits: 2_000_000, last: 0, seen: 0, times: VecDeque::new(), quickest: Duration::MAX, tuned: now }
    }

    /// Never more than six pictures on their way, so the phone always shows now and not some seconds ago.
    pub fn free(&self) -> bool {
        self.last - self.seen < 6
    }

    pub fn sent(&mut self, now: Instant) -> u32 {
        self.last += 1;
        self.times.push_back((self.last, now));
        self.last
    }

    /// Gives a new rate when it has to change.
    pub fn arrived(&mut self, number: u32, now: Instant) -> Option<u32> {
        if number <= self.seen || number > self.last {
            return None;
        }
        self.seen = number;
        while self.times.front().is_some_and(|(old, _)| *old < number) {
            self.times.pop_front();
        }
        let (_, left) = self.times.pop_front()?;
        let trip = now.saturating_duration_since(left);
        self.quickest = self.quickest.min(trip);
        let since = now.saturating_duration_since(self.tuned);
        let next = if trip > self.quickest + Duration::from_millis(350) && since > Duration::from_secs(1) {
            (self.bits * 7 / 10).max(300_000)
        } else if trip < self.quickest + Duration::from_millis(120) && since > Duration::from_secs(3) {
            (self.bits / 10 * 12).min(6_000_000)
        } else {
            return None;
        };
        self.tuned = now;
        (std::mem::replace(&mut self.bits, next) != next).then_some(next)
    }
}

/// Splits what an encoder writes, where every part begins with 0 0 1.
pub fn parts(stream: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at + 3 <= stream.len() {
        if stream[at..at + 3] == [0, 0, 1] {
            starts.push(at);
            at += 3;
        } else {
            at += 1;
        }
    }
    let ends = starts.iter().skip(1).copied().chain([stream.len()]);
    let whole: Vec<&[u8]> = starts.iter().zip(ends).map(|(from, to)| &stream[from + 3..to]).collect();
    whole.into_iter().map(|part| &part[..part.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1)]).filter(|part| !part.is_empty()).collect()
}

/// What a browser needs: the shape of the film if it is in there, then the picture, and whether it stands on its own.
pub fn pack(stream: &[u8]) -> (Option<Vec<u8>>, Vec<u8>, bool) {
    let (mut set, mut picture, mut body, mut key) = (None, None, Vec::new(), false);
    for part in parts(stream) {
        match part[0] & 31 {
            7 => set = Some(part),
            8 => picture = Some(part),
            9 => {}
            kind => {
                key |= kind == 5;
                body.extend((part.len() as u32).to_be_bytes());
                body.extend(part);
            }
        }
    }
    let shape = set.zip(picture).filter(|(set, _)| set.len() > 3).map(|(set, picture)| {
        let mut shape = vec![1, set[1], set[2], set[3], 0xff, 0xe1];
        shape.extend((set.len() as u16).to_be_bytes());
        shape.extend(set);
        shape.push(1);
        shape.extend((picture.len() as u16).to_be_bytes());
        shape.extend(picture);
        shape
    });
    (shape, body, key)
}

/// Turns a screen into the colours an encoder wants, and makes it smaller on the way. Both sizes of the result are even.
pub fn colours(from: &[u8], (wide, high): (usize, usize), to: &mut Vec<u8>, (w, h): (usize, usize)) {
    to.clear();
    to.resize(w * h * 3 / 2, 0);
    let (light, tint) = to.split_at_mut(w * h);
    let columns: Vec<(usize, usize)> = (0..w).map(|x| (x * wide / w, ((x + 1) * wide / w).max(x * wide / w + 1))).collect();
    let mut row = vec![[0u32; 3]; w];
    let mut above = vec![[0u32; 3]; w];
    for y in 0..h {
        let (top, end) = (y * high / h, ((y + 1) * high / h).max(y * high / h + 1));
        if wide == w && high == h {
            for (pixel, four) in row.iter_mut().zip(from[top * wide * 4..].chunks_exact(4)) {
                *pixel = [four[2].into(), four[1].into(), four[0].into()];
            }
        } else {
            for (pixel, (left, right)) in row.iter_mut().zip(&columns) {
                let mut sum = [0u32; 3];
                for line in top..end {
                    for four in from[(line * wide + left) * 4..(line * wide + right) * 4].chunks_exact(4) {
                        sum = [sum[0] + u32::from(four[2]), sum[1] + u32::from(four[1]), sum[2] + u32::from(four[0])];
                    }
                }
                let count = ((end - top) * (right - left)) as u32;
                *pixel = sum.map(|one| one / count);
            }
        }
        for (out, [r, g, b]) in light[y * w..(y + 1) * w].iter_mut().zip(&row) {
            *out = (16 + ((47 * r + 157 * g + 16 * b + 128) >> 8)) as u8;
        }
        if y % 2 == 1 {
            for (out, (one, two)) in tint[y / 2 * w..(y / 2 + 1) * w].chunks_exact_mut(2).zip(above.chunks_exact(2).zip(row.chunks_exact(2))) {
                let [r, g, b] = [0, 1, 2].map(|at| ((one[0][at] + one[1][at] + two[0][at] + two[1][at] + 2) / 4) as i32);
                out[0] = (128 + ((-26 * r - 87 * g + 112 * b + 128) >> 8)) as u8;
                out[1] = (128 + ((112 * r - 102 * g - 10 * b + 128) >> 8)) as u8;
            }
        }
        std::mem::swap(&mut row, &mut above);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;

    fn hello(key: &SigningKey, bot: i64, user: i64, when: i64) -> String {
        let fields = [("auth_date", when.to_string()), ("query_id", "AA x".into()), ("user", format!(r#"{{"id":{user},"first_name":"Çağ"}}"#))];
        let text: Vec<String> = fields.iter().map(|(name, value)| format!("{name}={value}")).collect();
        let signature = URL_SAFE_NO_PAD.encode(key.sign(format!("{bot}:WebAppData\n{}", text.join("\n")).as_bytes()).to_bytes());
        let safe = |text: &str| text.bytes().map(|byte| if byte.is_ascii_alphanumeric() { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect::<String>();
        fields.iter().map(|(name, value)| format!("{name}={}", safe(value))).chain([format!("signature={signature}"), "hash=00".into()]).collect::<Vec<_>>().join("&")
    }

    #[test]
    fn trusts_only_telegram() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let seal = key.verifying_key().to_bytes();
        let good = hello(&key, 5, 11, 1000);
        assert!(trusted(&good, &seal, 5, 11, 1000, 1010));
        assert!(!trusted(&good, &SEAL, 5, 11, 1000, 1010), "somebody else signed it");
        assert!(!trusted(&good, &seal, 6, 11, 1000, 1010), "another bot");
        assert!(!trusted(&good, &seal, 5, 12, 1000, 1010), "another person");
        assert!(!trusted(&good, &seal, 5, 11, 2000, 2010), "an old page");
        assert!(!trusted(&good.replace("AA", "AB"), &seal, 5, 11, 1000, 1010), "changed on the way");
        assert!(!trusted(&format!("{good}&user=%7B%22id%22%3A12%7D"), &seal, 5, 11, 1000, 1010), "twice the same field");
        assert!(!trusted("", &seal, 5, 11, 0, 0) && !trusted("a=%zz", &seal, 5, 11, 0, 0) && !trusted("user=%", &seal, 0, 0, 0, 0));
        assert!(VerifyingKey::from_bytes(&SEAL).is_ok());
    }

    #[test]
    fn understands_fingers() {
        assert_eq!(act(&json!({ "move": [0.5, 7] })), Some(Act::Move(0.5, 1.0)));
        assert_eq!(act(&json!({ "click": 0 })), Some(Act::Click(0)));
        assert_eq!(act(&json!({ "type": "a", "enter": true })), Some(Act::Type("a".into(), true)));
        for bad in [json!({ "move": [1] }), json!({ "click": 9 }), json!({ "swipe": "x" }), json!({ "key": "k".repeat(50) }), json!([]), json!({})] {
            assert_eq!(act(&bad), None, "{bad}");
        }
    }

    #[test]
    fn keeps_pace() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        let at = |time: u64| start + Duration::from_millis(time);
        (0..6).for_each(|_| drop(pace.sent(at(0))));
        assert!(!pace.free() && pace.arrived(9, at(50)).is_none());
        assert!(pace.arrived(6, at(50)).is_none() && pace.free());
        pace.sent(at(3950));
        assert_eq!(pace.arrived(7, at(4000)), Some(2_400_000), "a quick way gets more");
        pace.sent(at(5000));
        assert_eq!(pace.arrived(8, at(6000)), Some(1_680_000), "a slow one less");
        assert!(pace.arrived(8, at(6100)).is_none());
    }

    #[test]
    fn packs_film() {
        let stream = [0, 0, 0, 1, 0x67, 66, 0xc0, 40, 1, 0, 0, 0, 1, 0x68, 9, 9, 0, 0, 1, 0x65, 5, 6, 7];
        let (shape, body, key) = pack(&stream);
        assert_eq!(shape.unwrap(), [1, 66, 0xc0, 40, 0xff, 0xe1, 0, 5, 0x67, 66, 0xc0, 40, 1, 1, 0, 3, 0x68, 9, 9]);
        assert!(key && body == [0, 0, 0, 4, 0x65, 5, 6, 7]);
        assert_eq!(pack(&[0, 0, 1, 0x41, 8]), (None, vec![0, 0, 0, 2, 0x41, 8], false));
    }

    #[test]
    fn turns_colours() {
        let mut out = Vec::new();
        let red: Vec<u8> = [0, 0, 255, 0].repeat(16);
        colours(&red, (4, 4), &mut out, (4, 4));
        assert!(out.len() == 24 && out[0].abs_diff(63) < 2 && out[16].abs_diff(102) < 2 && out[17].abs_diff(240) < 2, "{out:?}");
        let mut half = vec![0; 8 * 8 * 4];
        half[..8 * 4 * 4].fill(255);
        colours(&half, (8, 8), &mut out, (4, 4));
        assert!(out[0].abs_diff(235) < 2 && out[15].abs_diff(16) < 2 && out[16].abs_diff(128) < 2);
        colours(&vec![128; 7 * 5 * 4], (7, 5), &mut out, (4, 2));
        assert_eq!(out.len(), 12);
    }
}
