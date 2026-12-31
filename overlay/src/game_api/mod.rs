use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

pub mod bindings;
pub mod journal;
pub mod navroute;
pub mod status;

pub fn dir() -> PathBuf {
    crate::paths::saved_games().join("Frontier Developments").join("Elite Dangerous")
}

pub fn parse(line: &str) -> Option<Value> {
    serde_json::from_str(line).ok()
}

pub fn read_lossy(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn str_field<'a>(e: &'a Value, key: &str) -> Option<&'a str> {
    e.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn as_i64(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_u64().map(|u| u as i64))
}

fn read_changed(path: &Path, last: &mut Option<SystemTime>) -> Option<Value> {
    let t = mtime(path)?;
    if last.is_some_and(|l| t <= l) {
        return None;
    }
    let data = read_lossy(path).and_then(|s| parse(&s))?;
    *last = Some(t);
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_once_per_change_and_a_half_written_one_is_tried_again() {
        let path = std::env::temp_dir().join(format!("ed-changed-{}.json", std::process::id()));
        let mut last = None;
        fs::write(&path, r#"{ "Flags":"#).unwrap();
        assert_eq!((read_changed(&path, &mut last), last), (None, None));
        fs::write(&path, r#"{ "Flags":1 }"#).unwrap();
        let (first, again) = (read_changed(&path, &mut last), read_changed(&path, &mut last));
        fs::remove_file(&path).unwrap();
        assert_eq!(first, Some(serde_json::json!({ "Flags": 1 })));
        assert_eq!((again, read_changed(&path, &mut last)), (None, None));
    }
}
