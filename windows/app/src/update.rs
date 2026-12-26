//! Asks GitHub for a newer version, says what is new and installs it when the person says so.
use crate::config::{note, Settings};
use crate::{lock, news, words, KAVRA};
use kavra_core::release::Release;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::{park_timeout, sleep};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

const PLACE: &str = "https://api.github.com/repos/ramazandetseli/mac-island/releases/latest";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub release: Release,
    /// How much of it is here, while it is coming.
    pub share: Option<f32>,
    pub trouble: bool,
}

/// Windows brings this program along since 2018.
pub fn curl(words: &[&str]) -> Command {
    let mut command = Command::new("curl.exe");
    command.args(["--silent", "--fail", "--location", "--user-agent", "Kavra"]).args(words).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000);
    command
}

pub fn ask() -> Option<Release> {
    let place = std::env::var("KAVRA_RELEASES").unwrap_or(PLACE.into());
    let said = curl(&["--max-time", "20", &place]).output().map_err(|trouble| note(&format!("update: {trouble}"))).ok()?;
    Release::read(&String::from_utf8_lossy(&said.stdout), words::turkish())
}

/// Looks when Kavra starts and every hour after that.
pub fn watch() {
    sleep(Duration::from_secs(5));
    // By the clock on the wall, because a sleeping laptop stops every timer.
    let mut looked = 0;
    loop {
        let now = chrono::Local::now().timestamp();
        let settings = Settings::load();
        if settings.updates && now - looked >= 3600 {
            if let Some(release) = ask() {
                looked = now;
                let new = release.newer(VERSION) && release.version != settings.skipped;
                let ready = new.then(|| release.clone());
                if std::mem::replace(&mut *lock(&KAVRA.ready), ready.clone()) != ready {
                    news();
                }
                // Whoever pressed Later is asked again a day after.
                let again = { let last = lock(&OFFERED); last.0 == release.version && now - last.1 < 86_400 };
                if new && !again {
                    offer(release);
                }
            }
        }
        crate::alive::count();
        park_timeout(Duration::from_secs(300));
    }
}

/// The person asked for it in the settings, so a skipped version counts too.
pub fn look() {
    std::thread::spawn(|| {
        if let Some(release) = ask().filter(|release| release.newer(VERSION)) {
            offer(release);
        }
    });
}

/// The version that was shown last, and when. It does not matter who asked for it.
static OFFERED: std::sync::Mutex<(String, i64)> = std::sync::Mutex::new((String::new(), 0));

fn offer(release: Release) {
    *lock(&OFFERED) = (release.version.clone(), chrono::Local::now().timestamp());
    *lock(&KAVRA.ready) = Some(release.clone());
    let mut offer = lock(&KAVRA.offer);
    if offer.is_none() {
        *offer = Some(Offer { release, ..Default::default() });
    }
    drop(offer);
    news();
}

/// From the line at the top of the panel: what is new, and the update itself if it is wanted at once.
pub fn show(now: bool) {
    let Some(release) = lock(&KAVRA.ready).clone() else { return };
    offer(release);
    if now {
        begin();
    }
}

pub fn begin() {
    let release = match lock(&KAVRA.offer).as_mut() {
        Some(offer) if offer.share.is_none() => {
            (offer.share, offer.trouble) = (Some(0.0), false);
            offer.release.clone()
        }
        _ => return,
    };
    news();
    std::thread::spawn(move || {
        let done = install(&release);
        if let Err(trouble) = &done {
            note(&format!("update: {trouble}"));
            if let Some(offer) = lock(&KAVRA.offer).as_mut() {
                (offer.share, offer.trouble) = (None, true);
            }
            news();
        }
    });
}

fn install(release: &Release) -> Result<(), String> {
    // A folder that nobody has prepared: an installer takes libraries from beside itself.
    let place = std::env::temp_dir().join(format!("Kavra-{}", kavra_core::wire::random(16)));
    std::fs::create_dir(&place).map_err(|trouble| trouble.to_string())?;
    let file = place.join("Kavra-windows.exe");
    let mut child = curl(&["--output", &file.to_string_lossy(), &release.link]).spawn().map_err(|trouble| trouble.to_string())?;
    while child.try_wait().map_err(|trouble| trouble.to_string())?.is_none() {
        let here = file.metadata().map_or(0, |about| about.len());
        if let Some(offer) = lock(&KAVRA.offer).as_mut() {
            offer.share = Some((here as f32 / release.size.max(1) as f32).min(0.99));
        }
        news();
        sleep(Duration::from_millis(200));
    }
    if digest(&file) != Some(release.digest.clone()) {
        let _ = std::fs::remove_file(&file);
        return Err("the file is not the one on GitHub".into());
    }
    if let Some(offer) = lock(&KAVRA.offer).as_mut() {
        offer.share = Some(1.0);
    }
    news();
    // Kavra goes away first, so that its files are free. The installer changes them and starts it again.
    let line = format!("/D /C \"ping -n 4 127.0.0.1 >nul & \"{}\" /P /UPDATE /R\"", file.display());
    Command::new("cmd").raw_arg(line).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|trouble| trouble.to_string())?;
    sleep(Duration::from_millis(900));
    unsafe {
        for (class, title) in [(PCWSTR::null(), HSTRING::from(words::l("Kavra settings", "Kavra ayarları"))), (w!("KavraBar"), HSTRING::from("Kavra Bar"))] {
            if let Ok(window) = FindWindowW(class, &title) {
                let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
    Ok(())
}

pub fn digest(file: &Path) -> Option<String> {
    let data = std::fs::read(file).ok()?;
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &data, &mut out) }.ok().ok()?;
    Some(out.iter().map(|byte| format!("{byte:02x}")).collect())
}
