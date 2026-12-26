//! Finds what somebody types into Kavra's search.

/// Small letters without the marks on them, so "sarki" finds "Şarkı".
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(|letter| match letter {
            'İ' | 'I' | 'ı' => 'i'.to_lowercase(),
            other => other.to_lowercase(),
        })
        .filter(|letter| *letter != '\u{307}')
        .map(|letter| match letter {
            'ş' => 's',
            'ğ' => 'g',
            'ü' | 'û' | 'ú' => 'u',
            'ö' | 'ó' | 'ô' => 'o',
            'ç' => 'c',
            'â' | 'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'í' => 'i',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// How well a name fits, and 0 when it does not. Both are folded already.
pub fn score(name: &str, asked: &str) -> u32 {
    let asked = asked.trim();
    if asked.is_empty() {
        return 0;
    }
    if name == asked {
        return 120;
    }
    if name.starts_with(asked) {
        return 100;
    }
    let words = || name.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
    if words().any(|word| word.starts_with(asked)) || name.contains(&format!(" {asked}")) {
        return 80;
    }
    let first: String = words().filter_map(|word| word.chars().next()).collect();
    if asked.chars().count() > 1 && first.starts_with(asked) {
        return 70;
    }
    // "vis code" finds "Visual Studio Code".
    let mut rest = words();
    if asked.contains(' ') && asked.split_whitespace().all(|part| rest.by_ref().any(|word| word.starts_with(part))) {
        return 65;
    }
    if asked.chars().count() > 1 && name.contains(asked) {
        return 50;
    }
    let mut letters = name.chars();
    if asked.chars().count() > 2 && asked.chars().filter(|letter| *letter != ' ').all(|letter| letters.by_ref().any(|other| other == letter)) {
        return 10;
    }
    0
}

/// The answer to something like "12,5 * (3 + 4)". Nothing when it is not a sum.
pub fn sum(text: &str) -> Option<f64> {
    let text: String = text.trim().trim_end_matches('=').chars().filter(|letter| !letter.is_whitespace()).map(|letter| match letter { '×' | 'x' | 'X' => '*', '÷' | ':' => '/', ',' => '.', '−' => '-', other => other }).collect();
    let signs = text.chars().skip(1).any(|letter| "+-*/^%".contains(letter));
    if !signs || !text.chars().all(|letter| letter.is_ascii_digit() || "+-*/^%().".contains(letter)) || !text.chars().any(|letter| letter.is_ascii_digit()) {
        return None;
    }
    let mut reader = Reader { left: text.as_bytes(), deep: 0 };
    let value = reader.plus()?;
    (reader.left.is_empty() && value.is_finite()).then_some(value)
}

struct Reader<'a> {
    left: &'a [u8],
    deep: u32,
}

impl Reader<'_> {
    fn take(&mut self, sign: u8) -> bool {
        let there = self.left.first() == Some(&sign);
        if there {
            self.left = &self.left[1..];
        }
        there
    }

    fn plus(&mut self) -> Option<f64> {
        let mut value = self.times()?;
        loop {
            if self.take(b'+') {
                value += self.times()?;
            } else if self.take(b'-') {
                value -= self.times()?;
            } else {
                return Some(value);
            }
        }
    }

    fn times(&mut self) -> Option<f64> {
        let mut value = self.power()?;
        loop {
            if self.take(b'*') {
                value *= self.power()?;
            } else if self.take(b'/') {
                value /= self.power()?;
            } else {
                return Some(value);
            }
        }
    }

    fn power(&mut self) -> Option<f64> {
        self.deep += 1;
        if self.deep > 60 {
            return None;
        }
        let value = if self.take(b'-') { -self.power()? } else { self.one()? };
        let value = if self.take(b'^') { value.powf(self.power()?) } else { value };
        self.deep -= 1;
        Some(value)
    }

    fn one(&mut self) -> Option<f64> {
        let mut value = if self.take(b'(') {
            let inside = self.plus()?;
            self.take(b')').then_some(inside)?
        } else {
            let end = self.left.iter().position(|letter| !letter.is_ascii_digit() && *letter != b'.').unwrap_or(self.left.len());
            let number = std::str::from_utf8(&self.left[..end]).ok()?.parse().ok()?;
            self.left = &self.left[end..];
            number
        };
        while self.take(b'%') {
            value /= 100.0;
        }
        Some(value)
    }
}

/// The picture of a Store app from its manifest: the name of the file without its size.
pub fn logo(manifest: &str, id: &str) -> Option<String> {
    let start = manifest.match_indices("<Application ").find(|(at, _)| {
        let head = &manifest[*at..manifest[*at..].find('>').map_or(manifest.len(), |end| at + end)];
        head.contains(&format!("Id=\"{id}\"")) || head.contains(&format!("Id='{id}'"))
    })?.0;
    let part = &manifest[start..manifest[start..].find("</Application>").map_or(manifest.len(), |end| start + end)];
    let place = part.find("Square44x44Logo=")? + 16;
    let quote = part[place..].chars().next()?;
    part[place + 1..].split(quote).next().map(String::from)
}

/// The best of the files for this picture: without a coloured plate behind it, and as big as there is.
pub fn best<'a>(names: &'a [String], logo: &str) -> Option<&'a String> {
    let (stem, end) = logo.rsplit_once('.')?;
    let (stem, end) = (stem.to_lowercase(), format!(".{}", end.to_lowercase()));
    let rank = |name: &String| {
        let name = name.to_lowercase();
        let marks = name.strip_prefix(&stem)?.strip_suffix(&end)?;
        if !(marks.is_empty() || marks.starts_with('.')) || marks.contains("contrast") {
            return None;
        }
        let number = |what: &str| marks.split(['.', '_']).find_map(|mark| mark.strip_prefix(what)?.parse::<u32>().ok());
        let size = number("targetsize-").or(number("scale-").map(|scale| 44 * scale / 100)).unwrap_or(44);
        // The dark bar wants the picture for dark places first.
        let plain = if marks.contains("altform-unplated") { 2 } else { u32::from(marks.contains("altform-lightunplated")) };
        Some((size >= 32, plain, size.min(256)))
    };
    names.iter().filter_map(|name| rank(name).map(|rank| (rank, name))).max_by_key(|(rank, _)| *rank).map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds() {
        assert_eq!(fold("ŞARKI Işık İğne"), "sarki isik igne");
        let of = |name: &str, asked: &str| score(&fold(name), &fold(asked));
        assert!(of("Visual Studio Code", "code") > of("Barcode reader", "code"));
        assert!(of("Visual Studio Code", "vsc") > 0 && of("Visual Studio Code", "vis code") > 0);
        assert!(of("Not Defteri", "not") > of("Notion", "not") || of("Not Defteri", "not") == of("Notion", "not"));
        assert!(of("Hesap Makinesi", "hsp") > 0 && of("Chrome", "word") == 0 && of("Chrome", " ") == 0);
        assert!(of("Çizim", "ciz") == 100);
    }

    #[test]
    fn sums() {
        assert_eq!(sum("12,5 * (3 + 4)"), Some(87.5));
        assert_eq!(sum("2^3^2"), Some(512.0));
        assert_eq!(sum("200 * 18%"), Some(36.0));
        assert_eq!(sum("-3+5="), Some(2.0));
        for bad in ["12", "2026", "5+", "1/0", "a+b", "(((", "+", "1..2+3", "-5"] {
            assert_eq!(sum(bad), None, "{bad}");
        }
        assert_eq!(sum(&"(".repeat(5000)), None);
        assert_eq!(sum(&format!("{}1+1", "(".repeat(5000))), None);
    }

    #[test]
    fn pictures() {
        let manifest = r##"<Package><Applications><Application Id="Other"><uap:VisualElements Square44x44Logo="x.png"/></Application><Application Id="App" Executable="a.exe"><uap:VisualElements BackgroundColor="#25D366" Square44x44Logo="Assets\AppList.png" /></Application></Applications></Package>"##;
        assert_eq!(logo(manifest, "App").as_deref(), Some("Assets\\AppList.png"));
        assert_eq!(logo(manifest, "None"), None);
        let names: Vec<String> = ["AppList.scale-400.png", "AppList.targetsize-256.png", "AppList.targetsize-48_altform-unplated.png", "AppList.targetsize-256_altform-unplated.png", "AppList.targetsize-256_altform-unplated_contrast-black.png", "AppListWide.scale-400.png", "AppList.targetsize-256_altform-lightunplated.png"].map(String::from).to_vec();
        assert_eq!(best(&names, "AppList.png").unwrap(), "AppList.targetsize-256_altform-unplated.png");
        assert_eq!(best(&names[..1], "AppList.png").unwrap(), "AppList.scale-400.png");
        assert_eq!(best(&names[5..6], "AppList.png"), None);
    }
}
