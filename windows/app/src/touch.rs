//! What a finger on the phone does here.
use crate::{lock, shell};
use kavra_core::live::Act;
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

static HELD: Mutex<bool> = Mutex::new(false);

fn mouse(flags: MOUSE_EVENT_FLAGS, x: i32, y: i32, data: i32) {
    let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, ..Default::default() } } };
    unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
}

/// Windows counts all screens together as 65536 steps.
fn go(x: i32, y: i32) {
    let [left, top, wide, high] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|what| unsafe { GetSystemMetrics(what) });
    let step = |at: i32, from: i32, size: i32| ((i64::from(at - from) * 65536 + 32768) / i64::from(size.max(1))) as i32;
    mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, step(x, left, wide), step(y, top, high), 0);
}

fn spot() -> POINT {
    let mut spot = POINT::default();
    let _ = unsafe { GetCursorPos(&mut spot) };
    spot
}

fn button(right: bool, down: bool) {
    // Somebody who writes with the left hand has the buttons the other way round.
    let right = right != (unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0);
    mouse(match (right, down) { (false, true) => MOUSEEVENTF_LEFTDOWN, (false, false) => MOUSEEVENTF_LEFTUP, (true, true) => MOUSEEVENTF_RIGHTDOWN, (true, false) => MOUSEEVENTF_RIGHTUP }, 0, 0, 0);
}

/// Does it, and says where the mouse is afterwards if it has moved.
pub fn perform(act: &Act, place: RECT) -> Option<(f64, f64)> {
    let (wide, high) = (f64::from(place.right - place.left), f64::from(place.bottom - place.top));
    let share = |spot: POINT| Some((f64::from(spot.x - place.left) / wide, f64::from(spot.y - place.top) / high));
    match act {
        Act::Move(x, y) => {
            go(place.left + (x * (wide - 1.0)) as i32, place.top + (y * (high - 1.0)) as i32);
            return share(spot());
        }
        Act::Slide(x, y) => {
            let from = spot();
            go((from.x + *x as i32).clamp(place.left, place.right - 1), (from.y + *y as i32).clamp(place.top, place.bottom - 1));
            return share(spot());
        }
        Act::Press(down) => {
            if std::mem::replace(&mut *lock(&HELD), *down) != *down {
                button(false, *down);
            }
        }
        Act::Click(count) => (0..(*count).max(1)).for_each(|_| {
            button(*count == 0, true);
            button(*count == 0, false);
        }),
        Act::Scroll(x, y) => {
            if y.abs() >= 1.0 {
                mouse(MOUSEEVENTF_WHEEL, 0, 0, (y * 1.2) as i32);
            }
            if x.abs() >= 1.0 {
                mouse(MOUSEEVENTF_HWHEEL, 0, 0, (-x * 1.2) as i32);
            }
        }
        Act::Swipe(way) => match way.as_str() {
            "left" => shell::keys(&[VK_MENU, VK_SHIFT, VK_ESCAPE]),
            "right" => shell::keys(&[VK_MENU, VK_ESCAPE]),
            "up" => shell::keys(&[VK_LWIN, VK_TAB]),
            _ => shell::keys(&[VK_LWIN, VIRTUAL_KEY(b'D'.into())]),
        },
        Act::Type(text, enter) => {
            write(text);
            if *enter {
                std::thread::sleep(Duration::from_millis(if text.is_empty() { 0 } else { 350 }));
                shell::keys(&[VK_RETURN]);
            }
        }
        Act::Key(keys) => {
            if let Some(keys) = stroke(keys) {
                shell::keys(&keys);
            }
        }
        Act::Screen => {}
    }
    None
}

/// Short text letter by letter. Longer text through the clipboard, which gets its old text back.
fn write(text: &str) {
    let long = text.chars().count() > 24 || text.contains('\n');
    if long {
        if let Ok(mut board) = arboard::Clipboard::new() {
            let old = board.get_text().ok();
            // A picture on the clipboard would be lost, so then it goes letter by letter too.
            if (old.is_some() || board.get_image().is_err()) && board.set_text(text).is_ok() {
                shell::keys(&[VK_CONTROL, VIRTUAL_KEY(b'V'.into())]);
                std::thread::sleep(Duration::from_millis(900));
                if board.get_text().is_ok_and(|now| now.replace("\r\n", "\n") == text.replace("\r\n", "\n")) {
                    let _ = match old {
                        Some(old) => board.set_text(old),
                        None => board.clear(),
                    };
                }
                return;
            }
        }
    }
    let input = |unit: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: unit, dwFlags: if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE }, ..Default::default() } } };
    let all: Vec<INPUT> = text.encode_utf16().flat_map(|unit| [input(unit, false), input(unit, true)]).collect();
    for some in all.chunks(200) {
        unsafe { SendInput(some, std::mem::size_of::<INPUT>() as i32) };
    }
}

/// "ctrl+shift+a"
fn stroke(text: &str) -> Option<Vec<VIRTUAL_KEY>> {
    let mut parts: Vec<&str> = text.split('+').collect();
    let last = parts.pop()?;
    let mut keys = Vec::new();
    for part in parts {
        keys.push(match part {
            "ctrl" => VK_CONTROL,
            "win" | "cmd" => VK_LWIN,
            "alt" => VK_MENU,
            "shift" => VK_SHIFT,
            _ => return None,
        });
    }
    let last = match last {
        "escape" => VK_ESCAPE,
        "tab" => VK_TAB,
        "delete" => VK_BACK,
        "return" => VK_RETURN,
        "space" => VK_SPACE,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        one => {
            let mut letters = one.encode_utf16();
            let (letter, None) = (letters.next()?, letters.next()) else { return None };
            let found = unsafe { VkKeyScanW(letter) };
            if found == -1 {
                return None;
            }
            // Some letters need Shift or AltGr on this keyboard.
            for (bit, key) in [(1, VK_SHIFT), (2, VK_CONTROL), (4, VK_MENU)] {
                if (found >> 8) & bit != 0 && !keys.contains(&key) {
                    keys.push(key);
                }
            }
            VIRTUAL_KEY((found & 0xff) as u16)
        }
    };
    keys.push(last);
    Some(keys)
}
