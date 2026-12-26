use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub key: String,
    pub name: String,
    /// What to open: a program, a shortcut or an entry of the shell's apps folder.
    pub open: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "auto" is the language of Windows.
    pub language: String,
    pub icon: f64,
    pub grow: f64,
    pub gap: f64,
    pub round: f64,
    pub solid: f64,
    pub look: String,
    pub tint: String,
    pub hide: String,
    pub names: bool,
    pub clock: bool,
    pub start: bool,
    pub island: bool,
    /// The network, the sound and the battery beside the clock.
    pub tray: bool,
    /// A line at the right end that shows the desktop.
    pub desk: bool,
    /// The start button opens Kavra's own search.
    pub launcher: bool,
    /// The Windows key does too.
    pub winkey: bool,
    pub find_projects: bool,
    pub find_files: bool,
    pub engine: String,
    pub limits: bool,
    /// Offer to connect Claude while its limit is not known.
    pub offer_claude: bool,
    /// The song on the panel, with its buttons.
    pub music: bool,
    /// The island says when a job is done.
    pub done: bool,
    /// Claude Code's questions open on the island.
    pub door: bool,
    /// Prices on the panel.
    pub market: bool,
    /// Snow around New Year.
    pub season: bool,
    /// Kavra takes the place of the Windows taskbar. Otherwise it is only an island on it.
    pub taskbar: bool,
    pub autostart: bool,
    pub welcome: bool,
    /// The page of the tour, from 1. It is 0 when nobody needs it.
    pub tour: u32,
    /// Say when there is a new version.
    pub updates: bool,
    /// Counts this computer once a day, without saying which one it is.
    pub count: bool,
    /// The version that the person does not want.
    pub skipped: String,
    /// Grows when a new version has to change what an older one saved.
    pub edition: u32,
    pub pins: Option<Vec<Pin>>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: "auto".into(),
            icon: 34.0,
            grow: 1.75,
            gap: 8.0,
            round: 18.0,
            solid: 0.92,
            look: "night".into(),
            tint: "#2b3a55".into(),
            hide: "never".into(),
            names: true,
            clock: true,
            start: true,
            island: true,
            tray: true,
            desk: true,
            launcher: true,
            winkey: true,
            find_projects: true,
            find_files: true,
            engine: "google".into(),
            limits: true,
            offer_claude: true,
            music: true,
            done: true,
            door: false,
            market: false,
            season: true,
            taskbar: false,
            autostart: false,
            welcome: true,
            tour: 0,
            updates: true,
            count: true,
            skipped: String::new(),
            edition: 0,
            pins: None,
        }
    }
}

pub fn folder() -> PathBuf {
    let base = std::env::var_os("KAVRA_HOME").or_else(|| std::env::var_os("APPDATA")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Kavra")
}

/// The list of prices. The person can change it in the settings.
pub fn assets() -> Vec<kavra_core::market::Asset> {
    let list = std::fs::read(folder().join("market.json")).ok().and_then(|data| serde_json::from_slice::<Vec<kavra_core::market::Asset>>(&data).ok());
    let list = list.unwrap_or_else(|| kavra_core::market::first(crate::words::turkish()));
    list.into_iter().filter(|asset| !asset.symbol.trim().is_empty()).take(8).collect()
}

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

impl Settings {
    pub fn load() -> Settings {
        let text = std::fs::read(folder().join("settings.json")).unwrap_or_default();
        let mut settings = serde_json::from_slice::<Settings>(&text).unwrap_or_default().tidy();
        if settings.edition < 2 {
            // There are two ways to use Kavra now, so it asks once which one it should be.
            settings.taskbar = false;
            settings.welcome = true;
            settings.edition = 2;
        }
        if settings.edition < 3 {
            // The phone is new, so everybody sees the tour once.
            settings.tour = (!settings.welcome).into();
            settings.edition = 3;
        }
        settings
    }

    pub fn save(&self) {
        let folder = folder();
        let _ = std::fs::create_dir_all(&folder);
        if let Ok(text) = serde_json::to_vec_pretty(self) {
            let new = folder.join("settings.new");
            if std::fs::write(&new, text).is_ok() {
                let _ = std::fs::rename(new, folder.join("settings.json"));
            }
        }
    }

    /// Takes the fields the interface sent. Pins have their own commands.
    pub fn with(&self, change: &Value) -> Option<Settings> {
        let mut all = serde_json::to_value(self).ok()?;
        for (name, value) in change.as_object()?.iter().filter(|(name, _)| *name != "pins") {
            *all.get_mut(name)? = value.clone();
        }
        Some(serde_json::from_value::<Settings>(all).ok()?.tidy())
    }

    /// Keeps an app in the bar, or takes it out.
    pub fn pin(&mut self, key: &str, app: Option<Pin>) {
        let pins = self.pins.get_or_insert_default();
        pins.retain(|pin| pin.key != key);
        pins.extend(app);
    }

    /// The switches that the island's menu shows, by name.
    pub fn switch(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "limits" => &mut self.limits,
            "music" => &mut self.music,
            "done" => &mut self.done,
            "door" => &mut self.door,
            "market" => &mut self.market,
            "season" => &mut self.season,
            "updates" => &mut self.updates,
            "autostart" => &mut self.autostart,
            _ => return None,
        })
    }

    fn tidy(mut self) -> Settings {
        self.icon = self.icon.clamp(24.0, 64.0);
        self.grow = self.grow.clamp(1.0, 2.4);
        self.gap = self.gap.clamp(2.0, 20.0);
        self.round = self.round.clamp(0.0, 36.0);
        self.solid = self.solid.clamp(0.15, 1.0);
        if self.tint.len() != 7 || !self.tint.starts_with('#') || !self.tint[1..].chars().all(|letter| letter.is_ascii_hexdigit()) {
            self.tint = Settings::default().tint;
        }
        self
    }
}

pub fn note(text: &str) {
    use std::io::Write;
    let path = folder().join("kavra.log");
    if path.metadata().is_ok_and(|about| about.len() > 200_000) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {text}", chrono::Local::now().format("%F %T"));
    }
}
