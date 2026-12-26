//! What can be made of the files that somebody drops on the island.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Pdf,
    Jpg,
    Png,
    /// One picture for each page.
    Pictures,
    Text,
}

const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "heic", "gif", "webp", "tiff", "tif", "bmp"];

pub fn kind(file: &Path) -> String {
    file.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn choices(files: &[PathBuf]) -> Vec<Target> {
    let kinds: Vec<String> = files.iter().map(|file| kind(file)).collect();
    if kinds.is_empty() {
        vec![]
    } else if kinds.iter().all(|kind| kind == "pdf") {
        vec![Target::Pictures, Target::Text]
    } else if kinds.iter().all(|kind| PICTURES.contains(&kind.as_str())) {
        vec![Target::Pdf, if kinds.iter().all(|kind| kind.starts_with("jp")) { Target::Png } else { Target::Jpg }, Target::Text]
    } else {
        vec![]
    }
}

/// A name that is not taken, so nothing is ever overwritten.
pub fn free(folder: &Path, name: &str, end: &str) -> PathBuf {
    let path = |name: &str| folder.join(if end.is_empty() { name.to_string() } else { format!("{name}.{end}") });
    let mut free = path(name);
    let mut at = 2;
    while free.exists() {
        free = path(&format!("{name} {at}"));
        at += 1;
    }
    free
}

/// A PDF with one picture on each page. Every picture is a JPEG with its width and height.
pub fn album(pictures: &[(Vec<u8>, u32, u32)]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut places = Vec::new();
    let mut add = |out: &mut Vec<u8>, head: String, data: Option<&[u8]>| {
        places.push(out.len());
        out.extend(format!("{} 0 obj\n{head}\n", places.len()).bytes());
        if let Some(data) = data {
            out.extend(b"stream\n");
            out.extend(data);
            out.extend(b"\nendstream\n");
        }
        out.extend(b"endobj\n");
    };
    let kids: Vec<String> = (0..pictures.len()).map(|at| format!("{} 0 R", 3 + at * 3)).collect();
    add(&mut out, "<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    add(&mut out, format!("<< /Type /Pages /Count {} /Kids [{}] >>", pictures.len(), kids.join(" ")), None);
    for (at, (data, width, height)) in pictures.iter().enumerate() {
        // The longer side is as long as a sheet of A4.
        let scale = 842.0 / f64::from((*width).max(*height).max(1));
        let (w, h) = (f64::from(*width) * scale, f64::from(*height) * scale);
        let draw = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /P Do Q");
        let first = 3 + at * 3;
        add(&mut out, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Contents {} 0 R /Resources << /XObject << /P {} 0 R >> >> >>", first + 1, first + 2), None);
        add(&mut out, format!("<< /Length {} >>", draw.len()), Some(draw.as_bytes()));
        add(&mut out, format!("<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", data.len()), Some(data));
    }
    let start = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1).bytes());
    for place in &places {
        out.extend(format!("{place:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", places.len() + 1).bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_fits() {
        let of = |names: &[&str]| choices(&names.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(of(&["a.PNG", "b.jpg"]), [Target::Pdf, Target::Jpg, Target::Text]);
        assert_eq!(of(&["a.jpeg"]), [Target::Pdf, Target::Png, Target::Text]);
        assert_eq!(of(&["a.pdf"]), [Target::Pictures, Target::Text]);
        assert!(of(&["a.pdf", "b.png"]).is_empty() && of(&["a.zip"]).is_empty() && of(&[]).is_empty());
    }

    #[test]
    fn names_and_pages() {
        let folder = std::env::temp_dir().join(format!("kavra-free-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(free(&folder, "a", "pdf").ends_with("a.pdf"));
        std::fs::write(folder.join("a.pdf"), "x").unwrap();
        std::fs::write(folder.join("a 2.pdf"), "x").unwrap();
        assert!(free(&folder, "a", "pdf").ends_with("a 3.pdf"));
        std::fs::remove_dir_all(&folder).unwrap();
        let pdf = album(&[(vec![1, 2, 3], 200, 100), (vec![4], 10, 20)]);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 2") && text.contains("/MediaBox [0 0 842.00 421.00]") && text.ends_with("%%EOF\n"));
        for (at, line) in text.lines().skip_while(|line| *line != "xref").skip(3).take(8).enumerate() {
            let place: usize = line[..10].parse().unwrap();
            assert!(pdf[place..].starts_with(format!("{} 0 obj", at + 1).as_bytes()));
        }
    }
}
