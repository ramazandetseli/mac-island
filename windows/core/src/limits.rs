use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Window {
    pub left: u8,
    /// Seconds since 1970.
    pub renews: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Left {
    pub tool: String,
    pub five: Option<Window>,
    pub week: Option<Window>,
}

impl Left {
    /// The smaller of the two limits. A window that has renewed since it was read counts as full.
    pub fn least(&self, now: i64) -> Option<u8> {
        [&self.five, &self.week].into_iter().flatten().map(|window| if window.renews.is_some_and(|at| at < now) { 100 } else { window.left }).min()
    }

    /// Reads what `claude -p /usage` prints.
    pub fn from_usage(text: &str, now: DateTime<Local>) -> Option<Left> {
        let find = |name: &str| {
            let line = text.lines().find(|line| line.to_lowercase().contains(name))?;
            let end = line.find('%')?;
            let digits: String = line[..end].chars().rev().take_while(|letter| letter.is_ascii_digit() || *letter == '.').collect();
            let used: f64 = digits.chars().rev().collect::<String>().parse().ok()?;
            Some(Window { left: (100.0 - used.round()).clamp(0.0, 100.0) as u8, renews: renews(line, now) })
        };
        Some(Left { tool: "claude".into(), five: Some(find("current session")?), week: find("current week") })
    }

    pub fn from_codex(limits: &Value, at: i64) -> Option<Left> {
        let mut left = Left { tool: "codex".into(), ..Left::default() };
        for name in ["primary", "secondary"] {
            let row = &limits[name];
            let Some(used) = row["used_percent"].as_f64() else { continue };
            let renews = row["resets_at"].as_f64().map(|time| time as i64).or_else(|| Some(at + row["resets_in_seconds"].as_f64()? as i64));
            let window = Some(Window { left: (100.0 - used.ceil()).clamp(0.0, 100.0) as u8, renews });
            if row["window_minutes"].as_f64().unwrap_or(0.0) > 1440.0 { left.week = window } else { left.five = window }
        }
        (left.five.is_some() || left.week.is_some()).then_some(left)
    }
}

/// How much of the weekly limit each day took. Chats leave no tokens on this computer, but they do lower the limit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Share {
    days: std::collections::BTreeMap<String, u32>,
    used: Option<u8>,
    renews: i64,
}

impl Share {
    /// Takes a new reading, and says whether it has changed anything.
    pub fn read(&mut self, left: &Left, now: DateTime<Local>) -> bool {
        let Some(week) = &left.week else { return false };
        let (used, renews) = (100 - week.left.min(100), week.renews.unwrap_or(0));
        let same = (renews - self.renews).abs() < 7200;
        // The first reading says nothing about when that was used.
        let more = match self.used {
            None => 0,
            Some(old) if same => used.saturating_sub(old),
            Some(_) => used,
        };
        let old = self.clone();
        let today = now.date_naive();
        *self.days.entry(today.to_string()).or_default() += u32::from(more);
        let oldest = (today - chrono::Days::new(6)).to_string();
        self.days.retain(|day, _| *day >= oldest);
        (self.used, self.renews) = (Some(used), renews);
        *self != old
    }

    pub fn today(&self, now: DateTime<Local>) -> u32 {
        self.days.get(&now.date_naive().to_string()).copied().unwrap_or(0)
    }

    /// How much of this week's limit is gone. Nothing before the first reading.
    pub fn used(&self) -> Option<u8> {
        self.used
    }

    /// The last seven days, today at the end.
    pub fn week(&self, now: DateTime<Local>) -> [u64; 7] {
        std::array::from_fn(|at| self.days.get(&(now.date_naive() - chrono::Days::new(6 - at as u64)).to_string()).copied().unwrap_or(0).into())
    }
}

/// Reads "resets Dec 25 at 11pm (Europe/Istanbul)". Claude Code prints the computer's own time zone.
fn renews(line: &str, now: DateTime<Local>) -> Option<i64> {
    let text = line.split("resets ").nth(1)?;
    let text = text.split(" (").next()?.trim();
    let (day, hour) = match text.split_once(" at ") {
        Some((day, hour)) => (Some(day), hour),
        None => (None, text),
    };
    let hour = hour.to_lowercase();
    let (clock, late) = hour.strip_suffix("pm").map(|rest| (rest, true)).or_else(|| hour.strip_suffix("am").map(|rest| (rest, false)))?;
    let (hours, minutes) = clock.split_once(':').unwrap_or((clock, "0"));
    let time = NaiveTime::from_hms_opt(hours.trim().parse::<u32>().ok()? % 12 + if late { 12 } else { 0 }, minutes.parse().ok()?, 0)?;
    let local = |date: NaiveDate| Local.from_local_datetime(&NaiveDateTime::new(date, time)).earliest().map(|date| date.timestamp());
    let today = now.date_naive();
    match day {
        Some(day) if day.contains(',') => local(NaiveDate::parse_from_str(day, "%b %d, %Y").ok()?),
        Some(day) => {
            let date = |year: i32| NaiveDate::parse_from_str(&format!("{day}, {year}"), "%b %d, %Y").ok();
            local(date(today.year()).filter(|date| *date >= today.pred_opt().unwrap_or(today)).or_else(|| date(today.year() + 1))?)
        }
        None => local(today).filter(|at| *at > now.timestamp()).or_else(|| local(today.succ_opt()?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage() {
        let now = Local.with_ymd_and_hms(2026, 12, 25, 18, 27, 0).unwrap();
        let at = |y, m, d, h, n| Some(Local.with_ymd_and_hms(y, m, d, h, n, 0).unwrap().timestamp());
        let text = "You use your subscription\n\nCurrent session: 12% used · 27m of 5h · resets Dec 25 at 11pm (Europe/Istanbul)\nCurrent week (all models): 11% used · day 1 of 7 · resets Jan 1, 2027 at 8am (Europe/Istanbul)";
        let left = Left::from_usage(text, now).unwrap();
        assert_eq!(left.five, Some(Window { left: 88, renews: at(2026, 12, 25, 23, 0) }));
        assert_eq!(left.week, Some(Window { left: 89, renews: at(2027, 1, 1, 8, 0) }));
        assert_eq!(left.least(now.timestamp()), Some(88));
        assert_eq!(left.least(at(2026, 12, 25, 23, 30).unwrap()), Some(89));
        assert_eq!(renews("x resets 6:18pm (UTC)", now), at(2026, 12, 26, 18, 18));
        assert_eq!(renews("x resets Jan 2 at 12am", now), at(2027, 1, 2, 0, 0));
        assert!(Left::from_usage("Please run /login", now).is_none());
    }

    #[test]
    fn shares() {
        let day = |day, hour| Local.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap();
        let left = |left, renews| Left { week: Some(Window { left, renews: Some(renews) }), ..Left::default() };
        let mut share = Share::default();
        assert!(share.read(&left(80, 100_000), day(20, 9)) && share.today(day(20, 9)) == 0);
        assert!(share.read(&left(77, 100_060), day(20, 12)) && share.read(&left(75, 100_000), day(20, 20)));
        assert_eq!(share.today(day(20, 21)), 5);
        assert!(!share.read(&left(75, 100_000), day(20, 21)));
        share.read(&left(74, 100_000), day(21, 9));
        share.read(&left(98, 700_000), day(21, 12));
        assert_eq!(share.week(day(22, 9)), [0, 0, 0, 0, 5, 3, 0], "a new week starts from nothing");
        let kept: Share = serde_json::from_str(&serde_json::to_string(&share).unwrap()).unwrap();
        assert_eq!(kept, share);
    }

    #[test]
    fn codex() {
        let left = Left::from_codex(&serde_json::json!({"primary": {"used_percent": 12.4, "window_minutes": 300, "resets_in_seconds": 60}, "secondary": {"used_percent": 60, "window_minutes": 10080, "resets_at": 4_000_000_000_i64}}), 1000).unwrap();
        assert_eq!((left.five.unwrap(), left.week.unwrap().left), (Window { left: 87, renews: Some(1060) }, 40));
        assert!(Left::from_codex(&serde_json::json!({}), 0).is_none());
    }
}
