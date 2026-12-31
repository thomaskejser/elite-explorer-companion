use std::fs;
use std::path::PathBuf;

use super::mtime;

const SHIFT: u16 = 0x10;
const CTRL: u16 = 0x11;
const ALT: u16 = 0x12;
const WIN: u16 = 0x5B;

const KEYS: [(&str, u16); 35] = [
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

fn key_code(name: &str) -> Option<u16> {
    let name = name.strip_prefix("Key_")?;
    match name {
        "LeftShift" | "RightShift" => return Some(SHIFT),
        "LeftControl" | "RightControl" => return Some(CTRL),
        "LeftAlt" | "RightAlt" => return Some(ALT),
        "LeftWin" | "RightWin" => return Some(WIN),
        _ => {}
    }
    if let Some((_, vk)) = KEYS.iter().find(|(n, _)| *n == name) {
        return Some(*vk);
    }
    let b = name.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_uppercase() || b[0].is_ascii_digit()) {
        return Some(b[0] as u16);
    }
    if let Some(n) = name.strip_prefix("Numpad_").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n <= 9) {
        return Some(0x60 + n);
    }
    name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)).map(|n| 0x6F + n)
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[at..].split('"').next()
}

fn keyboard_key(tag: &str) -> Option<u16> {
    (attr(tag, "Device")? == "Keyboard").then_some(())?;
    key_code(attr(tag, "Key")?)
}

pub struct Bindings {
    pub path: PathBuf,
    text: String,
}

impl Bindings {
    pub fn chords(&self, action: &str) -> Vec<Vec<u16>> {
        let binds = &self.text;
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

    #[cfg(test)]
    pub fn sample() -> Bindings {
        Bindings { path: PathBuf::new(), text: tests::BINDS.to_string() }
    }
}

fn find() -> Option<PathBuf> {
    let dir = crate::paths::local_app_data().join("Frontier Developments").join("Elite Dangerous").join("Options").join("Bindings");
    let newest = |paths: Vec<PathBuf>| paths.into_iter().max_by_key(|p| mtime(p));
    let entries: Vec<PathBuf> = fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).collect();
    let named = |ext: &str| entries.iter().filter(|p| p.extension().is_some_and(|e| e == ext)).cloned().collect::<Vec<_>>();
    let preset = fs::read_to_string(newest(named("start"))?).ok()?.lines().map(str::trim).find(|l| !l.is_empty())?.to_string();
    newest(
        named("binds")
            .into_iter()
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{preset}."))))
            .collect(),
    )
}

pub fn read() -> Option<Bindings> {
    let path = find()?;
    let text = fs::read_to_string(&path).unwrap_or_default();
    Some(Bindings { path, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const BINDS: &str = r#"<Root>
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
    fn a_chord_comes_from_the_keyboard_slots_only() {
        let b = Bindings::sample();
        assert_eq!(b.chords("PhotoCameraToggle"), vec![vec![0x20, SHIFT]]);
        assert_eq!(b.chords("QuitCamera"), vec![vec![0x08]]);
        assert!(b.chords("PhotoCameraToggle_Humanoid").is_empty());
        assert_eq!(key_code("Key_Numpad_7"), Some(0x67));
        assert_eq!(key_code("Key_F11"), Some(0x7A));
        assert_eq!(key_code("Joy_5"), None);
    }
}
