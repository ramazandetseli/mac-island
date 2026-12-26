//! The way from the phone to the live screen, over Cloudflare's free tunnel. It is encrypted, needs no account, and is only there while the screen is.
use crate::config::{folder, note};
use crate::update::{curl, digest};
use std::io::{BufRead, BufReader};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::*;

const RELEASE: &str = "https://api.github.com/repos/cloudflare/cloudflared/releases/latest";

pub fn tool() -> PathBuf {
    folder().join("tools").join("cloudflared.exe")
}

/// Takes the tool from Cloudflare's own page, and only keeps it when it is the file that GitHub names there.
pub fn download() -> Result<(), String> {
    let said = curl(&["--max-time", "30", RELEASE]).output().map_err(|trouble| trouble.to_string())?;
    let release: serde_json::Value = serde_json::from_slice(&said.stdout).map_err(|trouble| trouble.to_string())?;
    let files = release["assets"].as_array().cloned().unwrap_or_default();
    let file = files.iter().find(|file| file["name"] == "cloudflared-windows-amd64.exe").ok_or("no file for Windows")?;
    let (link, sum) = (file["browser_download_url"].as_str().unwrap_or(""), file["digest"].as_str().and_then(|sum| sum.strip_prefix("sha256:")).unwrap_or(""));
    if !link.starts_with("https://github.com/cloudflare/cloudflared/releases/download/") || sum.len() != 64 {
        return Err("the page looks different".into());
    }
    let place = tool();
    let new = place.with_extension("new");
    std::fs::create_dir_all(place.parent().unwrap_or(&place)).map_err(|trouble| trouble.to_string())?;
    let done = curl(&["--max-time", "900", "--output", &new.to_string_lossy(), link]).status().is_ok_and(|state| state.success());
    if !done || digest(&new).as_deref() != Some(sum) {
        let _ = std::fs::remove_file(&new);
        return Err("the file did not arrive whole".into());
    }
    std::fs::rename(&new, &place).map_err(|trouble| trouble.to_string())
}

pub struct Tunnel {
    child: Child,
    job: HANDLE,
}

unsafe impl Send for Tunnel {}

impl Tunnel {
    /// Starts the tool. It says its address through "up", and "down" comes when it ends.
    pub fn start(port: u16, up: impl Fn(String) + Send + 'static, down: impl Fn(String) + Send + 'static) -> Result<Tunnel, String> {
        let empty = tool().with_file_name("empty.yml");
        std::fs::write(&empty, "").map_err(|trouble| trouble.to_string())?;
        let mut child = Command::new(tool())
            .args(["tunnel", "--no-autoupdate", "--config", &empty.to_string_lossy(), "--protocol", "http2", "--url", &format!("http://127.0.0.1:{port}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|trouble| trouble.to_string())?;
        // Whatever happens to Kavra, the way in closes with it.
        let job = unsafe {
            let job = CreateJobObjectW(None, None).map_err(|trouble| trouble.to_string())?;
            let mut rules = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            rules.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let _ = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &rules as *const _ as *const _, std::mem::size_of_val(&rules) as u32);
            let _ = AssignProcessToJobObject(job, HANDLE(child.as_raw_handle()));
            job
        };
        let voice = child.stderr.take().ok_or("no voice")?;
        std::thread::spawn(move || {
            let (mut host, mut told, mut trouble) = (None, false, String::new());
            for line in BufReader::new(voice).lines().map_while(Result::ok) {
                host = host.or_else(|| address(&line));
                if let Some((_, text)) = line.split_once(" ERR ") {
                    trouble = text.chars().take(200).collect();
                }
                if let Some(host) = host.as_ref().filter(|_| !told && line.contains("Registered tunnel connection")) {
                    told = true;
                    up(host.clone());
                }
            }
            down(trouble);
        });
        Ok(Tunnel { child, job })
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = unsafe { CloseHandle(self.job) };
    }
}

fn address(line: &str) -> Option<String> {
    let from = line.find("https://")?;
    let link: String = line[from..].chars().take_while(|one| one.is_ascii_alphanumeric() || ":/.-".contains(*one)).collect();
    let name = link.strip_prefix("https://")?.trim_end_matches('/').strip_suffix(".trycloudflare.com")?;
    (!name.is_empty() && name != "api" && !name.contains(['/', '.'])).then(|| format!("https://{name}.trycloudflare.com"))
}

/// Waits until the new address works everywhere. It asks Cloudflare itself, so that this network does not remember a no.
pub fn wait(link: &str) {
    let end = Instant::now() + Duration::from_secs(40);
    std::thread::sleep(Duration::from_secs(3));
    while Instant::now() < end {
        let said = curl(&["--max-time", "5", "--doh-url", "https://cloudflare-dns.com/dns-query", &format!("{link}/ok")]).output();
        if said.is_ok_and(|said| said.stdout == b"kavra") {
            return;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    note("tunnel: the address is slow");
}
