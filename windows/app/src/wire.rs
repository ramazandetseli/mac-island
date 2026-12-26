//! Talks to the server of the shared bot, with what Windows brings along.
use std::ffi::c_void;
use std::sync::Mutex;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Handle> {
        (!raw.is_null()).then_some(Handle(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

pub struct Answer {
    pub code: u32,
    pub body: Vec<u8>,
    pub name: String,
}

struct Open {
    request: Handle,
    _place: Handle,
    _session: Handle,
}

/// https everywhere, except for a server on this computer.
fn split(base: &str) -> Option<(bool, &str, u16)> {
    let (secure, rest) = base.strip_prefix("https://").map(|rest| (true, rest)).or_else(|| base.strip_prefix("http://127.0.0.1").map(|_| (false, &base[7..])))?;
    let (host, port) = rest.trim_end_matches('/').split_once(':').map_or((rest.trim_end_matches('/'), if secure { 443 } else { 80 }), |(host, port)| (host, port.parse().unwrap_or(0)));
    (!host.is_empty() && port > 0 && !host.contains('/')).then_some((secure, host, port))
}

pub fn fits(base: &str) -> bool {
    split(base).is_some()
}

fn open(base: &str, secret: &str, verb: &str, path: &str, more: &str, body: &[u8], socket: bool) -> Option<Open> {
    let (secure, host, port) = split(base)?;
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("Kavra"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        let place = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(place.0, &HSTRING::from(verb), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        WinHttpSetTimeouts(request.0, 15_000, 15_000, 120_000, if socket { 0 } else { 120_000 }).ok()?;
        if socket {
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None).ok()?;
        }
        let who = if secret.is_empty() { String::new() } else { format!("Authorization: Bearer {secret}\r\n") };
        let headers: Vec<u16> = format!("{who}Content-Type: application/json\r\n{more}").encode_utf16().collect();
        WinHttpSendRequest(request.0, Some(&headers), (!body.is_empty()).then_some(body.as_ptr() as *const c_void), body.len() as u32, body.len() as u32, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        Some(Open { request, _place: place, _session: session })
    }
}

fn header(request: &Handle, what: u32, name: &str) -> String {
    let mut buffer = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let name = HSTRING::from(name);
    let name = if name.is_empty() { PCWSTR::null() } else { PCWSTR(name.as_ptr()) };
    let read = unsafe { WinHttpQueryHeaders(request.0, what, name, Some(buffer.as_mut_ptr() as *mut c_void), &mut size, std::ptr::null_mut()) };
    if read.is_ok() { String::from_utf16_lossy(&buffer[..size as usize / 2]) } else { String::new() }
}

pub fn ask(base: &str, secret: &str, verb: &str, path: &str, more: &str, body: &[u8]) -> Option<Answer> {
    let open = open(base, secret, verb, path, more, body, false)?;
    let mut all = Vec::new();
    let mut part = vec![0u8; 65_536];
    loop {
        let mut size = 0;
        unsafe { WinHttpReadData(open.request.0, part.as_mut_ptr() as *mut c_void, part.len() as u32, &mut size) }.ok()?;
        if size == 0 {
            break;
        }
        all.extend_from_slice(&part[..size as usize]);
        if all.len() > 60_000_000 {
            return None;
        }
    }
    let code = header(&open.request, WINHTTP_QUERY_STATUS_CODE, "").parse().unwrap_or(0);
    Some(Answer { code, body: all, name: header(&open.request, WINHTTP_QUERY_CUSTOM, "X-Name") })
}

/// The one open line. Another thread may cut it, so whoever takes it out of here closes it.
static LINE: Mutex<usize> = Mutex::new(0);

pub fn cut() {
    let line = std::mem::take(&mut *crate::lock(&LINE));
    if line != 0 {
        let _ = unsafe { WinHttpCloseHandle(line as *mut c_void) };
    }
}

pub struct Socket {
    line: usize,
    _place: Handle,
    _session: Handle,
    pub ended: u16,
}

pub fn listen(base: &str, secret: &str) -> Option<Socket> {
    let Open { request, _place, _session } = open(base, secret, "GET", "/listen", "", &[], true)?;
    let line = unsafe { WinHttpWebSocketCompleteUpgrade(request.0, None) } as usize;
    if line == 0 {
        return None;
    }
    *crate::lock(&LINE) = line;
    Some(Socket { line, _place, _session, ended: 0 })
}

impl Socket {
    /// Waits for the next message. Windows itself keeps the line alive and notices when it breaks.
    pub fn hear(&mut self) -> Option<String> {
        let mut all = Vec::new();
        let mut part = vec![0u8; 16_384];
        loop {
            let (mut size, mut kind) = (0, WINHTTP_WEB_SOCKET_BUFFER_TYPE(0));
            let trouble = unsafe { WinHttpWebSocketReceive(self.line as *const c_void, part.as_mut_ptr() as *mut c_void, part.len() as u32, &mut size, &mut kind) };
            if trouble != 0 {
                return None;
            }
            if kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
                let mut read = 0;
                unsafe { WinHttpWebSocketQueryCloseStatus(self.line as *const c_void, &mut self.ended, None, 0, &mut read) };
                return None;
            }
            all.extend_from_slice(&part[..size as usize]);
            if all.len() > 1_000_000 {
                return None;
            }
            if kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE || kind == WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE {
                return String::from_utf8(all).ok();
            }
        }
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        cut();
    }
}
