//! Windows itself: which windows are open, what they belong to, and how to open, focus and close them.
use crate::config::Pin;
use crate::paint::Pixels;
use base64::Engine;
use std::path::{Path, PathBuf};
use windows::core::{Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, MAX_PATH, PROPERTYKEY, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, STGM_READ};
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LWIN, VK_MENU};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2, IShellItemImageFactory, IShellLinkW, SHCreateItemFromParsingName, SHGetKnownFolderItem, ShellExecuteW, ShellLink, KF_FLAG_DEFAULT, SIGDN, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SLGP_RAWPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindowAsync, GWL_EXSTYLE, GW_OWNER, SW_HIDE, SW_MINIMIZE, SW_RESTORE,
    SW_SHOWNORMAL, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
const LINK_TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };

pub fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
}

/// The music controls answer on other threads, so they need the free-threaded kind.
pub fn free() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// Windows can be told to show apps in light colours.
pub fn light() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value = 0u32;
    let mut size = 4u32;
    unsafe {
        let _ = RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), &HSTRING::from("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut value as *mut _ as *mut _), Some(&mut size));
    }
    value == 1
}

pub struct Open {
    pub id: isize,
    pub title: String,
    pub key: String,
    pub open: String,
}

fn text(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|letter| *letter == 0).unwrap_or(buffer.len())])
}

pub fn taken(text: PWSTR) -> String {
    unsafe {
        let result = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as *const _));
        result
    }
}

pub fn class(window: HWND) -> String {
    let mut buffer = [0u16; 128];
    unsafe { GetClassNameW(window, &mut buffer) };
    text(&buffer)
}

fn program(process: HANDLE) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size).ok()? };
    Some(text(&buffer))
}

/// Programs that update themselves live in a new folder after each update, so their key leaves that folder out.
pub fn key_of(program: &str) -> String {
    let path = Path::new(program);
    let folder = path.parent();
    if let (Some(name), Some(folder)) = (path.file_name(), folder) {
        let root = folder.parent();
        if folder.file_name().is_some_and(|name| name.to_string_lossy().starts_with("app-")) {
            if let Some(root) = root.filter(|root| root.join("Update.exe").exists()) {
                return format!("exe:{}", root.join(name).to_string_lossy().to_lowercase());
            }
        }
    }
    format!("exe:{}", program.to_lowercase())
}

/// The file that a process runs.
pub fn file_of(id: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let program = program(process);
        let _ = CloseHandle(process);
        program
    }
}

/// The app that a process belongs to: its key, and what opens it.
pub fn of(id: u32) -> Option<(String, String)> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()? };
    let mut buffer = [0u16; 256];
    let mut size = buffer.len() as u32;
    let packaged = unsafe { GetApplicationUserModelId(process, &mut size, Some(PWSTR(buffer.as_mut_ptr()))).is_ok() };
    let program = program(process);
    unsafe {
        let _ = CloseHandle(process);
    }
    if packaged {
        let id = text(&buffer);
        return Some((format!("app:{}", id.to_lowercase()), format!("shell:AppsFolder\\{id}")));
    }
    program.map(|program| (key_of(&program), program))
}

/// What a window belongs to: its key, and what opens that app again.
fn owner(window: HWND) -> Option<(String, String)> {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    if id == 0 || id == unsafe { GetCurrentProcessId() } {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()? };
    let mut buffer = [0u16; 256];
    let mut size = buffer.len() as u32;
    let packaged = unsafe { GetApplicationUserModelId(process, &mut size, Some(PWSTR(buffer.as_mut_ptr()))).is_ok() };
    let program = program(process);
    unsafe {
        let _ = CloseHandle(process);
    }
    let program = program?;
    let frame = program.to_lowercase().ends_with("\\applicationframehost.exe");
    let app = if packaged {
        Some(text(&buffer))
    } else if frame {
        let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(window).ok()? };
        Some(unsafe { store.GetValue(&APP_ID).ok()? }.to_string()).filter(|id| !id.is_empty())
    } else {
        None
    };
    match app {
        Some(id) => Some((format!("app:{}", id.to_lowercase()), format!("shell:AppsFolder\\{id}"))),
        None if frame => None,
        None => Some((key_of(&program), program)),
    }
}

pub fn windows() -> Vec<Open> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> windows::core::BOOL {
        (*(list.0 as *mut Vec<HWND>)).push(window);
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
    }
    all.into_iter()
        .filter_map(|window| unsafe {
            if !IsWindowVisible(window).as_bool() {
                return None;
            }
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
            let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
            if style & WS_EX_TOOLWINDOW.0 != 0 || owned && style & WS_EX_APPWINDOW.0 == 0 {
                return None;
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
            if cloaked != 0 || matches!(class(window).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow") {
                return None;
            }
            let mut buffer = [0u16; 300];
            GetWindowTextW(window, &mut buffer);
            let title = text(&buffer);
            if title.is_empty() {
                return None;
            }
            let (key, open) = owner(window)?;
            Some(Open { id: window.0 as isize, title, key, open })
        })
        .collect()
}

pub fn front() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn ours(window: HWND) -> bool {
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut id));
        id == GetCurrentProcessId()
    }
}

pub fn focus(id: isize) {
    let window = HWND(id as *mut _);
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
        if !SetForegroundWindow(window).as_bool() || GetForegroundWindow() != window {
            // Windows lets a program change the front window only while a key is down.
            keys(&[VK_MENU]);
            let _ = SetForegroundWindow(window);
        }
    }
}

pub fn minimize(id: isize) {
    unsafe {
        let _ = ShowWindowAsync(HWND(id as *mut _), SW_MINIMIZE);
    }
}

/// Asks a window to close. Says whether it could be asked.
pub fn close(id: isize) -> bool {
    unsafe { PostMessageW(Some(HWND(id as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// Asks once more with the rights of an administrator. Windows shows its own question first, and the person decides there.
pub fn close_as_admin(windows: &[isize]) {
    let mut ids: Vec<u32> = windows
        .iter()
        .map(|window| {
            let mut id = 0;
            unsafe { GetWindowThreadProcessId(HWND(*window as *mut _), Some(&mut id)) };
            id
        })
        .filter(|id| *id > 4)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return;
    }
    // Without /F the program is asked, not killed, so nothing unsaved is lost.
    let words = ids.iter().map(|id| format!("/PID {id}")).collect::<Vec<_>>().join(" ");
    let tool = format!("{}\\System32\\taskkill.exe", std::env::var("windir").unwrap_or("C:\\Windows".into()));
    unsafe { ShellExecuteW(None, &HSTRING::from("runas"), &HSTRING::from(tool), &HSTRING::from(words), PCWSTR::null(), SW_HIDE) };
}

pub fn keys(keys: &[VIRTUAL_KEY]) {
    let input = |key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() } } };
    let all: Vec<INPUT> = keys.iter().map(|key| input(*key, KEYBD_EVENT_FLAGS(0))).chain(keys.iter().rev().map(|key| input(*key, KEYEVENTF_KEYUP))).collect();
    unsafe { SendInput(&all, std::mem::size_of::<INPUT>() as i32) };
}

pub fn press(what: &str) {
    let new = build() >= 22000;
    match what {
        "start" => keys(&[VK_LWIN]),
        "news" if new => keys(&[VK_LWIN, VIRTUAL_KEY(b'N'.into())]),
        "quick" | "news" => keys(&[VK_LWIN, VIRTUAL_KEY(b'A'.into())]),
        "desktop" => keys(&[VK_LWIN, VIRTUAL_KEY(b'D'.into())]),
        _ => {}
    }
}

fn build() -> u32 {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buffer = [0u16; 32];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    unsafe {
        let _ = RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), &HSTRING::from("CurrentBuild"), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr() as *mut _), Some(&mut size));
    }
    text(&buffer).parse().unwrap_or(0)
}

pub fn autostart(on: bool) {
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let (folder, name) = (HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), HSTRING::from("Kavra"));
    unsafe {
        if !on {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &folder, &name);
        } else if let Ok(program) = std::env::current_exe() {
            let value: Vec<u16> = format!("\"{}\"", program.display()).encode_utf16().chain([0]).collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &folder, &name, REG_SZ.0, Some(value.as_ptr() as *const _), (value.len() * 2) as u32);
        }
    }
}

pub fn open(what: &str) -> bool {
    let folder = Path::new(what).parent().filter(|folder| folder.is_dir()).map(|folder| HSTRING::from(folder.as_os_str())).unwrap_or_default();
    unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(what), PCWSTR::null(), &folder, SW_SHOWNORMAL).0 as isize > 32 }
}

/// Every app in the Start menu, whether it came from the Store or from an installer.
pub fn installed() -> Vec<Pin> {
    let read = || -> windows::core::Result<Vec<Pin>> {
        let mut result = Vec::new();
        unsafe {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut item = [None];
                let mut count = 0;
                if all.Next(&mut item, Some(&mut count)).is_err() || count == 0 {
                    break;
                }
                let Some(item) = item[0].take() else { break };
                let name = |kind: SIGDN| item.GetDisplayName(kind).map(taken).unwrap_or_default();
                let (title, id) = (name(SIGDN_NORMALDISPLAY), name(SIGDN_PARENTRELATIVEPARSING));
                let word = title.to_lowercase();
                if title.is_empty() || id.is_empty() || id.starts_with("http") || word.starts_with("uninstall") || word.contains("kaldır") {
                    continue;
                }
                let target = item.cast::<IShellItem2>().and_then(|item| item.GetString(&LINK_TARGET)).map(taken).unwrap_or_default();
                if !target.is_empty() && !target.to_lowercase().ends_with(".exe") {
                    continue;
                }
                let key = if id.contains('!') || target.is_empty() { format!("app:{}", id.to_lowercase()) } else { key_of(&target) };
                result.push(Pin { key, name: title, open: format!("shell:AppsFolder\\{id}") });
            }
        }
        Ok(result)
    };
    let mut result = read().unwrap_or_else(|trouble| {
        crate::config::note(&format!("apps folder: {trouble}"));
        Vec::new()
    });
    let mut seen = std::collections::HashSet::new();
    result.retain(|app| seen.insert(app.key.clone()));
    result
}

/// Makes a pin from a program or a shortcut.
pub fn pin(path: &Path) -> Option<Pin> {
    let name = path.file_stem()?.to_string_lossy().into_owned();
    let open = path.to_string_lossy().into_owned();
    match path.extension()?.to_string_lossy().to_lowercase().as_str() {
        "exe" => Some(Pin { key: key_of(&open), name: title(&open).unwrap_or(name), open }),
        "lnk" => {
            let (target, words, id) = read_link(path)?;
            if id == "Microsoft.Windows.Explorer" {
                let explorer = format!("{}\\explorer.exe", std::env::var("windir").unwrap_or_else(|_| "C:\\Windows".into()));
                return Some(Pin { key: key_of(&explorer), name: title(&explorer).unwrap_or(name), open: explorer });
            }
            if target.is_empty() {
                return (!id.is_empty()).then(|| Pin { key: format!("app:{}", id.to_lowercase()), name, open });
            }
            let target = PathBuf::from(target);
            let updated = words.split("--processStart").nth(1).map(|rest| rest.trim().trim_matches('"').split(['"', ' ']).next().unwrap_or("").to_string()).filter(|program| !program.is_empty());
            let key = match (updated, target.parent()) {
                (Some(program), Some(folder)) => format!("exe:{}", folder.join(program).to_string_lossy().to_lowercase()),
                _ => key_of(&target.to_string_lossy()),
            };
            Some(Pin { key, name, open })
        }
        _ => None,
    }
}

fn read_link(path: &Path) -> Option<(String, String, String)> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path.as_os_str()), STGM_READ).ok()?;
        let mut target = [0u16; MAX_PATH as usize * 4];
        let _ = link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32);
        let mut words = [0u16; 1024];
        let _ = link.GetArguments(&mut words);
        let id = link.cast::<IPropertyStore>().and_then(|store| store.GetValue(&APP_ID)).map(|value| value.to_string()).unwrap_or_default();
        Some((full(&text(&target)), text(&words), id))
    }
}

/// Fills in names such as %windir%.
fn full(path: &str) -> String {
    let mut parts = path.split('%');
    let mut result = parts.next().unwrap_or("").to_string();
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.next()) {
            (Ok(value), Some(rest)) => result += &(value + rest),
            (_, rest) => result += &format!("%{name}{}", rest.map(|rest| format!("%{rest}")).unwrap_or_default()),
        }
    }
    result
}

/// The pins of the Windows taskbar, for the first start.
pub fn taskbar_pins() -> Vec<Pin> {
    let folder = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
    let mut files: Vec<_> = folder.read_dir().into_iter().flatten().flatten().map(|file| file.path()).collect();
    files.sort_by_key(|file| file.metadata().and_then(|about| about.created()).ok());
    let mut pins: Vec<Pin> = files.iter().filter_map(|file| pin(file)).collect();
    let explorer = PathBuf::from(std::env::var_os("windir").unwrap_or_else(|| "C:\\Windows".into())).join("explorer.exe");
    if let Some(files) = pin(&explorer).filter(|files| !pins.iter().any(|pin| pin.key == files.key)) {
        pins.insert(0, files);
    }
    let mut seen = std::collections::HashSet::new();
    pins.retain(|pin| seen.insert(pin.key.clone()));
    pins
}

/// The name a program gives itself, such as "Visual Studio Code".
pub fn title(open: &str) -> Option<String> {
    let path = HSTRING::from(open);
    unsafe {
        if open.starts_with("shell:") {
            let item: IShellItem = SHCreateItemFromParsingName(&path, None).ok()?;
            return item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(taken);
        }
        let size = GetFileVersionInfoSizeW(&path, None);
        let mut data = vec![0u8; size as usize];
        if size == 0 || GetFileVersionInfoW(&path, None, size, data.as_mut_ptr() as *mut _).is_err() {
            return None;
        }
        let mut found = std::ptr::null_mut();
        let mut length = 0;
        if !VerQueryValueW(data.as_ptr() as *const _, &HSTRING::from("\\VarFileInfo\\Translation"), &mut found, &mut length).as_bool() || length < 4 {
            return None;
        }
        let (language, page) = (*(found as *const u16), *(found as *const u16).add(1));
        let name = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{page:04x}\\FileDescription"));
        if !VerQueryValueW(data.as_ptr() as *const _, &name, &mut found, &mut length).as_bool() || length < 2 {
            return None;
        }
        Some(text(std::slice::from_raw_parts(found as *const u16, length as usize)).trim().to_string()).filter(|name| !name.is_empty())
    }
}

fn picture(item: &IShellItemImageFactory, size: i32) -> Option<Pixels> {
    unsafe {
        let bitmap = item.GetImage(windows::Win32::Foundation::SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let mut about = BITMAP::default();
        GetObjectW(bitmap.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut about as *mut _ as *mut _));
        let (width, height) = (about.bmWidth.max(0), about.bmHeight.max(0));
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let screen = GetDC(None);
        let lines = GetDIBits(screen, bitmap, 0, height as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, screen);
        let _ = DeleteObject(bitmap.into());
        if lines == 0 || pixels.is_empty() {
            return None;
        }
        let solid = pixels.chunks_exact(4).all(|pixel| pixel[3] == 0);
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            if solid {
                pixel[3] = 255;
            } else if pixel[3] > 0 {
                for at in 0..3 {
                    pixel[at] = (u32::from(pixel[at]) * 255 / u32::from(pixel[3])).min(255) as u8;
                }
            }
        }
        Some(Pixels { data: pixels, width: width as u32, height: height as u32 })
    }
}

/// An old program has only a small icon, and Windows puts it in the middle of a big, empty frame.
fn lost(picture: &Pixels) -> bool {
    let (wide, tall) = (picture.width, picture.height);
    let middle = |at: u32, size: u32| at > size / 3 && at < size - size / 3;
    let edge = |at: u32, size: u32| at < 5 || at + 5 >= size;
    !picture.data.chunks_exact(4).enumerate().any(|(at, pixel)| {
        let (x, y) = (at as u32 % wide, at as u32 / wide);
        pixel[3] > 8 && !(middle(x, wide) && middle(y, tall)) && !edge(x, wide) && !edge(y, tall)
    })
}

/// The picture of a Store app as it is. Asked for an icon, Windows would put a plate in the app's colour behind it.
fn plain(id: &str) -> Option<Pixels> {
    use kavra_core::search::{best, logo};
    let place = windows::ApplicationModel::AppInfo::GetFromAppUserModelId(&HSTRING::from(id)).and_then(|app| app.Package()?.InstalledPath()).ok()?.to_string_lossy();
    let place = Path::new(&place);
    let manifest = std::fs::read(place.join("AppxManifest.xml")).ok()?;
    let logo = logo(&String::from_utf8_lossy(&manifest), id.split('!').nth(1)?)?;
    let (folder, name) = logo.rsplit_once(['\\', '/']).map_or((place.to_path_buf(), logo.as_str()), |(folder, name)| (place.join(folder), name));
    let names: Vec<String> = std::fs::read_dir(&folder).ok()?.flatten().map(|file| file.file_name().to_string_lossy().into_owned()).collect();
    trimmed(read_png(&folder.join(best(&names, name)?))?)
}

fn read_png(file: &Path) -> Option<Pixels> {
    let mut decoder = png::Decoder::new(std::fs::File::open(file).ok()?);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()];
    let about = reader.next_frame(&mut data).ok()?;
    data.truncate(about.buffer_size());
    let data = match about.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]]).collect(),
        _ => return None,
    };
    Some(Pixels { data, width: about.width, height: about.height })
}

/// Cuts the empty edge off, so that this icon is as big as the others. It stays square.
fn trimmed(picture: Pixels) -> Option<Pixels> {
    let (wide, tall) = (picture.width as usize, picture.height as usize);
    let seen = |x: usize, y: usize| picture.data[(y * wide + x) * 4 + 3] > 12;
    let left = (0..wide).find(|x| (0..tall).any(|y| seen(*x, y)))?;
    let right = (0..wide).rfind(|x| (0..tall).any(|y| seen(*x, y)))?;
    let top = (0..tall).find(|y| (0..wide).any(|x| seen(x, *y)))?;
    let bottom = (0..tall).rfind(|y| (0..wide).any(|x| seen(x, *y)))?;
    let inside = (right - left + 1).max(bottom - top + 1);
    let size = (inside as f32 * 1.06).ceil() as usize;
    let (dx, dy) = ((size - (right - left + 1)) / 2, (size - (bottom - top + 1)) / 2);
    let mut data = vec![0; size * size * 4];
    for y in top..=bottom {
        let (from, to) = ((y * wide + left) * 4, ((y - top + dy) * size + dx) * 4);
        let long = (right - left + 1) * 4;
        data[to..to + long].copy_from_slice(&picture.data[from..from + long]);
    }
    Some(Pixels { data, width: size as u32, height: size as u32 })
}

/// The icon of a program, a shortcut or a Store app.
pub fn icon(open: &str) -> Option<Pixels> {
    if let Some(plain) = open.strip_prefix("shell:AppsFolder\\").filter(|id| id.contains('!')).and_then(plain) {
        return Some(plain);
    }
    let item: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(&HSTRING::from(open), None).ok()? };
    let big = picture(&item, 192)?;
    Some(if lost(&big) { picture(&item, 48).unwrap_or(big) } else { big })
}

pub fn png(picture: &Pixels) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&picture.data).ok()?;
    Some(file)
}

/// A picture in the form a web page can show.
pub fn picture_url(picture: &Pixels) -> Option<String> {
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png(picture)?)))
}

pub fn volume(what: &str) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP};
    let (key, times) = match what {
        "up" => (VK_VOLUME_UP, 5),
        "down" => (VK_VOLUME_DOWN, 5),
        "mute" => (VK_VOLUME_MUTE, 1),
        _ => return,
    };
    (0..times).for_each(|_| keys(&[key]));
}

pub fn lock_desk() {
    let _ = unsafe { windows::Win32::System::Shutdown::LockWorkStation() };
}

/// Finds a program the way a terminal does, but never in the folder where it would run. A project could bring a claude.cmd of its own.
pub fn on_path(name: &str) -> Option<std::path::PathBuf> {
    let places = std::env::var_os("PATH").unwrap_or_default();
    let ends = ["exe", "cmd", "bat"];
    // Installers often forget to tell Windows where they have put something, so the usual places count too.
    let own = |name: &str, inside: &str| std::env::var_os(name).map(|place| Path::new(&place).join(inside));
    let usual = [own("USERPROFILE", ".local\\bin"), own("LOCALAPPDATA", "Microsoft\\WinGet\\Links"), own("APPDATA", "npm"), own("USERPROFILE", ".claude\\local")];
    std::env::split_paths(&places).chain(usual.into_iter().flatten()).filter(|place| place.is_absolute()).find_map(|place| ends.iter().map(|end| place.join(format!("{name}.{end}"))).find(|file| file.is_file()))
}

/// Nobody can see or use the desktop behind the lock screen.
pub fn locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, SwitchDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_SWITCHDESKTOP};
    unsafe {
        let Ok(desktop) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP) else { return true };
        let open = SwitchDesktop(desktop).is_ok();
        let _ = CloseDesktop(desktop);
        !open
    }
}

/// How full the battery is, and whether it is plugged in. Nothing on a computer without one.
pub fn battery() -> Option<(u8, bool)> {
    let mut power = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
    unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut power) }.ok()?;
    (power.BatteryLifePercent <= 100 && power.BatteryFlag & 128 == 0).then_some((power.BatteryLifePercent, power.ACLineStatus == 1))
}

/// A picture of the main screen.
pub fn photograph() -> Option<Pixels> {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let screen = GetDC(None);
        let paper = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(paper, bitmap.into());
        let copied = BitBlt(paper, 0, 0, width, height, Some(screen), 0, 0, SRCCOPY).is_ok();
        SelectObject(paper, old);
        let mut about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut data = vec![0u8; (width * height * 4).max(0) as usize];
        let read = GetDIBits(paper, bitmap, 0, height as u32, Some(data.as_mut_ptr() as *mut _), &mut about, DIB_RGB_COLORS);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(paper);
        ReleaseDC(None, screen);
        for pixel in data.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        (copied && read > 0 && data.chunks_exact(4).any(|pixel| pixel[..3] != [0, 0, 0])).then_some(Pixels { data, width: width as u32, height: height as u32 })
    }
}
