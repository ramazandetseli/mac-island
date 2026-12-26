//! One more computer that uses Kavra today. It says no name and no number, only whether it is the first time this week and this month.
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};

/// What to send, or nothing when today is counted already. `last` is the day of the last time, as in 2026-12-26.
pub fn count(last: &str, today: NaiveDate, version: &str) -> Option<Value> {
    let last = last.trim().parse::<NaiveDate>().ok();
    // A clock that was wrong once must not silence it for years.
    let last = last.filter(|last| *last <= today);
    if last == Some(today) {
        return None;
    }
    let same = |test: &dyn Fn(NaiveDate) -> (i32, u32)| last.is_some_and(|last| test(last) == test(today));
    let week = !same(&|day| (day.iso_week().year(), day.iso_week().week()));
    let month = !same(&|day| (day.year(), day.month()));
    Some(json!({ "os": "windows", "version": version, "week": week, "month": month, "first": last.is_none() }))
}

/// The last lines of the log without the person's name, for a bug report.
pub fn log(text: &str, home: &str, names: &[String]) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut text = lines[lines.len().saturating_sub(25)..].join("\n");
    let mut hide: Vec<(String, &str)> = vec![(home.to_string(), "~")];
    hide.extend(names.iter().map(|name| (name.clone(), "…")));
    for (what, instead) in hide.into_iter().filter(|(what, _)| what.chars().count() > 2) {
        text = regex_lite::Regex::new(&format!("(?i){}", regex_lite::escape(&what))).map_or(text.clone(), |rule| rule.replace_all(&text, instead).into_owned());
    }
    let long = text.chars().count();
    text.chars().skip(long.saturating_sub(1200)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_once_a_day() {
        let day = |text: &str| text.parse::<NaiveDate>().unwrap();
        let said = |last: &str, today: &str| count(last, day(today), "1.2.3").map(|said| ["week", "month", "first"].map(|name| said[name].as_bool().unwrap()));
        assert_eq!(said("", "2026-12-26"), Some([true, true, true]));
        assert_eq!(said("2026-12-26", "2026-12-26"), None);
        assert_eq!(said("2026-12-26", "2026-12-27"), Some([false, false, false]));
        assert_eq!(said("2026-12-27", "2026-12-28"), Some([true, false, false]));
        assert_eq!(said("2026-12-31", "2027-01-01"), Some([false, true, false]), "one week has two years");
        assert_eq!(said("2099-01-01", "2026-12-26"), Some([true, true, true]));
        assert_eq!(count("", day("2026-12-26"), "1.2.3").unwrap().as_object().unwrap().len(), 5, "nothing else goes along");
    }

    #[test]
    fn hides_names() {
        assert_eq!(log("a\nC:\\Users\\Ann\\x on ANN-PC", "C:\\Users\\ann", &["ann-pc".into(), "ann".into()]), "a\n~\\x on …");
        assert_eq!(log(&"x\n".repeat(99), "", &[]).lines().count(), 25);
    }
}
