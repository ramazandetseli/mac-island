//! Wireless networks: what one looks like in the list, and the profile that Windows wants for a new one.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Lock {
    #[default]
    Open,
    /// Open, but everybody has a line of their own.
    Veiled,
    Wpa,
    Wpa2,
    Wpa3,
    /// Schools and companies ask for more than a password, or it is too old to be safe.
    Other,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Air {
    /// The name as it is sent, which does not have to be text.
    pub ssid: Vec<u8>,
    /// The profile that Windows keeps for it.
    pub profile: Option<String>,
    pub signal: u32,
    pub lock: Lock,
    pub on: bool,
}

impl Air {
    /// The name for the list. Anybody can call a network anything, so letters that trick the eye are named.
    pub fn name(&self) -> String {
        crate::door::visible(&String::from_utf8_lossy(&self.ssid)).replace(['\n', '\t'], " ")
    }

    pub fn bars(&self) -> u8 {
        (self.signal.min(100) / 25 + 1).min(4) as u8
    }
}

/// One line for each name, the one in use first, then the known ones, then the strongest.
pub fn tidy(all: Vec<Air>) -> Vec<Air> {
    let mut result: Vec<Air> = Vec::new();
    for air in all.into_iter().filter(|air| !air.ssid.is_empty() && !air.ssid.iter().all(|byte| *byte == 0)) {
        match result.iter_mut().find(|old| old.ssid == air.ssid) {
            Some(old) => {
                let signal = old.signal.max(air.signal);
                let better = (air.on, air.profile.is_some(), air.signal) > (old.on, old.profile.is_some(), old.signal);
                if better {
                    *old = air;
                }
                old.signal = signal;
            }
            None => result.push(air),
        }
    }
    result.sort_by_key(|air| std::cmp::Reverse((air.on, air.profile.is_some(), air.signal)));
    result
}

/// Whether this can be the password of such a network at all.
pub fn fits(lock: Lock, key: &str) -> bool {
    match lock {
        Lock::Open | Lock::Veiled => key.is_empty(),
        Lock::Wpa | Lock::Wpa2 => (8..=63).contains(&key.len()) && key.chars().all(|letter| (' '..='~').contains(&letter)) || key.len() == 64 && key.chars().all(|letter| letter.is_ascii_hexdigit()),
        Lock::Wpa3 => (1..=127).contains(&key.len()) && !key.chars().any(char::is_control),
        Lock::Other => false,
    }
}

fn safe(text: &str) -> String {
    text.chars().filter(|letter| !letter.is_control()).map(|letter| match letter {
        '&' => "&amp;".into(),
        '<' => "&lt;".into(),
        '>' => "&gt;".into(),
        '"' => "&quot;".into(),
        '\'' => "&apos;".into(),
        letter => letter.to_string(),
    }).collect()
}

/// The profile of a new network, and its name. The name of the network goes in as numbers, so it cannot change anything else in here.
pub fn profile(air: &Air, key: &str) -> Option<(String, String)> {
    if !fits(air.lock, key) || air.ssid.is_empty() || air.ssid.len() > 32 {
        return None;
    }
    let (kind, cipher) = match air.lock {
        Lock::Open => ("open", "none"),
        Lock::Veiled => ("OWE", "AES"),
        Lock::Wpa => ("WPAPSK", "TKIP"),
        Lock::Wpa2 => ("WPA2PSK", "AES"),
        Lock::Wpa3 => ("WPA3SAE", "AES"),
        Lock::Other => return None,
    };
    let hex: String = air.ssid.iter().map(|byte| format!("{byte:02X}")).collect();
    let secret = if key.is_empty() { String::new() } else { format!("<sharedKey><keyType>{}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", if key.len() == 64 && air.lock != Lock::Wpa3 { "networkKey" } else { "passPhrase" }, safe(key)) };
    let name = air.name();
    let text = format!(
        "<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{}</name><SSIDConfig><SSID><hex>{hex}</hex></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{}</connectionMode><MSM><security><authEncryption><authentication>{kind}</authentication><encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>{secret}</security></MSM></WLANProfile>",
        safe(&name),
        // Anybody can put up an open network with the same name, so the computer does not join one by itself.
        if key.is_empty() { "manual" } else { "auto" },
    );
    Some((name, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air(name: &str, signal: u32, lock: Lock) -> Air {
        Air { ssid: name.into(), signal, lock, ..Air::default() }
    }

    #[test]
    fn puts_networks_in_order() {
        let known = Air { profile: Some("Ev".into()), ..air("Ev", 40, Lock::Wpa2) };
        let on = Air { on: true, ..known.clone() };
        let all = tidy(vec![air("Kafe", 90, Lock::Open), known, air("", 99, Lock::Open), on, air("Ev", 70, Lock::Wpa2), Air { profile: Some("Okul".into()), ..air("Okul", 20, Lock::Other) }]);
        assert_eq!(all.iter().map(Air::name).collect::<Vec<_>>(), ["Ev", "Okul", "Kafe"]);
        assert!(all[0].on && all[0].signal == 70 && all[0].bars() == 3 && air("a", 100, Lock::Open).bars() == 4 && air("a", 3, Lock::Open).bars() == 1);
    }

    #[test]
    fn a_name_or_a_password_cannot_change_the_profile() {
        let evil = air("</name><x a='1'>&\u{202e}", 50, Lock::Wpa2);
        let (name, text) = profile(&evil, "a<b>&\"'cd").unwrap();
        assert!(name.contains("⟨202E⟩"));
        assert!(!text.contains("<x") && text.contains("<keyMaterial>a&lt;b&gt;&amp;&quot;&apos;cd</keyMaterial>") && text.matches("<name>").count() == 1);
        assert!(text.contains("<hex>3C2F6E616D653E") && text.contains("<connectionMode>auto"));
        assert!(profile(&air("Kafe", 1, Lock::Open), "").unwrap().1.contains("<connectionMode>manual"));
        assert!(profile(&evil, "short").is_none() && profile(&air("Okul", 1, Lock::Other), "12345678").is_none() && profile(&air("Kafe", 1, Lock::Open), "x").is_none());
        assert!(fits(Lock::Wpa2, &"a".repeat(64)) && !fits(Lock::Wpa2, &"z".repeat(64)) && !fits(Lock::Wpa2, "şifrem123") && fits(Lock::Wpa3, "şif"));
    }
}
