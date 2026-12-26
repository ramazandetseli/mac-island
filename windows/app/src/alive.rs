//! Counts this computer once a day, and takes ideas and bug reports to whoever builds Kavra.
use crate::config::{folder, home, Settings};
use crate::{phone, update, wire};
use serde_json::json;

/// Says "one more today", without anything that tells who or which computer it is. The settings can turn it off.
pub fn count() {
    // The machines that build and try Kavra are nobody.
    if !Settings::load().count || std::env::var_os("CI").is_some() && std::env::var_os("KAVRA_RELAY").is_none() {
        return;
    }
    let place = folder().join("counted");
    let today = chrono::Utc::now().date_naive();
    let last = std::fs::read_to_string(&place).unwrap_or_default();
    let Some(body) = kavra_core::alive::count(&last, today, update::VERSION) else { return };
    // Written first, so that whoever closes Kavra right now is not counted a second time.
    let _ = std::fs::write(&place, today.to_string());
    let sent = phone::relay().and_then(|relay| wire::ask(&relay, "", "POST", "/alive", "", body.to_string().as_bytes()));
    if !sent.is_some_and(|answer| answer.code == 200) {
        let _ = std::fs::write(place, last);
    }
}

/// What would go along with a bug report, so that the person can read it first.
pub fn log() -> String {
    let text = std::fs::read(folder().join("kavra.log")).unwrap_or_default();
    let names: Vec<String> = ["COMPUTERNAME", "USERNAME"].iter().filter_map(|name| std::env::var(name).ok()).collect();
    kavra_core::alive::log(&String::from_utf8_lossy(&text), &home().to_string_lossy(), &names)
}

pub fn send(bug: bool, text: &str, contact: &str, with_log: bool) -> bool {
    let body = json!({ "kind": if bug { "bug" } else { "idea" }, "text": text, "contact": contact, "os": "windows", "version": update::VERSION, "log": if with_log { log() } else { String::new() } });
    phone::relay().and_then(|relay| wire::ask(&relay, "", "POST", "/word", "", body.to_string().as_bytes())).is_some_and(|answer| answer.code == 200)
}
