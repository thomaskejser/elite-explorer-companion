use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HHOOK, KBDLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    NextTable,
    PrevTable,
    NextRow,
    PrevRow,
    MarkWrong,
    NeutronRoute,
    AliasRouted,
    GalaxyCapture,
    Tour,
}

pub const BINDINGS: [(&str, Action); 9] = [
    ("page down", Action::NextTable),
    ("page up", Action::PrevTable),
    ("down", Action::NextRow),
    ("up", Action::PrevRow),
    ("shift+backspace", Action::MarkWrong),
    ("shift+n", Action::NeutronRoute),
    ("shift+a", Action::AliasRouted),
    ("shift+s", Action::GalaxyCapture),
    ("shift+t", Action::Tour),
];

pub fn description(action: Action) -> &'static str {
    match action {
        Action::PrevTable => "previous table",
        Action::NextTable => "next table",
        Action::PrevRow => "previous row",
        Action::NextRow => "next row",
        Action::MarkWrong => "mark the selected row as not existing",
        Action::NeutronRoute => "neutron route to the selected row (again to clear)",
        Action::AliasRouted => "the selected row is the plotted route's destination, renamed",
        Action::GalaxyCapture => "capture the galaxy map",
        Action::Tour => "tour every ticked destination within 1,000 Ly (again to clear)",
    }
}

fn setting_key(action: Action) -> &'static str {
    match action {
        Action::NextTable => "next_table",
        Action::PrevTable => "previous_table",
        Action::NextRow => "next_row",
        Action::PrevRow => "previous_row",
        Action::MarkWrong => "mark_wrong",
        Action::NeutronRoute => "neutron_route",
        Action::AliasRouted => "alias_routed",
        Action::GalaxyCapture => "galaxy_capture",
        Action::Tour => "tour",
    }
}

fn index(action: Action) -> usize {
    BINDINGS.iter().position(|(_, a)| *a == action).expect("every action has a default binding")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Key {
    Shift,
    Ctrl,
    Alt,
    Win,
    Vk(u16),
}

const MODIFIERS: [(Key, &str); 4] = [(Key::Shift, "shift"), (Key::Ctrl, "ctrl"), (Key::Alt, "alt"), (Key::Win, "win")];

const NAMED: [(u16, &str); 36] = [
    (0x08, "backspace"),
    (0x09, "tab"),
    (0x0D, "enter"),
    (0x13, "pause"),
    (0x14, "caps lock"),
    (0x1B, "escape"),
    (0x20, "space"),
    (0x21, "page up"),
    (0x22, "page down"),
    (0x23, "end"),
    (0x24, "home"),
    (0x25, "left"),
    (0x26, "up"),
    (0x27, "right"),
    (0x28, "down"),
    (0x2C, "print screen"),
    (0x2D, "insert"),
    (0x2E, "delete"),
    (0x6A, "num *"),
    (0x6B, "num +"),
    (0x6D, "num -"),
    (0x6E, "num ."),
    (0x6F, "num /"),
    (0x90, "num lock"),
    (0x91, "scroll lock"),
    (0xBA, ";"),
    (0xBB, "="),
    (0xBC, ","),
    (0xBD, "-"),
    (0xBE, "."),
    (0xBF, "/"),
    (0xC0, "`"),
    (0xDB, "["),
    (0xDC, "\\"),
    (0xDD, "]"),
    (0xDE, "'"),
];

fn key_name(key: Key) -> String {
    if let Some((_, name)) = MODIFIERS.iter().find(|(k, _)| *k == key) {
        return name.to_string();
    }
    let Key::Vk(vk) = key else { unreachable!() };
    if let Some((_, name)) = NAMED.iter().find(|(v, _)| *v == vk) {
        return name.to_string();
    }
    match vk {
        0x30..=0x39 | 0x41..=0x5A => ((vk as u8) as char).to_ascii_lowercase().to_string(),
        0x60..=0x69 => format!("num {}", vk - 0x60),
        0x70..=0x87 => format!("f{}", vk - 0x6F),
        _ => format!("vk {vk:#04x}"),
    }
}

fn parse_key(word: &str) -> Option<Key> {
    let word = word.trim().to_lowercase();
    if let Some((k, _)) = MODIFIERS.iter().find(|(_, n)| *n == word) {
        return Some(*k);
    }
    if let Some((vk, _)) = NAMED.iter().find(|(_, n)| *n == word) {
        return Some(Key::Vk(*vk));
    }
    let b = word.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
        return Some(Key::Vk(b[0].to_ascii_uppercase() as u16));
    }
    if let Some(n) = word.strip_prefix("num ").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n <= 9) {
        return Some(Key::Vk(0x60 + n));
    }
    if let Some(n) = word.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(Key::Vk(0x6F + n));
    }
    word.strip_prefix("vk ").and_then(|h| u16::from_str_radix(h.trim_start_matches("0x"), 16).ok()).map(Key::Vk)
}

fn chord_name(chord: &[Key]) -> String {
    let mut parts: Vec<String> =
        MODIFIERS.iter().filter(|(k, _)| chord.contains(k)).map(|(_, n)| n.to_string()).collect();
    parts.extend(chord.iter().filter(|k| matches!(k, Key::Vk(_))).map(|k| key_name(*k)));
    parts.join("+")
}

fn parse_chord(text: &str) -> Option<Vec<Key>> {
    let keys = text.split('+').map(parse_key).collect::<Option<Vec<Key>>>()?;
    let plain = keys.iter().filter(|k| matches!(k, Key::Vk(_))).count();
    (plain == 1).then_some(keys)
}

fn key_word(part: &str) -> String {
    match part {
        "page up" => "Pg Up".into(),
        "page down" => "Pg Down".into(),
        other => {
            let mut c = other.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

pub fn key_label(chord: &str) -> String {
    let words: Vec<String> = chord.split('+').map(key_word).collect();
    format!("[{}]", words.join("+"))
}

pub fn binding(action: Action) -> String {
    chord_name(&SLOTS.lock().unwrap().chords[index(action)])
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rebound {
    Set { action: Action, chord: String, swapped: Option<Action> },
    Cancelled(Action),
}

struct Slots {
    pending: Option<Action>,
    wrong: bool,
    route: bool,
    alias: bool,
    galaxy: bool,
    tour: bool,
    pressed: Vec<Key>,
    chords: [Vec<Key>; BINDINGS.len()],
    capture: Option<Action>,
    rebound: Option<Rebound>,
    camera: bool,
    game: Vec<(Vec<Key>, Camera)>,
}

impl Slots {
    const fn new() -> Slots {
        Slots {
            pending: None,
            wrong: false,
            route: false,
            alias: false,
            galaxy: false,
            tour: false,
            pressed: Vec::new(),
            chords: [const { Vec::new() }; BINDINGS.len()],
            capture: None,
            rebound: None,
            camera: false,
            game: Vec::new(),
        }
    }

    fn set_defaults(&mut self) {
        for (i, (text, _)) in BINDINGS.iter().enumerate() {
            self.chords[i] = parse_chord(text).expect("a default binding that does not parse");
        }
    }

    fn assign(&mut self, action: Action, chord: Vec<Key>) -> Option<Action> {
        let i = index(action);
        let same = |c: &Vec<Key>| c.len() == chord.len() && c.iter().all(|k| chord.contains(k));
        let other = (0..self.chords.len()).find(|&j| j != i && same(&self.chords[j]));
        if let Some(j) = other {
            self.chords[j] = std::mem::take(&mut self.chords[i]);
        }
        self.chords[i] = chord;
        other.map(|j| BINDINGS[j].1)
    }
}

static SLOTS: Mutex<Slots> = Mutex::new(Slots::new());
static HOOK: Mutex<isize> = Mutex::new(0);

fn normalise(vk: u16) -> Key {
    let v = VIRTUAL_KEY(vk);
    if v == VK_LSHIFT || v == VK_RSHIFT || v == VK_SHIFT {
        Key::Shift
    } else if v == VK_LCONTROL || v == VK_RCONTROL || v == VK_CONTROL {
        Key::Ctrl
    } else if v == VK_LMENU || v == VK_RMENU || v == VK_MENU {
        Key::Alt
    } else if v == VK_LWIN || v == VK_RWIN {
        Key::Win
    } else {
        Key::Vk(vk)
    }
}

fn still_down(k: Key) -> bool {
    let vk = match k {
        Key::Shift => VK_SHIFT,
        Key::Ctrl => VK_CONTROL,
        Key::Alt => VK_MENU,
        Key::Win => return unsafe { GetAsyncKeyState(VK_LWIN.0 as i32) < 0 || GetAsyncKeyState(VK_RWIN.0 as i32) < 0 },
        Key::Vk(v) => VIRTUAL_KEY(v),
    };
    unsafe { GetAsyncKeyState(vk.0 as i32) < 0 }
}

fn on_key(vk: u16, down: bool) {
    let mut s = SLOTS.lock().unwrap();
    let capturing = s.capture.is_some();
    record(&mut s, normalise(vk), down, still_down);
    if down && !capturing && super::focus::is_foreground() {
        track_camera(&mut s);
    }
}

fn record(s: &mut Slots, key: Key, down: bool, held: fn(Key) -> bool) {
    if !down {
        s.pressed.retain(|k| *k != key);
        return;
    }
    s.pressed.retain(|k| *k == key || held(*k));
    if !s.pressed.contains(&key) {
        s.pressed.push(key);
    }
    if let Some(action) = s.capture {
        if !matches!(key, Key::Vk(_)) {
            return;
        }
        s.capture = None;
        let alone = s.pressed.len() == 1;
        s.rebound = Some(if key == Key::Vk(VK_ESCAPE.0) && alone {
            Rebound::Cancelled(action)
        } else {
            let chord = s.pressed.clone();
            let name = chord_name(&chord);
            let swapped = s.assign(action, chord);
            Rebound::Set { action, chord: name, swapped }
        });
        return;
    }
    let fired = (0..BINDINGS.len()).find(|&i| {
        let c = &s.chords[i];
        !c.is_empty() && c.len() == s.pressed.len() && c.iter().all(|k| s.pressed.contains(k))
    });
    match fired.map(|i| BINDINGS[i].1) {
        Some(Action::MarkWrong) => s.wrong = true,
        Some(Action::NeutronRoute) => s.route = true,
        Some(Action::AliasRouted) => s.alias = true,
        Some(Action::GalaxyCapture) => s.galaxy = true,
        Some(Action::Tour) => s.tour = true,
        Some(a) => s.pending = Some(a),
        None => {}
    }
}

pub const SETTING_PREFIX: &str = "key.";

fn setting_name(action: Action) -> String {
    format!("{SETTING_PREFIX}{}", setting_key(action))
}

pub fn apply_bindings(saved: &HashMap<String, String>) -> Vec<String> {
    let mut s = SLOTS.lock().unwrap();
    s.set_defaults();
    let mut warnings = Vec::new();
    for (_, action) in BINDINGS {
        let name = setting_name(action);
        let Some(value) = saved.get(&name) else { continue };
        match parse_chord(value) {
            Some(chord) => s.chords[index(action)] = chord,
            None => warnings.push(format!(
                "{name} = {value} is not a key this overlay knows; kept {}",
                chord_name(&s.chords[index(action)])
            )),
        }
    }
    warnings
}

pub fn binding_settings() -> Vec<(String, String)> {
    let s = SLOTS.lock().unwrap();
    BINDINGS.iter().enumerate().map(|(i, (_, a))| (setting_name(*a), chord_name(&s.chords[i]))).collect()
}

pub fn legacy_bindings(path: &Path) -> Vec<(String, String)> {
    let Some(saved) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
        return Vec::new();
    };
    BINDINGS
        .iter()
        .filter_map(|(_, a)| saved.get(setting_key(*a)).and_then(|v| v.as_str()).map(|v| (setting_name(*a), v.to_string())))
        .collect()
}

pub fn begin_capture(action: Action) {
    let mut s = SLOTS.lock().unwrap();
    s.capture = Some(action);
    s.rebound = None;
}

pub fn cancel_capture() -> bool {
    SLOTS.lock().unwrap().capture.take().is_some()
}

pub fn capturing() -> Option<Action> {
    SLOTS.lock().unwrap().capture
}

pub fn take_rebound() -> Option<Rebound> {
    SLOTS.lock().unwrap().rebound.take()
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            on_key(info.vkCode as u16, true);
        } else if msg == WM_KEYUP || msg == WM_SYSKEYUP {
            on_key(info.vkCode as u16, false);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub fn register() -> Result<(), String> {
    unsafe {
        let module = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(module.into()), 0)
            .map_err(|e| e.to_string())?;
        *HOOK.lock().unwrap() = hook.0 as isize;
    }
    Ok(())
}

pub fn unregister() {
    let mut h = HOOK.lock().unwrap();
    if *h != 0 {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(*h as *mut _));
        }
        *h = 0;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Camera {
    Toggle,
    Quit,
}

const GAME_CAMERA: [(&str, Camera); 4] = [
    ("PhotoCameraToggle", Camera::Toggle),
    ("PhotoCameraToggle_Buggy", Camera::Toggle),
    ("PhotoCameraToggle_Humanoid", Camera::Toggle),
    ("QuitCamera", Camera::Quit),
];

const GAME_KEYS: [(&str, u16); 35] = [
    ("Space", 0x20),
    ("Backspace", 0x08),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Escape", 0x1B),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("LeftArrow", 0x25),
    ("UpArrow", 0x26),
    ("RightArrow", 0x27),
    ("DownArrow", 0x28),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Numpad_Multiply", 0x6A),
    ("Numpad_Add", 0x6B),
    ("Numpad_Enter", 0x0D),
    ("Numpad_Subtract", 0x6D),
    ("Numpad_Decimal", 0x6E),
    ("Numpad_Divide", 0x6F),
    ("SemiColon", 0xBA),
    ("Equals", 0xBB),
    ("Comma", 0xBC),
    ("Minus", 0xBD),
    ("Period", 0xBE),
    ("Slash", 0xBF),
    ("Grave", 0xC0),
    ("LeftBracket", 0xDB),
    ("BackSlash", 0xDC),
    ("RightBracket", 0xDD),
    ("Apostrophe", 0xDE),
    ("CapsLock", 0x14),
    ("ScrollLock", 0x91),
    ("Pause", 0x13),
];

fn game_key(name: &str) -> Option<Key> {
    let name = name.strip_prefix("Key_")?;
    match name {
        "LeftShift" | "RightShift" => return Some(Key::Shift),
        "LeftControl" | "RightControl" => return Some(Key::Ctrl),
        "LeftAlt" | "RightAlt" => return Some(Key::Alt),
        "LeftWin" | "RightWin" => return Some(Key::Win),
        _ => {}
    }
    if let Some((_, vk)) = GAME_KEYS.iter().find(|(n, _)| *n == name) {
        return Some(Key::Vk(*vk));
    }
    let b = name.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_uppercase() || b[0].is_ascii_digit()) {
        return Some(Key::Vk(b[0] as u16));
    }
    if let Some(n) = name.strip_prefix("Numpad_").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n <= 9) {
        return Some(Key::Vk(0x60 + n));
    }
    name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)).map(|n| Key::Vk(0x6F + n))
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[at..].split('"').next()
}

fn keyboard_key(tag: &str) -> Option<Key> {
    (attr(tag, "Device")? == "Keyboard").then_some(())?;
    game_key(attr(tag, "Key")?)
}

fn game_chords(binds: &str, action: &str) -> Vec<Vec<Key>> {
    let open = format!("<{action}>");
    let Some(start) = binds.find(&open).map(|i| i + open.len()) else { return Vec::new() };
    let Some(len) = binds[start..].find(&format!("</{action}>")) else { return Vec::new() };
    let block = &binds[start..start + len];
    ["Primary", "Secondary"]
        .iter()
        .filter_map(|slot| {
            let at = block.find(&format!("<{slot} "))?;
            let tag_end = block[at..].find('>')? + at;
            let tag = &block[at..tag_end];
            let mut chord = vec![keyboard_key(tag)?];
            if !tag.ends_with('/') {
                let close = block[tag_end..].find(&format!("</{slot}>")).map_or(block.len(), |i| i + tag_end);
                for m in block[tag_end..close].split("<Modifier").skip(1) {
                    chord.push(keyboard_key(m.split('>').next()?)?);
                }
            }
            Some(chord)
        })
        .collect()
}

fn track_camera(s: &mut Slots) {
    let fired = s.game.iter().find(|(c, _)| c.len() == s.pressed.len() && c.iter().all(|k| s.pressed.contains(k)));
    match fired.map(|(_, what)| *what) {
        Some(Camera::Toggle) => s.camera = !s.camera,
        Some(Camera::Quit) => s.camera = false,
        None => {}
    }
}

pub fn load_game_bindings(binds: &str) -> Vec<String> {
    let mut s = SLOTS.lock().unwrap();
    s.game = GAME_CAMERA.iter().flat_map(|(action, what)| game_chords(binds, action).into_iter().map(move |c| (c, *what))).collect();
    s.game.iter().map(|(c, what)| format!("{} -> {}", chord_name(c), if *what == Camera::Toggle { "camera on/off" } else { "leave the camera" })).collect()
}

pub fn in_camera() -> bool {
    SLOTS.lock().unwrap().camera
}

pub fn leave_camera() {
    SLOTS.lock().unwrap().camera = false;
}

pub fn take() -> Option<Action> {
    SLOTS.lock().unwrap().pending.take()
}

pub fn take_wrong() -> bool {
    std::mem::take(&mut SLOTS.lock().unwrap().wrong)
}

pub fn take_route() -> bool {
    std::mem::take(&mut SLOTS.lock().unwrap().route)
}

pub fn take_alias() -> bool {
    std::mem::take(&mut SLOTS.lock().unwrap().alias)
}

pub fn take_galaxy() -> bool {
    std::mem::take(&mut SLOTS.lock().unwrap().galaxy)
}

pub fn take_tour() -> bool {
    std::mem::take(&mut SLOTS.lock().unwrap().tour)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DOWN, VK_F5, VK_LCONTROL, VK_NEXT, VK_PRIOR, VK_TAB, VK_UP};

    fn slots() -> Slots {
        let mut s = Slots::new();
        s.set_defaults();
        s
    }

    fn held(_: Key) -> bool {
        true
    }

    fn press(s: &mut Slots, vk: u16) {
        record(s, normalise(vk), true, held);
    }

    fn release(s: &mut Slots, vk: u16) {
        record(s, normalise(vk), false, held);
    }

    #[test]
    fn a_bare_arrow_moves_and_a_chord_does_not() {
        let mut s = slots();
        press(&mut s, VK_DOWN.0);
        assert_eq!(s.pending.take(), Some(Action::NextRow));
        release(&mut s, VK_DOWN.0);
        press(&mut s, VK_LSHIFT.0);
        press(&mut s, VK_DOWN.0);
        assert_eq!(s.pending, None);
    }

    #[test]
    fn shift_chords_get_their_own_slots() {
        let mut s = slots();
        press(&mut s, VK_RSHIFT.0);
        press(&mut s, b'N' as u16);
        assert!(s.route);
        release(&mut s, b'N' as u16);
        press(&mut s, VK_BACK.0);
        assert!(s.wrong);
        release(&mut s, VK_BACK.0);
        press(&mut s, b'A' as u16);
        assert!(s.alias);
        release(&mut s, b'A' as u16);
        press(&mut s, b'S' as u16);
        assert!(s.galaxy);
        release(&mut s, b'S' as u16);
        press(&mut s, b'T' as u16);
        assert!(s.tour);
        assert_eq!(s.pending, None);
    }

    #[test]
    fn a_letter_alone_or_with_another_key_held_fires_nothing() {
        let mut s = slots();
        press(&mut s, b'N' as u16);
        assert!(!s.route);
        release(&mut s, b'N' as u16);
        press(&mut s, b'W' as u16);
        press(&mut s, VK_UP.0);
        assert_eq!(s.pending, None);
    }

    #[test]
    fn key_repeat_fires_again_and_last_press_wins() {
        let mut s = slots();
        press(&mut s, VK_NEXT.0);
        press(&mut s, VK_NEXT.0);
        assert_eq!(s.pending, Some(Action::NextTable));
        release(&mut s, VK_NEXT.0);
        press(&mut s, VK_PRIOR.0);
        assert_eq!(s.pending, Some(Action::PrevTable));
    }

    #[test]
    fn a_captured_key_rebinds_and_fires_nothing() {
        let mut s = slots();
        s.capture = Some(Action::NextRow);
        press(&mut s, VK_LSHIFT.0);
        press(&mut s, VK_F5.0);
        assert_eq!(s.pending, None);
        assert_eq!(s.rebound, Some(Rebound::Set { action: Action::NextRow, chord: "shift+f5".into(), swapped: None }));
        release(&mut s, VK_F5.0);
        release(&mut s, VK_LSHIFT.0);
        press(&mut s, VK_DOWN.0);
        assert_eq!(s.pending, None);
        release(&mut s, VK_DOWN.0);
        press(&mut s, VK_LSHIFT.0);
        press(&mut s, VK_F5.0);
        assert_eq!(s.pending, Some(Action::NextRow));
    }

    #[test]
    fn a_taken_key_swaps_with_its_owner() {
        let mut s = slots();
        s.capture = Some(Action::NextRow);
        press(&mut s, VK_UP.0);
        assert_eq!(
            s.rebound,
            Some(Rebound::Set { action: Action::NextRow, chord: "up".into(), swapped: Some(Action::PrevRow) })
        );
        assert_eq!(chord_name(&s.chords[index(Action::PrevRow)]), "down");
    }

    #[test]
    fn escape_alone_cancels_and_keeps_the_binding() {
        let mut s = slots();
        s.capture = Some(Action::NextTable);
        press(&mut s, VK_ESCAPE.0);
        assert_eq!(s.rebound, Some(Rebound::Cancelled(Action::NextTable)));
        assert_eq!(chord_name(&s.chords[index(Action::NextTable)]), "page down");
    }

    #[test]
    fn a_saved_binding_is_what_the_hook_matches_after_a_restart() {
        let saved = HashMap::from([("key.alias_routed".to_string(), "shift+ctrl+tab".to_string())]);
        assert!(apply_bindings(&saved).is_empty());
        let mut s = SLOTS.lock().unwrap();
        s.alias = false;
        for vk in [VK_LSHIFT.0, VK_LCONTROL.0, VK_TAB.0] {
            record(&mut s, normalise(vk), true, held);
        }
        assert!(s.alias);
        s.alias = false;
        s.pressed.clear();
        record(&mut s, normalise(VK_LSHIFT.0), true, held);
        record(&mut s, normalise(0x41), true, held);
        assert!(!s.alias);
        s.pressed.clear();
        s.set_defaults();
    }

    #[test]
    fn chords_round_trip_through_their_names() {
        for text in ["page down", "shift+backspace", "ctrl+alt+f12", "num 7", "shift+;", "win+x"] {
            assert_eq!(chord_name(&parse_chord(text).unwrap()), text);
        }
        assert!(parse_chord("shift").is_none());
        assert!(parse_chord("a+b").is_none());
        assert!(parse_chord("hyperspace").is_none());
    }

    const BINDS: &str = r#"<Root>
	<PhotoCameraToggle>
		<Primary Device="Keyboard" Key="Key_Space">
			<Modifier Device="Keyboard" Key="Key_LeftShift" />
		</Primary>
		<Secondary Device="231D0200" Key="Joy_5" />
	</PhotoCameraToggle>
	<PhotoCameraToggle_Buggy>
		<Primary Device="Keyboard" Key="Key_Space">
			<Modifier Device="Keyboard" Key="Key_LeftControl" />
		</Primary>
		<Secondary Device="{NoDevice}" Key="" />
	</PhotoCameraToggle_Buggy>
	<QuitCamera>
		<Primary Device="Keyboard" Key="Key_Backspace" />
		<Secondary Device="{NoDevice}" Key="" />
	</QuitCamera>
</Root>"#;

    #[test]
    fn the_game_camera_keys_come_from_the_binds_file_keyboard_only() {
        assert_eq!(game_chords(BINDS, "PhotoCameraToggle"), vec![vec![Key::Vk(0x20), Key::Shift]]);
        assert_eq!(game_chords(BINDS, "QuitCamera"), vec![vec![Key::Vk(0x08)]]);
        assert!(game_chords(BINDS, "PhotoCameraToggle_Humanoid").is_empty());
        assert_eq!(game_key("Key_Numpad_7"), Some(Key::Vk(0x67)));
        assert_eq!(game_key("Key_F11"), Some(Key::Vk(0x7A)));
        assert_eq!(game_key("Joy_5"), None);
    }

    #[test]
    fn the_camera_toggles_on_its_chord_and_quits_on_its_key() {
        let mut s = slots();
        s.game = GAME_CAMERA.iter().flat_map(|(a, w)| game_chords(BINDS, a).into_iter().map(move |c| (c, *w))).collect();
        let tap = |s: &mut Slots, keys: &[u16]| {
            for &k in keys {
                press(s, k);
            }
            track_camera(s);
            for &k in keys.iter().rev() {
                release(s, k);
            }
        };
        tap(&mut s, &[0x20]);
        assert!(!s.camera);
        tap(&mut s, &[VK_LSHIFT.0, 0x20]);
        assert!(s.camera);
        tap(&mut s, &[VK_LCONTROL.0, 0x20]);
        assert!(!s.camera);
        tap(&mut s, &[VK_LCONTROL.0, 0x20]);
        tap(&mut s, &[VK_BACK.0]);
        assert!(!s.camera);
    }

    #[test]
    fn labels_read_as_keycaps() {
        assert_eq!(key_label("page down"), "[Pg Down]");
        assert_eq!(key_label("shift+backspace"), "[Shift+Backspace]");
        assert_eq!(key_label("shift+n"), "[Shift+N]");
    }
}
