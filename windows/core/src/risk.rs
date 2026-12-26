//! What a person should know before saying yes to a command on the phone: that it leaves the project, goes to the internet,
//! looks at keys and passwords, or hides what it does. It warns. It is no wall, because a command can be written in endless ways.
//! mac/Sources/Risk.swift does the same, and shared/risks.json holds both to it.
use regex_lite::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Risk {
    /// Nobody can allow this from the phone.
    Secret,
    Outside,
    Net,
    Hidden,
}

/// Where the command would run.
pub struct Place<'a> {
    pub windows: bool,
    pub project: &'a str,
    pub folder: &'a str,
    pub home: &'a str,
}

struct Rules {
    net: Vec<Regex>,
    fetch: Regex,
    link: Regex,
    near: Regex,
    secret: Vec<Regex>,
    env: Regex,
    hidden: Regex,
    system: Regex,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let rule = |text: &str| Regex::new(&format!("(?i){text}")).expect("a good rule");
    let flags = r"(\s+-\S+)*\s+";
    Rules {
        net: [
            r"(^|[^\w.-])((ssh|scp|sftp|ftp|telnet|nc|ncat|netcat|socat|npx|bunx|uvx|bitsadmin|start-bitstransfer)(\.exe|\.cmd)?)(\s|$)".to_string(),
            format!(r"(^|[^\w.-])(git(\s+-c\s+\S+|\s+-\S+)*\s+(push|pull|fetch|clone|ls-remote|submodule))\b"),
            format!(r"(^|[^\w.-])((npm|pnpm|yarn|bun)(\.cmd)?{flags}(i|install|add|ci|publish|update|upgrade|exec|x|dlx|create|login))(\s|$)"),
            format!(r"(^|[^\w.-])((pip3?|pipx|uv|poetry|conda|gem|bundle|composer|brew|winget|choco|scoop|apt|apt-get|dnf|go|cargo|dotnet|flutter|dart)(\.exe)?{flags}(pip\s+|pub\s+|mod\s+)?(install|add|sync|update|upgrade|get|download|fetch|publish|push|restore|tap|require))(\s|$)"),
            format!(r"(^|[^\w.-])(docker{flags}(pull|push|run|build|login))\b"),
            format!(r"(^|[^\w.-])(gh{flags}[a-z]+)\b"),
        ]
        .iter()
        .map(|text| rule(text))
        .collect(),
        fetch: rule(r"(^|[^\w.-])((curl|wget|iwr|irm|invoke-webrequest|invoke-restmethod|certutil)(\.exe)?)(\s|$)"),
        link: rule(r"\b(https?|ftp|wss?|ssh|git)://([^\s/:'\x22\\)>]+)"),
        near: rule(r"\b(localhost|127\.0\.0\.1|0\.0\.0\.0)\b|\[::1\]"),
        secret: [
            r"(^|[\s/~])(\.ssh|\.aws|\.gnupg|\.kube|\.azure|\.netrc|_netrc|\.npmrc|\.pypirc|\.git-credentials|\.pgpass|\.vault-token)\b",
            r"\bid_(rsa|dsa|ecdsa|ed25519)\b",
            r"[\w.*-]+\.(pem|p12|pfx|kdbx|jks|keystore|keychain|keychain-db)\b",
            r"/library/keychains\b",
            r"\bsecurity\s+(find|dump|export|unlock)-\S+",
            r"\b(cmdkey|vaultcmd)\b",
            r"/(login data|cookies|key4\.db|logins\.json)\b",
            r"/\.?credentials(\.json|\.csv|\.db)?\b",
            r"\.docker/config\.json\b",
            r"[$%]\{?(env:)?\w*(api_?key|access_?key|private_?key|token|secret|passw)\w*",
            r"(^|[\s;|&(])(printenv|get-childitem\s+env:|gci\s+env:|dir\s+env:|ls\s+env:)",
            r"(^|[;|&(]\s*)env\s*($|[|>;&])",
        ]
        .iter()
        .map(|text| rule(text))
        .collect(),
        env: rule(r"(^|[^\w])(\.env(rc)?((\.[\w-]+)*))($|[^\w])"),
        hidden: rule(r"(^|[^\w.-])(-e(nc|ncodedcommand)?\s+[a-z0-9+/=]{20,}|base64\s+(-d|-D|--decode)|frombase64string|xxd\s+-r|eval|iex|invoke-expression)(\s|$|\W)"),
        system: rule(r"(^|[^\w.-])((hkcu|hklm|hkey_\w+)[:\\/]|reg(\.exe)?\s+(add|import)|setx|schtasks|crontab|set-executionpolicy|new-service|register-scheduledtask|sc(\.exe)?\s+(create|config)|defaults\s+write|systemsetup|csrutil|netsh)"),
    }
});

/// What is risky about it, each with the part that shows it.
pub fn risks(tool: &str, detail: &str, place: &Place) -> Vec<(Risk, String)> {
    let mut all = Vec::new();
    let mut add = |risk: Risk, found: Vec<String>| {
        if !found.is_empty() {
            let mut seen: Vec<String> = Vec::new();
            found.into_iter().map(|one| one.trim().to_string()).for_each(|one| if !seen.contains(&one) { seen.push(one) });
            all.push((risk, crate::jobs::clip(&seen.join(", "), 120)));
        }
    };
    if matches!(tool, "WebFetch" | "WebSearch") {
        add(Risk::Net, vec![RULES.link.captures(detail).map_or(tool.into(), |part| part[2].to_string())]);
        return all;
    }
    // A file is judged by its name. What is written into it is only text.
    let file = matches!(tool, "Read" | "Edit" | "MultiEdit" | "Write" | "NotebookEdit");
    let text = if file { detail.split('\n').next().unwrap_or("") } else { detail };
    let plain: String = text.chars().filter(|letter| !"'\"`^".contains(*letter)).map(|letter| if letter == '\\' { '/' } else { letter }).collect();

    let mut secret: Vec<String> = RULES.secret.iter().flat_map(|rule| rule.find_iter(&plain).map(|part| part.as_str().trim_matches(|letter: char| letter.is_whitespace() || ";|&(>".contains(letter)).to_string()).collect::<Vec<_>>()).collect();
    secret.extend(RULES.env.captures_iter(&plain).filter(|part| !["example", "sample", "template", "dist", "defaults", "test"].iter().any(|end| part[4].to_lowercase().ends_with(end))).map(|part| part[2].to_string()));
    add(Risk::Secret, secret);

    let mut outside = if file { leaves(text, place).then(|| text.to_string()).into_iter().collect() } else { ways(text, place) };
    if !file {
        outside.extend(RULES.system.captures_iter(&plain).map(|part| part[2].to_string()));
    }
    add(Risk::Outside, outside);
    if file {
        return all;
    }

    let links: Vec<String> = RULES.link.captures_iter(&plain).map(|part| part[2].to_string()).filter(|host| !RULES.near.is_match(host)).collect();
    let mut net: Vec<String> = RULES.net.iter().flat_map(|rule| rule.captures_iter(&plain).map(|part| part[2].to_string()).collect::<Vec<_>>()).collect();
    if links.is_empty() && !RULES.near.is_match(&plain) {
        net.extend(RULES.fetch.captures_iter(&plain).map(|part| part[2].to_string()));
    }
    net.extend(links);
    add(Risk::Net, net);
    add(Risk::Hidden, RULES.hidden.captures_iter(&plain).map(|part| part[2].to_string()).collect());
    all
}

/// The words of a command. What stands between quotes stays together, and a sign says where a new command begins.
fn words(text: &str, windows: bool) -> Vec<(String, bool)> {
    let mut all = Vec::new();
    let (mut word, mut quote, mut first) = (String::new(), None, true);
    let mut letters = text.chars().peekable();
    let mut end = |word: &mut String, first: &mut bool| {
        if !word.is_empty() {
            all.push((std::mem::take(word), *first));
            *first = false;
        }
    };
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (Some(open), _) if letter == open => quote = None,
            (Some(_), _) => word.push(letter),
            (None, '"' | '\'') => quote = Some(letter),
            (None, '\\') if !windows || letters.peek() == Some(&' ') => word.extend(letters.next()),
            (None, ';' | '|' | '&' | '(' | ')' | '\n' | '`') => {
                end(&mut word, &mut first);
                first = true;
            }
            (None, _) if letter.is_whitespace() || "<>=,{}[]".contains(letter) => end(&mut word, &mut first),
            _ => word.push(letter),
        }
    }
    end(&mut word, &mut first);
    all
}

/// The paths in a command that lead out of the project.
fn ways(text: &str, place: &Place) -> Vec<String> {
    let mut found = Vec::new();
    let mut folder = place.folder.to_string();
    look(text, place, &mut folder, &mut found, 0);
    found
}

fn look(text: &str, place: &Place, folder: &mut String, found: &mut Vec<String>, deep: u8) {
    let all = words(text, place.windows);
    let mut skip = false;
    for (at, (word, first)) in all.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        let small = word.to_lowercase();
        if *first && matches!(small.as_str(), "cd" | "pushd" | "chdir" | "set-location" | "sl") {
            let next = all.get(at + 1).filter(|(_, first)| !first).map(|(next, _)| next.as_str());
            let next = if next.is_some_and(|next| next.eq_ignore_ascii_case("/d")) { all.get(at + 2).map(|(next, _)| next.as_str()) } else { next };
            match next.map(|next| (next, full(next, &here(place, folder)))) {
                Some((_, Some(way))) if inside(&way, place) => *folder = way,
                Some((next, _)) => found.push(format!("cd {next}")),
                None if !place.windows => found.push("cd".into()),
                None => {}
            }
            skip = next.is_some();
            continue;
        }
        // A command inside a command, as in: sh -c "cat /etc/hosts"
        if deep < 3 && word.contains(char::is_whitespace) && (!way(word, place) || word.contains([';', '|', '&'])) {
            let mut other = folder.clone();
            look(word, place, &mut other, found, deep + 1);
            continue;
        }
        let bare = word.trim_start_matches('-').split_once(':').filter(|(name, _)| name.len() > 1 && !name.contains(['/', '\\', '%', '$'])).map_or(word.as_str(), |(_, rest)| rest);
        for one in if bare == word { vec![word.as_str()] } else { vec![word.as_str(), bare] } {
            if leaves(one, &here(place, folder)) && !(*first && program(one)) {
                found.push(one.to_string());
                break;
            }
        }
    }
}

fn here<'a>(place: &Place<'a>, folder: &'a str) -> Place<'a> {
    Place { windows: place.windows, project: place.project, folder, home: place.home }
}

/// Programs of the system are run from outside, and that is what they are for.
fn program(word: &str) -> bool {
    let word = word.replace('\\', "/").to_lowercase();
    ["/bin/", "/usr/bin/", "/usr/sbin/", "/sbin/", "/usr/local/bin/", "/opt/homebrew/bin/", "c:/program files/", "c:/program files (x86)/", "c:/windows/system32/"].iter().any(|start| word.starts_with(start)) && !word.contains("/../")
}

const ROOTS: [&str; 20] = ["users", "volumes", "etc", "private", "tmp", "var", "usr", "bin", "sbin", "opt", "library", "system", "applications", "dev", "home", "root", "mnt", "proc", "cores", "network"];

/// Whether a word is a path that says itself where it leads.
fn way(word: &str, place: &Place) -> bool {
    let plain = word.replace('\\', "/");
    if plain.contains("://") {
        return false;
    }
    let first = plain.split('/').nth(1).unwrap_or("").to_lowercase();
    let start = plain.split('/').next().unwrap_or("").to_lowercase();
    let letters: Vec<char> = plain.chars().take(3).collect();
    let drive = place.windows && letters.len() >= 2 && letters[0].is_ascii_alphabetic() && letters[1] == ':' && letters.get(2).is_none_or(|letter| *letter == '/');
    let share = place.windows && word.starts_with("\\\\") && word.len() > 3;
    let mounted = place.windows && plain.starts_with('/') && first.len() == 1 && plain.len() > 2 && plain[2..].starts_with('/');
    drive || share || mounted || plain == "/" && !place.windows || plain.starts_with('/') && ROOTS.contains(&first.as_str()) || start == "~" || variable(&start).is_some() || plain.split('/').any(|part| part == "..")
}

/// The places that a command can name without saying where they are: the home folder, one for passing things, or one outside.
fn variable(start: &str) -> Option<&'static str> {
    let name = start.trim_start_matches("$env:").trim_matches(['$', '{', '}', '%']);
    if name == start {
        return None;
    }
    match name {
        "home" | "userprofile" => Some("home"),
        "tmpdir" | "temp" | "tmp" => Some("temp"),
        "appdata" | "localappdata" | "programfiles" | "programdata" | "windir" | "systemroot" | "systemdrive" | "public" | "homedrive" | "homepath" | "onedrive" => Some("outside"),
        _ => None,
    }
}

/// The whole path, without its turns. Nothing when it cannot be known.
fn full(word: &str, place: &Place) -> Option<String> {
    let plain = word.replace('\\', "/");
    let (start, rest) = plain.split_once('/').unwrap_or((&plain, ""));
    let base = match variable(&start.to_lowercase()) {
        Some("home") => format!("{}/{rest}", place.home.replace('\\', "/")),
        Some("temp") => format!("/tmp/{rest}"),
        Some(_) => format!("/outside/{rest}"),
        None if start.starts_with(['$', '%']) || word == "-" => return None,
        None if start == "~" => format!("{}/{rest}", place.home.replace('\\', "/")),
        None if place.windows && start.len() == 2 && start.ends_with(':') => plain.clone(),
        None if plain.starts_with("//") => plain.clone(),
        None if place.windows && plain.len() > 2 && plain.starts_with('/') && plain[1..2].chars().all(|letter| letter.is_ascii_alphabetic()) && plain[2..].starts_with('/') => format!("{}:{}", &plain[1..2], &plain[2..]),
        None if plain.starts_with('/') => plain.clone(),
        None => format!("{}/{plain}", place.folder.replace('\\', "/")),
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in base.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    Some(format!("{}{}", if base.starts_with('/') { "/" } else { "" }, parts.join("/")))
}

fn inside(way: &str, place: &Place) -> bool {
    let project = place.project.replace('\\', "/").to_lowercase();
    let (way, project) = (way.to_lowercase(), project.trim_end_matches('/'));
    way == project || way.strip_prefix(project).is_some_and(|rest| rest.starts_with('/'))
}

/// Whether a path leads out of the project to something that matters.
fn leaves(word: &str, place: &Place) -> bool {
    if !way(word, place) {
        return false;
    }
    let Some(way) = full(word, place) else { return true };
    let small = way.to_lowercase();
    let passing = ["/dev/null", "/dev/stdin", "/dev/stdout", "/dev/stderr", "/dev/tty", "/usr/bin/env"].contains(&small.as_str()) || ["/tmp", "/private/tmp", "/var/folders", "/dev/fd"].iter().any(|start| small == *start || small.strip_prefix(start).is_some_and(|rest| rest.starts_with('/')));
    let temp = place.windows && small.contains("/appdata/local/temp/");
    !passing && !temp && !inside(&way, place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_as_both_apps_should() {
        let all: serde_json::Value = serde_json::from_str(include_str!("../../../shared/risks.json")).unwrap();
        let mut wrong = Vec::new();
        for (system, cases) in all.as_object().unwrap() {
            let windows = system == "windows";
            let place = if windows { Place { windows, project: "C:\\Users\\ann\\My Shop", folder: "C:\\Users\\ann\\My Shop", home: "C:\\Users\\ann" } } else { Place { windows, project: "/Users/ann/My Shop", folder: "/Users/ann/My Shop", home: "/Users/ann" } };
            for case in cases.as_array().unwrap() {
                let (tool, detail, wanted) = (case[0].as_str().unwrap(), case[1].as_str().unwrap(), case[2].as_str().unwrap());
                let found = risks(tool, detail, &place);
                let names: Vec<String> = found.iter().map(|(risk, _)| format!("{risk:?}").to_lowercase()).collect();
                if names.join(" ") != wanted {
                    wrong.push(format!("{system}: {detail}\n    {found:?}, not {wanted:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }
}
