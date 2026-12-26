//! Claude Code's questions on the island. `kavra.exe --door` runs beside the question in the terminal, and the first answer counts.
use crate::config::{folder, home, note};
use crate::{lock, news, KAVRA};
use kavra_core::door::{bare, reply, settings, settled, Answer, Ask};
use serde_json::Value;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::thread::{park_timeout, sleep, Thread};
use std::time::Duration;
use windows::core::HSTRING;
use windows::Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS};
use windows::Win32::Foundation::{CloseHandle, HANDLE, UNICODE_STRING, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};

fn place() -> PathBuf {
    folder().join("door")
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn process(id: u32) -> Option<Handle> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, id).ok().map(Handle) }
}

impl Handle {
    fn alive(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }

    /// The words the process was started with.
    fn words(&self) -> String {
        let mut buffer = vec![0u64; 9000];
        let read = unsafe { NtQueryInformationProcess(self.0, PROCESSINFOCLASS(60), buffer.as_mut_ptr() as *mut _, (buffer.len() * 8) as u32, std::ptr::null_mut()) };
        if read.is_err() {
            return String::new();
        }
        unsafe {
            let text = &*(buffer.as_ptr() as *const UNICODE_STRING);
            if text.Buffer.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(text.Buffer.0, text.Length as usize / 2)) }
        }
    }
}

fn alive(id: u32) -> bool {
    id > 4 && process(id).is_some_and(|process| process.alive())
}

/// Every process: its id, its parent and its name.
fn all() -> Vec<(u32, u32, String)> {
    let mut found = Vec::new();
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Handle) else { return found };
        let mut one = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list.0, &mut one).is_ok();
        while more {
            let end = one.szExeFile.iter().position(|letter| *letter == 0).unwrap_or(one.szExeFile.len());
            found.push((one.th32ProcessID, one.th32ParentProcessID, String::from_utf16_lossy(&one.szExeFile[..end]).to_lowercase()));
            more = Process32NextW(list.0, &mut one).is_ok();
        }
    }
    found
}

/// Claude Code may start its helpers through a shell, so shells are skipped.
fn ancestor() -> Option<u32> {
    let all = all();
    let mut id = std::process::id();
    for _ in 0..8 {
        id = all.iter().find(|one| one.0 == id)?.1;
        let name = &all.iter().find(|one| one.0 == id)?.2;
        if !["bash.exe", "sh.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "conhost.exe"].contains(&name.as_str()) {
            return Some(id);
        }
    }
    None
}

fn children(of: u32) -> HashSet<u32> {
    all().into_iter().filter(|one| one.1 == of).map(|one| one.0).collect()
}

fn host() -> bool {
    std::fs::read_to_string(place().join("here")).ok().and_then(|id| id.trim().parse().ok()).is_some_and(alive)
}

fn tail(path: &str) -> String {
    let read = || -> std::io::Result<String> {
        let mut file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        file.seek(SeekFrom::Start(size.saturating_sub(400_000)))?;
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        Ok(String::from_utf8_lossy(&data).into_owned())
    };
    read().unwrap_or_default()
}

/// Claude Code's side: says what it asks, waits for an answer and prints it. Printing nothing leaves it to the terminal.
pub fn wait() {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    if let Some(said) = answer(&input) {
        let _ = std::io::stdout().write_all(said.as_bytes());
        let _ = std::io::stdout().flush();
    }
}

fn answer(input: &[u8]) -> Option<String> {
    // Jobs from the phone ask on the phone.
    if std::env::var_os("KAVRA_JOB").is_some() || !host() {
        return None;
    }
    let raw: Value = serde_json::from_slice(input).ok()?;
    let id = format!("{}-{}", std::process::id(), chrono::Local::now().timestamp_millis());
    let ask = Ask::read(&raw, id, std::process::id())?;
    let (file, answer) = (place().join(format!("{}.json", ask.id)), place().join(format!("{}.answer", ask.id)));
    let new = place().join(format!("{}.new", ask.id));
    std::fs::write(&new, serde_json::to_vec(&ask).ok()?).ok()?;
    std::fs::rename(&new, &file).ok()?;
    let said = listen(&ask, &raw, &answer);
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&answer);
    said.and_then(|said| reply(&said, &raw["tool_input"]))
}

fn listen(ask: &Ask, raw: &Value, answer: &Path) -> Option<Answer> {
    let claude = ancestor().and_then(|id| process(id).map(|process| (id, process)));
    let command = if matches!(ask.tool.as_str(), "Bash" | "PowerShell") { bare(&ask.detail) } else { String::new() };
    let before = claude.as_ref().map(|(id, _)| children(*id)).unwrap_or_default();
    let mut seen = before;
    for step in 1..14_000 {
        sleep(Duration::from_millis(250));
        if let Ok(said) = std::fs::read(answer) {
            return serde_json::from_slice(&said).ok();
        }
        if step % 4 != 0 {
            continue;
        }
        if claude.as_ref().is_some_and(|(_, process)| !process.alive()) || !host() || settled(&tail(raw["transcript_path"].as_str().unwrap_or("")), &ask.tool, &raw["tool_input"]) {
            return None;
        }
        // A command that was allowed in the terminal runs as a new process under Claude Code.
        if let Some((id, _)) = claude.as_ref().filter(|_| !command.is_empty()) {
            let now = children(*id);
            let ours = now.difference(&seen).any(|new| *new != std::process::id() && process(*new).is_some_and(|process| bare(&process.words()).contains(&command)));
            if ours {
                return None;
            }
            seen.extend(now);
        }
    }
    None
}

// ---- Kavra's side

static WATCH: OnceLock<Thread> = OnceLock::new();

pub fn start() {
    let _ = WATCH.set(std::thread::spawn(watch).thread().clone());
}

/// The switch was moved.
pub fn stir() {
    if !lock(&KAVRA.settings).door {
        // This also wakes the thread that waits for a change in the folder.
        let _ = std::fs::remove_file(place().join("here"));
    }
    if let Some(thread) = WATCH.get() {
        thread.unpark();
    }
}

pub fn has_claude() -> bool {
    home().join(".claude").is_dir()
}

fn watch() {
    if lock(&KAVRA.settings).door {
        // Kavra may stand somewhere else now, or an update took the line out.
        connect(true);
    }
    loop {
        if !lock(&KAVRA.settings).door {
            tell(vec![]);
            park_timeout(Duration::from_secs(86_400));
            continue;
        }
        let _ = std::fs::create_dir_all(place());
        for old in std::fs::read_dir(place()).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(old.path());
        }
        let _ = std::fs::write(place().join("here"), std::process::id().to_string());
        let Ok(change) = (unsafe { FindFirstChangeNotificationW(&HSTRING::from(place().as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME) }) else {
            park_timeout(Duration::from_secs(60));
            continue;
        };
        while lock(&KAVRA.settings).door {
            let open = look();
            // Sleeps until a file comes. While something is open, it looks whether the question is still there.
            unsafe {
                WaitForSingleObject(change, if open { 700 } else { u32::MAX });
                let _ = FindNextChangeNotification(change);
            }
        }
        let _ = unsafe { FindCloseChangeNotification(change) };
    }
}

fn look() -> bool {
    let files: Vec<PathBuf> = std::fs::read_dir(place()).into_iter().flatten().flatten().map(|file| file.path()).collect();
    let mut found = Vec::new();
    for file in files.iter().filter(|file| file.extension().is_some_and(|end| end == "json")) {
        let Some(ask) = std::fs::read(file).ok().and_then(|data| serde_json::from_slice::<Ask>(&data).ok()) else { continue };
        if !alive(ask.process) {
            let _ = std::fs::remove_file(file);
        } else if !files.contains(&file.with_extension("answer")) {
            found.push(ask);
        }
    }
    // Those already on the screen keep their place.
    let old = lock(&KAVRA.asks).clone();
    let mut next: Vec<Ask> = old.iter().filter(|ask| found.contains(ask)).cloned().collect();
    next.extend(found.into_iter().filter(|ask| !old.contains(ask)));
    let open = !next.is_empty();
    tell(next);
    open
}

fn tell(next: Vec<Ask>) {
    let mut asks = lock(&KAVRA.asks);
    if *asks != next {
        *asks = next;
        drop(asks);
        news();
    }
}

pub fn say(ask: &Ask, answer: &Answer) {
    let (new, file) = (place().join(format!("{}.said", ask.id)), place().join(format!("{}.answer", ask.id)));
    if serde_json::to_vec(answer).is_ok_and(|data| std::fs::write(&new, data).is_ok()) {
        let _ = std::fs::rename(new, file);
    }
    lock(&KAVRA.asks).retain(|one| one.id != ask.id);
    news();
}

/// Puts Kavra's line into Claude Code's settings, or takes it out again.
pub fn connect(on: bool) -> bool {
    let done = write(on);
    if !done {
        note("door: Claude Code's settings could not be changed");
    }
    done
}

fn write(on: bool) -> bool {
    let file = home().join(".claude").join("settings.json");
    if !has_claude() || std::fs::symlink_metadata(&file).is_ok_and(|about| about.file_type().is_symlink()) {
        return !on;
    }
    let old = match std::fs::read(&file) {
        Ok(old) => Some(old),
        Err(trouble) if trouble.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return false,
    };
    if old.is_none() && !on {
        return true;
    }
    let Some(program) = std::env::current_exe().ok().map(|path| path.to_string_lossy().into_owned()) else { return false };
    let Some(next) = settings(old.as_deref(), on.then_some(&program)) else { return false };
    if old.as_ref().and_then(|old| serde_json::from_slice::<Value>(old).ok()).as_ref() == Some(&next) {
        return true;
    }
    if let (Some(old), true) = (&old, on) {
        let _ = std::fs::create_dir_all(folder());
        if std::fs::write(folder().join("claude-settings-backup.json"), old).is_err() {
            return false;
        }
    }
    let new = file.with_extension("json.kavra");
    serde_json::to_vec_pretty(&next).is_ok_and(|data| std::fs::write(&new, data).is_ok()) && std::fs::rename(new, file).is_ok()
}
