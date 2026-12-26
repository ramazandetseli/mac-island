//! Jobs from the phone. Claude Code does them in one of the person's projects. Every command asks on the phone, nothing is deleted, and a copy is made first.
use crate::config::{folder, note};
use crate::phone::Saved;
use crate::words::l;
use crate::{lock, KAVRA};
use kavra_core::risk::{risks, Place, Risk};
use kavra_core::jobs::{SHOWN, clip, events, look, request, rules, verdict, Event};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Running,
    Finished,
    Failed,
    Stopped,
}

#[derive(Clone, Debug)]
struct Job {
    name: String,
    path: PathBuf,
    state: State,
    session: Option<String>,
    doing: String,
    answer: String,
    files: BTreeSet<String>,
    copy: Option<PathBuf>,
    process: u32,
    card: i64,
}

#[derive(Default)]
struct Desk {
    next: u32,
    drafts: HashMap<u32, (String, Vec<PathBuf>)>,
    jobs: HashMap<u32, Job>,
    /// The next message belongs to this job.
    follow: Option<u32>,
}

static DESK: LazyLock<Mutex<Desk>> = LazyLock::new(Mutex::default);

fn button(text: impl Into<String>, data: String) -> Value {
    json!({ "text": text.into(), "callback_data": data })
}

fn name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
}

// ---- what comes from the phone

/// A message that starts a job, or goes on with one. Says whether it was one.
pub fn hear(saved: &Saved, text: &str) -> bool {
    let word = text.split_whitespace().next().unwrap_or("").to_lowercase();
    let follow = lock(&DESK).follow.take();
    if ["/job", "/is", "/iş"].contains(&word.as_str()) {
        let goal = text[text.split_whitespace().next().unwrap_or("").len()..].trim();
        if goal.is_empty() {
            saved.write(l("Write the job after it: /job run the tests", "İşi yanına yaz: /is testleri çalıştır"), None);
        } else {
            draft(saved, goal);
        }
        return true;
    }
    if let Some(id) = follow {
        start(saved.clone(), id, text.into());
        return true;
    }
    false
}

/// Offers to make a job of a text that went to the clipboard.
pub fn offer(text: &str) -> Value {
    let mut desk = lock(&DESK);
    desk.next += 1;
    let id = desk.next;
    desk.drafts.insert(id, (text.into(), vec![]));
    if desk.drafts.len() > 20 {
        let old = desk.drafts.keys().min().copied();
        old.and_then(|old| desk.drafts.remove(&old));
    }
    json!({ "inline_keyboard": [[button(l("Give it to Claude as a job", "Claude'a iş olarak ver"), format!("task:{id}"))]] })
}

pub fn draft(saved: &Saved, goal: &str) {
    let mut seen = std::collections::HashSet::new();
    let sessions = lock(&KAVRA.facts).snapshot.sessions.clone();
    let places: Vec<PathBuf> = sessions.iter().filter(|work| !work.cwd.is_empty() && seen.insert(work.cwd.to_lowercase())).map(|work| PathBuf::from(&work.cwd)).filter(|path| path.is_dir()).take(8).collect();
    if places.is_empty() {
        return saved.write(l("I know no project yet. Use Claude Code once in a project on the computer, then it shows up here.", "Henüz bildiğim proje yok. Bilgisayarda bir projede Claude Code'u bir kez kullan, sonra burada görünür."), None);
    }
    let id = {
        let mut desk = lock(&DESK);
        desk.next += 1;
        let id = desk.next;
        desk.drafts.insert(id, (goal.into(), places.clone()));
        id
    };
    let mut rows: Vec<Value> = places.iter().enumerate().map(|(at, path)| json!([button(clip(&name(path), 40), format!("go:{id}:{at}"))])).collect();
    rows.push(json!([button(l("Cancel", "Vazgeç"), format!("drop:{id}"))]));
    saved.write(&format!("{}\n\n{}", l("Where should I do it?", "Nerede yapayım?"), clip(goal, 300)), Some(json!({ "inline_keyboard": rows })));
}

pub fn list(saved: &Saved) {
    let jobs = lock(&DESK).jobs.clone();
    if jobs.is_empty() {
        return saved.write(l("No jobs yet. Start one with /job and what you want done.", "Henüz iş yok. Başlatmak için /is yazıp yanına ne istediğini ekle."), None);
    }
    let mut ids: Vec<u32> = jobs.keys().copied().collect();
    ids.sort_unstable();
    for id in ids.iter().rev().take(5).rev() {
        saved.write(&words(&jobs[id]), Some(buttons(*id, &jobs[id])));
    }
}

/// A button on one of our messages. Says whether it was ours.
pub fn press(saved: &Saved, data: &str, message: i64) -> bool {
    let parts: Vec<&str> = data.split(':').collect();
    let number = |at: usize| parts.get(at).and_then(|part| part.parse::<u32>().ok());
    match (parts[0], number(1)) {
        ("task", Some(id)) => {
            let old = lock(&DESK).drafts.remove(&id);
            match old {
                Some((text, _)) => draft(saved, &text),
                None => saved.rewrite(message, l("This is too old. Send the text again.", "Bu eskimiş. Metni yeniden gönder."), None),
            }
        }
        ("drop", id) => {
            id.and_then(|id| lock(&DESK).drafts.remove(&id));
            saved.rewrite(message, l("Cancelled.", "Vazgeçildi."), None);
        }
        ("go", Some(id)) => {
            let Some((goal, places)) = lock(&DESK).drafts.remove(&id) else {
                saved.rewrite(message, l("This is too old. Send the text again.", "Bu eskimiş. Metni yeniden gönder."), None);
                return true;
            };
            let Some(path) = number(2).and_then(|at| places.get(at as usize)).cloned() else { return true };
            let running = lock(&DESK).jobs.values().filter(|job| job.state == State::Running).map(|job| job.path.clone()).collect::<Vec<_>>();
            if running.contains(&path) || running.len() >= 3 {
                lock(&DESK).drafts.insert(id, (goal, places));
                saved.write(l("A job is already running there, or three are running in all. Wait for it or stop it first.", "Orada zaten bir iş çalışıyor ya da toplam üç iş var. Bitmesini bekle ya da önce durdur."), None);
                return true;
            }
            saved.rewrite(message, &format!("{}: {}", name(&path), clip(&goal, 1000)), None);
            let id = {
                let mut desk = lock(&DESK);
                desk.next += 1;
                let id = desk.next;
                desk.jobs.insert(id, Job { name: name(&path), path, state: State::Finished, session: None, doing: String::new(), answer: String::new(), files: BTreeSet::new(), copy: None, process: 0, card: 0 });
                id
            };
            start(saved.clone(), id, goal);
        }
        ("stop", Some(id)) => stop(id),
        ("more", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some(job) = job.filter(|job| job.state != State::Running) {
                lock(&DESK).follow = Some(id);
                saved.write(&l(format!("Write what comes next in {}.", job.name), format!("{} için sıradaki isteğini yaz.", job.name)), None);
            }
        }
        ("diff", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some(job) = job {
                saved.write(&changes(&job), None);
            }
        }
        ("undo", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some(job) = job.filter(|job| job.state != State::Running && job.copy.is_some()) {
                let text = l(
                    format!("Put {} back to how it was before this job? Your own changes since then go back too. What disappears is moved into Kavra's folder, not deleted.", job.name),
                    format!("{} bu işten önceki haline dönsün mü? O zamandan beri senin yaptıkların da geri alınır. Kaybolan dosyalar silinmez, Kavra'nın klasörüne taşınır.", job.name),
                );
                saved.write(&text, Some(json!({ "inline_keyboard": [[button(l("Yes, undo", "Evet, geri al"), format!("back:{id}")), button(l("No", "Hayır"), "drop:0".into())]] })));
            }
        }
        ("back", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some((job, copy)) = job.filter(|job| job.state != State::Running).and_then(|job| job.copy.clone().map(|copy| (job, copy))) {
                saved.rewrite(message, l("Undoing…", "Geri alıyorum…"), None);
                let text = match restore(&copy, &job.path) {
                    Ok(aside) => l(format!("{} is back to how it was before the job. What was there in between is in {}", job.name, aside.display()), format!("{} işten önceki haline döndü. Aradaki hali burada: {}", job.name, aside.display())),
                    Err(trouble) => {
                        note(&format!("undo: {trouble}"));
                        l(format!("I could not undo all of it. Nothing was lost: the copy is in {}", copy.display()), format!("Hepsini geri alamadım. Bir şey kaybolmadı, yedek burada: {}", copy.display()))
                    }
                };
                saved.rewrite(message, &text, None);
            }
        }
        ("yes" | "no" | "sure", _) => decide(saved, parts.get(1).copied().unwrap_or(""), parts[0] != "no", parts[0] == "sure", message),
        _ => return false,
    }
    true
}

// ---- the work

fn words(job: &Job) -> String {
    let head = match job.state {
        State::Running => l(format!("Working on {}", job.name), format!("{} üzerinde çalışıyor", job.name)),
        State::Finished => l(format!("Done: {}", job.name), format!("Bitti: {}", job.name)),
        State::Failed => l(format!("Did not finish: {}", job.name), format!("Tamamlanamadı: {}", job.name)),
        State::Stopped => l(format!("Stopped: {}", job.name), format!("Durduruldu: {}", job.name)),
    };
    let more = if job.state == State::Running { &job.doing } else { &job.answer };
    let files = if job.state != State::Running && !job.files.is_empty() { l(format!("\n\n{} files changed", job.files.len()), format!("\n\n{} dosya değişti", job.files.len())) } else { String::new() };
    if more.is_empty() { head + &files } else { format!("{head}\n\n{more}{files}") }
}

fn buttons(id: u32, job: &Job) -> Value {
    if job.state == State::Running {
        return json!({ "inline_keyboard": [[button(l("Stop", "Durdur"), format!("stop:{id}"))]] });
    }
    let mut first = vec![button(l("Go on", "Devam et"), format!("more:{id}"))];
    if !job.files.is_empty() {
        first.push(button(l("Changes", "Değişiklikler"), format!("diff:{id}")));
    }
    let mut rows = vec![json!(first)];
    if job.copy.is_some() {
        rows.push(json!([button(l("Undo", "Geri al"), format!("undo:{id}"))]));
    }
    json!({ "inline_keyboard": rows })
}

fn asks() -> PathBuf {
    folder().join("asks")
}

fn start(saved: Saved, id: u32, goal: String) {
    {
        let mut desk = lock(&DESK);
        let Some(job) = desk.jobs.get_mut(&id).filter(|job| job.state != State::Running) else { return };
        (job.state, job.doing, job.answer) = (State::Running, String::new(), String::new());
        job.files.clear();
    }
    std::thread::spawn(move || {
        crate::words::to_phone();
        let job = lock(&DESK).jobs[&id].clone();
        let card = saved.write_id(&words(&job), Some(buttons(id, &job)));
        change(id, |job| job.card = card);
        let end = match save(&job.path) {
            Err(trouble) => {
                note(&format!("backup: {trouble}"));
                Err(l(format!("I could not make a copy of {} first, so I did not start. Is it very big, or is the disk full?", job.name), format!("{} önce yedeklenemedi, bu yüzden başlamadım. Çok büyük olabilir ya da disk dolu olabilir.", job.name)))
            }
            Ok(copy) => {
                change(id, |job| job.copy = Some(copy));
                awake(true);
                let end = run(&saved, id, &goal);
                awake(false);
                end
            }
        };
        change(id, |job| {
            if job.state == State::Running {
                job.state = if end.is_ok() { State::Finished } else { State::Failed };
            }
            job.process = 0;
            if let Err(trouble) = &end {
                job.answer = trouble.clone();
            }
        });
        let job = lock(&DESK).jobs[&id].clone();
        if card != 0 {
            saved.rewrite(card, &words(&Job { answer: String::new(), files: BTreeSet::new(), ..job.clone() }), None);
        }
        saved.write(&words(&job), Some(buttons(id, &job)));
    });
}

/// A laptop does not fall asleep in the middle of a job, unless its battery is nearly empty. A closed lid still sends it to sleep.
fn awake(on: bool) {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    let enough = crate::shell::battery().is_none_or(|(left, plugged)| plugged || left > 20);
    unsafe { SetThreadExecutionState(if on && enough { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
}

fn change(id: u32, act: impl FnOnce(&mut Job)) {
    if let Some(job) = lock(&DESK).jobs.get_mut(&id) {
        act(job);
    }
}

fn run(saved: &Saved, id: u32, goal: &str) -> Result<(), String> {
    let wrong = |trouble: std::io::Error| {
        note(&format!("job: {trouble}"));
        l("Claude Code could not be started. Is it installed and signed in?", "Claude Code başlatılamadı. Kurulu ve oturumu açık mı?").to_string()
    };
    std::fs::create_dir_all(asks()).map_err(wrong)?;
    let program = std::env::current_exe().map_err(wrong)?.to_string_lossy().into_owned();
    let settings = folder().join("job-settings.json");
    std::fs::write(&settings, rules(&program, &asks().to_string_lossy()).to_string()).map_err(wrong)?;
    let job = lock(&DESK).jobs[&id].clone();
    let resume = job.session.as_ref().filter(|session| session.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-')).map(|session| format!(" --resume {session}")).unwrap_or_default();
    let how = "The user reads your answer on a phone. End with a short plain-text summary in the language of the user. Never delete files or throw changes away. Name what should be deleted instead.";
    // Settings and servers that a project brings along could run commands without a question, so only the person's own count.
    let claude = crate::shell::on_path("claude").ok_or_else(|| l("Claude Code could not be started. Is it installed and signed in?", "Claude Code başlatılamadı. Kurulu ve oturumu açık mı?").to_string())?;
    let line = format!("/D /S /C \"\"{}\" -p --setting-sources user --strict-mcp-config --output-format stream-json --verbose --permission-mode acceptEdits --append-system-prompt \"{how}\" --settings \"{}\"{resume}\"", claude.display(), settings.display());
    let mut child = Command::new("cmd").raw_arg(line).current_dir(&job.path).env("KAVRA_JOB", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().map_err(wrong)?;
    change(id, |job| job.process = child.id());
    let watching = saved.clone();
    std::thread::spawn(move || {
        crate::words::to_phone();
        ask_phone(&watching, id);
    });
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(goal.as_bytes());
    }
    let mut said = None;
    let mut limit = None;
    let mut told = Instant::now();
    let mut shown = String::new();
    for line in BufReader::new(child.stdout.take().ok_or("")?).lines().map_while(Result::ok) {
        for event in events(&line) {
            match event {
                Event::Session(session) => change(id, |job| job.session = Some(session)),
                Event::Doing(text, file) => change(id, |job| {
                    job.doing = text;
                    job.files.extend(file);
                }),
                Event::Finished(text, failed) => said = Some((text, failed)),
                Event::Limit(renews) => limit = Some(renews),
                Event::Paid => {
                    limit = Some(None);
                    kill(child.id());
                }
            }
        }
        let job = lock(&DESK).jobs[&id].clone();
        if job.card != 0 && job.doing != shown && told.elapsed() > Duration::from_secs(4) {
            (told, shown) = (Instant::now(), job.doing.clone());
            saved.rewrite(job.card, &words(&job), Some(buttons(id, &job)));
        }
    }
    let _ = child.wait();
    let full = |renews: Option<i64>| {
        use chrono::TimeZone;
        let time = renews.and_then(|at| chrono::Local.timestamp_opt(at, 0).earliest()).map(crate::words::clock);
        match time {
            Some(time) => l(format!("Your Claude limit is used up. It renews at {time}. Press Go on after that."), format!("Claude limitin doldu. Yenilenme saati {time}. Sonra Devam et'e bas.")),
            None => l("Your Claude limit is used up. Press Go on when it has renewed.", "Claude limitin doldu. Yenilenince Devam et'e bas.").to_string(),
        }
    };
    match (said, limit) {
        (Some((text, false)), _) => {
            change(id, |job| job.answer = clip(&text, 3200));
            Ok(())
        }
        (_, Some(renews)) => Err(full(renews)),
        (Some((text, true)), None) if !text.is_empty() => Err(clip(&text, 3200)),
        _ => Err(l("Is Claude Code installed and signed in on the computer?", "Bilgisayarda Claude Code kurulu ve oturumu açık mı?").into()),
    }
}

fn kill(process: u32) {
    if process > 4 {
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &process.to_string()]).creation_flags(NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

fn stop(id: u32) {
    let mut process = 0;
    change(id, |job| {
        if job.state == State::Running {
            job.state = State::Stopped;
            process = job.process;
        }
    });
    kill(process);
}

/// When Kavra ends or the phone goes, its jobs end too.
pub fn stop_all() {
    let ids: Vec<u32> = lock(&DESK).jobs.keys().copied().collect();
    ids.into_iter().for_each(stop);
}

fn changes(job: &Job) -> String {
    let git = Command::new("git").args(["-c", "core.fsmonitor=false", "-C", &job.path.to_string_lossy(), "diff", "--no-ext-diff", "--no-textconv", "--no-color", "--stat", "-p"]).creation_flags(NO_WINDOW).stderr(Stdio::null()).output();
    let text = git.map(|said| String::from_utf8_lossy(&said.stdout).into_owned()).unwrap_or_default();
    if !text.trim().is_empty() {
        return clip(&text, 3400);
    }
    let names: Vec<String> = job.files.iter().map(|file| name(Path::new(file))).collect();
    format!("{}\n{}", l("Files changed:", "Değişen dosyalar:"), names.join("\n"))
}

// ---- permission from the phone

fn ask_phone(saved: &Saved, id: u32) {
    let mut asked = std::collections::HashSet::new();
    while lock(&DESK).jobs.get(&id).is_some_and(|job| job.state == State::Running) {
        for file in std::fs::read_dir(asks()).into_iter().flatten().flatten().map(|file| file.path()).filter(|file| file.extension().is_some_and(|end| end == "json")) {
            let Some(ask) = std::fs::read(&file).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok()) else { continue };
            let path = lock(&DESK).jobs.get(&id).map(|job| job.path.clone()).unwrap_or_default();
            // Each job looks after its own questions.
            if !Path::new(ask["cwd"].as_str().unwrap_or("")).starts_with(&path) {
                continue;
            }
            let key = file.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            if !asked.insert(key.clone()) {
                continue;
            }
            let (text, found) = question(&ask, &path);
            let open = kavra_core::jobs::whole(ask["detail"].as_str().unwrap_or("")) && !found.contains(&Risk::Secret);
            let refuse = button(l("Refuse", "Reddet"), format!("no:{key}"));
            let row = if open { json!([button(l("Allow", "İzin ver"), format!("yes:{key}")), refuse]) } else { json!([refuse]) };
            saved.write(&text, Some(json!({ "inline_keyboard": [row] })));
        }
        sleep(Duration::from_millis(700));
    }
}

/// The question as the phone shows it, with what is risky about it first.
fn question(ask: &Value, project: &Path) -> (String, Vec<Risk>) {
    let (tool, detail) = (ask["tool"].as_str().unwrap_or(""), ask["detail"].as_str().unwrap_or(""));
    let (project, home) = (project.to_string_lossy().into_owned(), crate::config::home().to_string_lossy().into_owned());
    let found = risks(tool, detail, &Place { windows: true, project: &project, folder: ask["cwd"].as_str().unwrap_or(&project), home: &home });
    let warnings: String = found.iter().map(|(risk, part)| match risk {
        Risk::Secret => l(format!("⚠️ It looks at a password or a key: {part}. This cannot be allowed from the phone.\n"), format!("⚠️ Şifreye ya da anahtara bakıyor: {part}. Buna telefondan izin verilemez.\n")),
        Risk::Outside => l(format!("⚠️ It goes out of the project: {part}\n"), format!("⚠️ Projenin dışına çıkıyor: {part}\n")),
        Risk::Net => l(format!("⚠️ It goes to the internet: {part}\n"), format!("⚠️ İnternete bağlanıyor: {part}\n")),
        Risk::Hidden => l(format!("⚠️ It hides a part of what it does: {part}\n"), format!("⚠️ Yaptığının bir kısmını gizliyor: {part}\n")),
    }).collect();
    let more = if kavra_core::jobs::whole(detail) { String::new() } else { format!("\n\n{}", l("Too long to show in full, so it cannot be allowed from the phone.", "Tamamı buraya sığmıyor, bu yüzden telefondan izin verilemez.")) };
    let gap = if warnings.is_empty() { "" } else { "\n" };
    let title = name(Path::new(&project));
    (format!("{}\n\n{warnings}{gap}{tool}\n{}{more}", l(format!("{title} asks for permission"), format!("{title} izin istiyor")), clip(detail, SHOWN)), found.into_iter().map(|(risk, _)| risk).collect())
}

fn decide(saved: &Saved, key: &str, yes: bool, sure: bool, message: i64) {
    let good = !key.is_empty() && key.chars().all(|letter| letter.is_ascii_digit() || letter == '-');
    let ask = asks().join(format!("{key}.json"));
    let Some(raw) = std::fs::read(&ask).ok().filter(|_| good).and_then(|data| serde_json::from_slice::<Value>(&data).ok()) else {
        return saved.rewrite(message, l("This request is over.", "Bu isteğin süresi geçmiş."), None);
    };
    let detail = raw["detail"].as_str().unwrap_or("");
    let folder = PathBuf::from(raw["cwd"].as_str().unwrap_or(""));
    let project = lock(&DESK).jobs.values().filter(|job| folder.starts_with(&job.path)).map(|job| job.path.clone()).next().unwrap_or(folder);
    let (text, found) = question(&raw, &project);
    let yes = yes && kavra_core::jobs::whole(detail) && !found.contains(&Risk::Secret);
    if yes && !found.is_empty() && !sure {
        let row = json!([button(l("Yes, allow it", "Evet, izin ver"), format!("sure:{key}")), button(l("Refuse", "Reddet"), format!("no:{key}"))]);
        return saved.rewrite(message, &format!("{text}\n\n{}", l("Read the warnings once more. Allow it anyway?", "Uyarıları bir daha oku. Yine de izin vereyim mi?")), Some(json!({ "inline_keyboard": [row] })));
    }
    let _ = std::fs::write(asks().join(format!("{key}.answer")), if yes { "yes" } else { "no" });
    saved.rewrite(message, &format!("{}\n\n{}\n{}", if yes { l("Allowed", "İzin verdin") } else { l("Refused", "Reddettin") }, raw["tool"].as_str().unwrap_or(""), clip(detail, SHOWN)), None);
}

/// `kavra.exe --approve <folder>`: Claude Code waits here until the phone answers.
pub fn approve(place: &str) {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let place = PathBuf::from(place);
    let key = format!("{}-{}", std::process::id(), chrono::Local::now().timestamp_millis());
    let (file, answer) = (place.join(format!("{key}.json")), place.join(format!("{key}.answer")));
    let raw: Value = serde_json::from_slice(&input).unwrap_or_default();
    let mut said = verdict(false, "Kavra could not pass this to the phone.");
    if let Some((tool, detail)) = request(&raw) {
        let new = place.join(format!("{key}.new"));
        let ask = json!({ "tool": tool, "detail": detail, "cwd": raw["cwd"] }).to_string();
        if std::fs::write(&new, ask).is_ok() && std::fs::rename(&new, &file).is_ok() {
            said = verdict(false, "No answer came from the phone.");
            let begin = Instant::now();
            while begin.elapsed() < Duration::from_secs(1500) {
                if let Ok(text) = std::fs::read_to_string(&answer) {
                    if text.is_empty() {
                        continue;
                    }
                    said = verdict(text == "yes", "The user did not allow this from the phone.");
                    break;
                }
                sleep(Duration::from_millis(300));
            }
        }
    }
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_file(answer);
    print!("{said}");
}

/// `kavra.exe --look`: stops a command that would delete something.
pub fn guard() {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    if let Some(said) = look(&input) {
        print!("{said}");
    }
}

// ---- the copy

/// These can be made again, and they are what makes a project big.
const SKIP: [&str; 6] = ["node_modules", "target", ".venv", "venv", "__pycache__", ".gradle"];
const MOST: u64 = 2_000_000_000;

fn files(place: &Path) -> Result<Vec<(PathBuf, u64)>, String> {
    let (mut all, mut size) = (Vec::new(), 0);
    let mut next = vec![PathBuf::new()];
    while let Some(inside) = next.pop() {
        for one in std::fs::read_dir(place.join(&inside)).map_err(|trouble| trouble.to_string())? {
            let one = one.map_err(|trouble| trouble.to_string())?;
            let about = one.file_type().map_err(|trouble| trouble.to_string())?;
            let path = inside.join(one.file_name());
            if about.is_symlink() {
                continue;
            }
            if about.is_dir() {
                if !SKIP.iter().any(|skip| one.file_name() == *skip) {
                    next.push(path);
                }
            } else {
                let long = one.metadata().map_or(0, |about| about.len());
                size += long;
                all.push((path, long));
            }
        }
        if size > MOST || all.len() > 100_000 {
            return Err("too big".into());
        }
    }
    Ok(all)
}

fn save(project: &Path) -> Result<PathBuf, String> {
    let backups = folder().join("backups");
    let copy = backups.join(chrono::Local::now().timestamp_millis().to_string());
    for (file, _) in files(project)? {
        let to = copy.join(&file);
        std::fs::create_dir_all(to.parent().unwrap_or(&copy)).map_err(|trouble| trouble.to_string())?;
        std::fs::copy(project.join(&file), to).map_err(|trouble| format!("{}: {trouble}", file.display()))?;
    }
    std::fs::create_dir_all(&copy).map_err(|trouble| trouble.to_string())?;
    // The last twenty are enough. These are Kavra's own copies.
    let mut old: Vec<PathBuf> = std::fs::read_dir(&backups).into_iter().flatten().flatten().map(|one| one.path()).filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().parse::<i64>().is_ok())).collect();
    old.sort();
    let extra = old.len().saturating_sub(20);
    old.into_iter().take(extra).for_each(|path| drop(std::fs::remove_dir_all(path)));
    Ok(copy)
}

/// Puts the copy back. Whatever is different now is moved aside first, so nothing is ever lost.
fn restore(copy: &Path, project: &Path) -> Result<PathBuf, String> {
    let wrong = |trouble: std::io::Error| trouble.to_string();
    let aside = folder().join("undone").join(chrono::Local::now().timestamp_millis().to_string());
    std::fs::create_dir_all(&aside).map_err(wrong)?;
    let same = |file: &Path| {
        let (one, two) = (copy.join(file), project.join(file));
        one.metadata().ok().map(|about| about.len()) == two.metadata().ok().map(|about| about.len()) && std::fs::read(one).ok() == std::fs::read(two).ok()
    };
    for (file, _) in files(project)? {
        if !same(&file) {
            let to = aside.join(&file);
            std::fs::create_dir_all(to.parent().unwrap_or(&aside)).map_err(wrong)?;
            std::fs::copy(project.join(&file), &to).map_err(wrong)?;
            std::fs::remove_file(project.join(&file)).map_err(wrong)?;
        }
    }
    for (file, _) in files(copy)? {
        let to = project.join(&file);
        if !to.exists() {
            std::fs::create_dir_all(to.parent().unwrap_or(project)).map_err(wrong)?;
            std::fs::copy(copy.join(&file), to).map_err(wrong)?;
        }
    }
    Ok(aside)
}
