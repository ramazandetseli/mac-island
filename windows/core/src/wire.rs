//! A tiny web server for the live screen. It only listens on this computer, and only behind an address that nobody can guess.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::time::Duration;

/// The other end of a web socket. What is sent waits in a short line, so a slow phone never holds up the screen.
#[derive(Clone)]
pub struct Line {
    out: SyncSender<Vec<u8>>,
    socket: Arc<TcpStream>,
    open: Arc<AtomicBool>,
}

impl PartialEq for Line {
    fn eq(&self, other: &Line) -> bool {
        Arc::ptr_eq(&self.socket, &other.socket)
    }
}

impl Line {
    fn new(socket: TcpStream) -> std::io::Result<Line> {
        let (out, wait) = sync_channel::<Vec<u8>>(256);
        let line = Line { out, socket: Arc::new(socket.try_clone()?), open: Arc::new(AtomicBool::new(true)) };
        let mine = line.clone();
        std::thread::spawn(move || {
            let mut socket = socket;
            // Ends when the last copy of the line is gone, or when nothing can be written any more.
            while let Ok(frame) = wait.recv_timeout(Duration::from_secs(60)) {
                if socket.write_all(&frame).is_err() {
                    break;
                }
            }
            mine.close();
        });
        Ok(line)
    }

    pub fn say(&self, text: &str) {
        self.put(1, text.as_bytes());
    }

    pub fn send(&self, body: &[u8]) {
        self.put(2, body);
    }

    fn put(&self, code: u8, body: &[u8]) {
        let mut frame = Vec::with_capacity(body.len() + 10);
        frame.push(128 | code);
        match body.len() {
            size @ 0..126 => frame.push(size as u8),
            size @ 126..65_536 => {
                frame.push(126);
                frame.extend((size as u16).to_be_bytes());
            }
            size => {
                frame.push(127);
                frame.extend((size as u64).to_be_bytes());
            }
        }
        frame.extend(body);
        if self.out.try_send(frame).is_err() {
            self.close();
        }
    }

    pub fn close(&self) {
        if self.open.swap(false, Relaxed) {
            let _ = self.socket.shutdown(Shutdown::Both);
        }
    }

    /// Reads until the other side goes. Text comes as true.
    pub fn read(&self, mut heard: impl FnMut(bool, Vec<u8>)) {
        let mut socket = &*self.socket;
        let mut take = |count: usize| {
            let mut bytes = vec![0; count];
            socket.read_exact(&mut bytes).ok().map(|_| bytes)
        };
        let (mut whole, mut text) = (Vec::new(), true);
        while let Some(head) = take(2) {
            let (code, mut count) = (head[0] & 15, u64::from(head[1] & 127));
            // Browsers always mask what they send.
            if head[1] & 128 == 0 {
                break;
            }
            if count > 125 {
                let Some(more) = take(if count == 126 { 2 } else { 8 }) else { break };
                count = more.iter().fold(0, |sum, byte| sum << 8 | u64::from(*byte));
            }
            if count + whole.len() as u64 > 262_144 {
                break;
            }
            let (Some(mask), Some(mut body)) = (take(4), take(count as usize)) else { break };
            body.iter_mut().enumerate().for_each(|(at, byte)| *byte ^= mask[at & 3]);
            match code {
                8 => break,
                9 => self.put(10, &body),
                0..3 => {
                    if code != 0 {
                        text = code == 1;
                    }
                    whole.append(&mut body);
                    if head[0] & 128 != 0 {
                        heard(text, std::mem::take(&mut whole));
                    }
                }
                _ => {}
            }
        }
        self.close();
    }
}

/// So many can be here at the same time.
const GUESTS: usize = 32;

pub struct Wire {
    pub port: u16,
    open: Arc<AtomicBool>,
}

impl Wire {
    /// page gets a mark for its own scripts and gives the whole page. joined runs on a thread of its own for each visitor.
    pub fn start(secret: String, page: impl Fn(&str) -> String + Send + Sync + 'static, joined: impl Fn(Line) + Send + Sync + 'static) -> std::io::Result<Wire> {
        let door = TcpListener::bind(("127.0.0.1", 0))?;
        let port = door.local_addr()?.port();
        let open = Arc::new(AtomicBool::new(true));
        let (still, all) = (open.clone(), Arc::new((secret, page, joined)));
        let count = Arc::new(());
        std::thread::spawn(move || {
            for guest in door.incoming() {
                if !still.load(Relaxed) {
                    break;
                }
                let (Ok(guest), all, one) = (guest, all.clone(), count.clone()) else { continue };
                // One phone needs a few lines. Whoever opens hundreds only wants to keep the computer busy.
                if Arc::strong_count(&count) > GUESTS {
                    continue;
                }
                std::thread::spawn(move || {
                    let _one = one;
                    let _ = serve(guest, port, &all.0, &all.1, &all.2);
                });
            }
        });
        Ok(Wire { port, open })
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        self.open.store(false, Relaxed);
        // Wakes the door, so that it closes now.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

fn serve(mut guest: TcpStream, port: u16, secret: &str, page: &impl Fn(&str) -> String, joined: &impl Fn(Line)) -> std::io::Result<()> {
    guest.set_nodelay(true)?;
    guest.set_read_timeout(Some(Duration::from_secs(25)))?;
    guest.set_write_timeout(Some(Duration::from_secs(25)))?;
    let mut head = Vec::new();
    let mut byte = [0];
    let begin = std::time::Instant::now();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16_384 || begin.elapsed() > Duration::from_secs(25) || guest.read(&mut byte)? == 0 {
            return Ok(());
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let mut rows = head.split("\r\n");
    let words: Vec<&str> = rows.next().unwrap_or("").split(' ').collect();
    let field = |name: &str| rows.clone().filter_map(|row| row.split_once(':')).find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim());
    let [verb, path, _] = words[..] else { return Ok(()) };
    if verb != "GET" {
        return Ok(());
    }
    let path = path.split('?').next().unwrap_or("");
    let inside = path.strip_prefix('/').and_then(|path| path.strip_prefix(secret));
    match inside {
        Some("") => {
            let mark = random(16);
            let host = field("host").filter(|host| host.chars().all(|one| one.is_ascii_alphanumeric() || ".:-".contains(one))).unwrap_or("localhost");
            let rules = format!("default-src 'none'; script-src https://telegram.org 'nonce-{mark}'; style-src 'unsafe-inline'; connect-src wss://{host} ws://127.0.0.1:{port}; frame-ancestors https://web.telegram.org; base-uri 'none'; form-action 'none'");
            answer(&mut guest, "200 OK", &page(&mark), &format!("Content-Type: text/html; charset=utf-8\r\nContent-Security-Policy: {rules}\r\n"))
        }
        Some("/ok") => answer(&mut guest, "200 OK", "kavra", "Content-Type: text/plain\r\n"),
        Some("/line") => {
            let Some(key) = field("sec-websocket-key").filter(|_| field("upgrade").is_some_and(|kind| kind.eq_ignore_ascii_case("websocket"))) else {
                return answer(&mut guest, "400 Bad Request", "", "");
            };
            let proof = STANDARD.encode(sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()));
            guest.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {proof}\r\n\r\n").as_bytes())?;
            joined(Line::new(guest)?);
            Ok(())
        }
        _ => answer(&mut guest, "404 Not Found", "", ""),
    }
}

fn answer(guest: &mut TcpStream, state: &str, body: &str, more: &str) -> std::io::Result<()> {
    write!(guest, "HTTP/1.1 {state}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n{more}\r\n{body}", body.len())
}

/// Letters and numbers that nobody can guess.
pub fn random(bytes: usize) -> String {
    let mut all = vec![0u8; bytes];
    getrandom::fill(&mut all).expect("no randomness, no secret");
    all.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Web sockets ask for this old sum in their greeting. It protects nothing here.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut state: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut all = data.to_vec();
    all.push(0x80);
    while all.len() % 64 != 56 {
        all.push(0);
    }
    all.extend((data.len() as u64 * 8).to_be_bytes());
    for block in all.chunks(64) {
        let mut words = [0u32; 80];
        for (word, four) in words.iter_mut().zip(block.chunks(4)) {
            *word = u32::from_be_bytes([four[0], four[1], four[2], four[3]]);
        }
        for at in 16..80 {
            words[at] = (words[at - 3] ^ words[at - 8] ^ words[at - 14] ^ words[at - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (at, word) in words.iter().enumerate() {
            let (mix, more) = match at {
                0..20 => (b & c | !b & d, 0x5a827999),
                20..40 => (b ^ c ^ d, 0x6ed9eba1),
                40..60 => (b & c | b & d | c & d, 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6u32),
            };
            let next = a.rotate_left(5).wrapping_add(mix).wrapping_add(e).wrapping_add(more).wrapping_add(*word);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
        }
        for (sum, part) in state.iter_mut().zip([a, b, c, d, e]) {
            *sum = sum.wrapping_add(part);
        }
    }
    let mut out = [0; 20];
    out.chunks_mut(4).zip(state).for_each(|(four, word)| four.copy_from_slice(&word.to_be_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn visit(port: u16, path: &str, more: &str) -> (TcpStream, String) {
        let mut guest = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(guest, "GET {path} HTTP/1.1\r\nHost: x.trycloudflare.com\r\n{more}\r\n").unwrap();
        let (mut said, mut byte) = (Vec::new(), [0]);
        while !said.ends_with(b"\r\n\r\n") && guest.read(&mut byte).unwrap() == 1 {
            said.push(byte[0]);
        }
        (guest, String::from_utf8(said).unwrap())
    }

    #[test]
    fn sums() {
        assert_eq!(STANDARD.encode(sha1(b"dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11")), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn talks() {
        let (tell, wait) = channel();
        let wire = Wire::start("secret".into(), |mark| format!("<p>{mark}</p>"), move |line| {
            let mine = line.clone();
            line.read(|text, body| {
                tell.send((text, body.clone())).unwrap();
                mine.say(&"y".repeat(300));
                mine.send(&vec![7; 70_000]);
            });
        })
        .unwrap();
        assert!(visit(wire.port, "/wrong", "").1.starts_with("HTTP/1.1 404"));
        assert!(visit(wire.port, "/secret/line", "").1.starts_with("HTTP/1.1 400"));
        let (mut guest, head) = visit(wire.port, "/secret?a=b", "");
        let mut body = String::new();
        guest.read_to_string(&mut body).unwrap();
        assert!(head.contains("connect-src wss://x.trycloudflare.com ") && head.contains(&format!("'nonce-{}'", &body[3..35])));
        let (mut guest, head) = visit(wire.port, "/secret/line", "Upgrade: websocket\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n");
        assert!(head.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
        // "hello" in two parts, masked.
        guest.write_all(&[0x01, 0x82, 1, 2, 3, 4, b'h' ^ 1, b'e' ^ 2, 0x80, 0x83, 0, 0, 0, 0, b'l', b'l', b'o']).unwrap();
        assert_eq!(wait.recv_timeout(Duration::from_secs(5)).unwrap(), (true, b"hello".to_vec()));
        let mut said = vec![0; 4 + 300 + 10 + 70_000];
        guest.read_exact(&mut said).unwrap();
        assert_eq!((&said[..4], said[4], &said[304..306], said[314]), (&[0x81, 126, 1, 44][..], b'y', &[0x82, 127][..], 7));
        // Without a mask it is not a browser.
        guest.write_all(&[0x81, 0x01, b'x']).unwrap();
        assert_eq!(guest.read(&mut [0; 8]).unwrap_or(0), 0);
        let port = wire.port;
        drop(wire);
        std::thread::sleep(Duration::from_millis(200));
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    }

    #[test]
    fn a_crowd_cannot_keep_it_busy() {
        let wire = Wire::start("secret".into(), |_| "page".into(), |_| {}).unwrap();
        // They connect and say nothing.
        let crowd: Vec<TcpStream> = (0..60).map(|_| TcpStream::connect(("127.0.0.1", wire.port)).unwrap()).collect();
        std::thread::sleep(Duration::from_millis(300));
        for guest in &crowd {
            guest.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        }
        let gone = crowd.iter().filter(|guest| { let mut guest = *guest; matches!(guest.read(&mut [0]), Ok(0)) || matches!(guest.read(&mut [0]), Err(trouble) if trouble.kind() == std::io::ErrorKind::ConnectionReset) }).count();
        assert!(gone >= 28, "{gone} were sent away");
        drop(crowd);
        std::thread::sleep(Duration::from_millis(300));
        assert!(visit(wire.port, "/secret", "").1.starts_with("HTTP/1.1 200"), "and then there is room again");
    }
}
