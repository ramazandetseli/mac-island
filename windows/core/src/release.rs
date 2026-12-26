//! A newer version on GitHub, with what is new in it.
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub version: String,
    pub news: Vec<String>,
    pub link: String,
    pub digest: String,
    pub size: u64,
}

impl Release {
    pub fn read(text: &str, turkish: bool) -> Option<Release> {
        let raw: Value = serde_json::from_str(text).ok()?;
        let asset = raw["assets"].as_array()?.iter().find(|asset| asset["name"] == "Kavra-windows.exe")?;
        let digest = asset["digest"].as_str()?.strip_prefix("sha256:").filter(|digest| digest.len() == 64 && digest.chars().all(|one| one.is_ascii_hexdigit()))?;
        let link = asset["browser_download_url"].as_str().filter(|link| link.starts_with("https://") || link.starts_with("http://127.0.0.1:"))?;
        Some(Release {
            version: raw["tag_name"].as_str()?.trim_start_matches('v').into(),
            news: news(raw["body"].as_str().unwrap_or(""), turkish),
            link: link.into(),
            digest: digest.to_lowercase(),
            size: asset["size"].as_u64().unwrap_or(0),
        })
    }

    pub fn newer(&self, than: &str) -> bool {
        matches!((numbers(&self.version), numbers(than)), (Some(new), Some(old)) if new > old)
    }
}

/// The release text has one list for each language.
fn news(text: &str, turkish: bool) -> Vec<String> {
    let title = if turkish { "## Türkçe" } else { "## English" };
    let lines = text.lines().map(str::trim).skip_while(|line| *line != title).skip(1).take_while(|line| !line.starts_with("## "));
    lines.filter_map(|line| line.strip_prefix("- ")).map(|line| line.replace("**", "")).take(6).collect()
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let all: Option<Vec<u32>> = version.split('.').map(|part| part.parse().ok()).collect();
    all?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_release() {
        let body = "## English\n\n- One\n- **Two** things\n\n## Türkçe\r\n\r\n- Bir\r\n\n**Full Changelog**: x";
        let digest = "A".repeat(64);
        let text = serde_json::json!({ "tag_name": "v1.10.0", "body": body, "assets": [{ "name": "Kavra-mac.dmg" }, { "name": "Kavra-windows.exe", "digest": format!("sha256:{digest}"), "browser_download_url": "https://x/y", "size": 5 }] }).to_string();
        let english = Release::read(&text, false).unwrap();
        assert_eq!(english.news, ["One", "Two things"]);
        assert_eq!(english.digest, "a".repeat(64));
        assert_eq!(Release::read(&text, true).unwrap().news, ["Bir"]);
        assert!(english.newer("1.9.9") && !english.newer("1.10.0") && !english.newer("2.0.0") && !english.newer("odd"));
        assert!(Release::read("{}", false).is_none());
        assert!(Release::read(&text.replace("sha256:", ""), false).is_none());
        assert!(Release::read(&text.replace("sha256:AAAA", "sha256:..\\\\"), false).is_none() && Release::read(&text.replace("https://x/y", "-o x"), false).is_none());
    }
}
