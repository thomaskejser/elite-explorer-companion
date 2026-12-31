use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::UI::Controls::{
    EM_GETFIRSTVISIBLELINE, EM_GETSEL, EM_LINEFROMCHAR, EM_LINEINDEX, EM_LINESCROLL, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETSEL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_READONLY, GetScrollInfo, SB_VERT, SCROLLINFO, SIF_ALL, WINDOW_STYLE, WS_EX_CLIENTEDGE, WS_TABSTOP,
    WS_VISIBLE, WS_VSCROLL,
};
use windows::core::w;

use crate::win::main_window::{send, wide};
use crate::win::tabs::shared::page::child;

const LOG_BACKLOG_BYTES: u64 = 512 << 10;
const LOG_MAX_CHARS: usize = 2 << 20;
const LOG_KEEP_CHARS: usize = 1 << 20;

pub struct LogTab {
    pub edit: HWND,
    path: PathBuf,
    offset: u64,
    pending: Vec<u8>,
    chars: usize,
}

impl LogTab {
    pub fn create(parent: HWND, instance: HINSTANCE, path: &Path) -> Result<LogTab, String> {
        let style = WS_VISIBLE | WS_VSCROLL | WS_TABSTOP | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | ES_NOHIDESEL) as u32);
        let edit = child(parent, instance, w!("EDIT"), WS_EX_CLIENTEDGE, style, "")?;
        send(edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        Ok(LogTab { edit, path: path.to_path_buf(), offset: 0, pending: Vec::new(), chars: 0 })
    }

    fn read_new(&mut self) -> Option<String> {
        let mut file = File::open(&self.path).ok()?;
        let len = file.metadata().ok()?.len();
        if len < self.offset {
            self.offset = 0;
            self.pending.clear();
        }
        if len == self.offset {
            return None;
        }
        let first = self.offset == 0 && self.chars == 0;
        let start = if first { len.saturating_sub(LOG_BACKLOG_BYTES) } else { self.offset };
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = Vec::with_capacity((len - start) as usize);
        file.take(len - start).read_to_end(&mut bytes).ok()?;
        self.offset = start + bytes.len() as u64;
        if first && start > 0 {
            let cut = bytes.iter().position(|&b| b == b'\n').map_or(bytes.len(), |i| i + 1);
            bytes.drain(..cut);
        }
        self.pending.extend_from_slice(&bytes);
        let end = self.pending.iter().rposition(|&b| b == b'\n')? + 1;
        let complete: Vec<u8> = self.pending.drain(..end).collect();
        let text = String::from_utf8_lossy(&complete).replace("\r\n", "\n").replace('\n', "\r\n");
        Some(text)
    }

    pub fn poll(&mut self) {
        let Some(text) = self.read_new() else { return };
        let mut info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
        let at_bottom = unsafe { GetScrollInfo(self.edit, SB_VERT, &mut info) }.is_err()
            || info.nPos + info.nPage as i32 >= info.nMax;
        let first_line = send(self.edit, EM_GETFIRSTVISIBLELINE, 0, 0);
        let (mut sel_start, mut sel_end) = (0u32, 0u32);
        send(self.edit, EM_GETSEL, &mut sel_start as *mut u32 as usize, &mut sel_end as *mut u32 as isize);

        let removed = self.trim(text.encode_utf16().count());
        let body = wide(&text);
        send(self.edit, EM_SETSEL, self.chars, self.chars as isize);
        send(self.edit, EM_REPLACESEL, 0, body.as_ptr() as isize);
        self.chars += body.len() - 1;

        if at_bottom {
            return;
        }
        let keep = |p: u32| (p as usize).saturating_sub(removed);
        send(self.edit, EM_SETSEL, keep(sel_start), keep(sel_end) as isize);
        let removed_lines = if removed == 0 { 0 } else { send(self.edit, EM_LINEFROMCHAR, 0, 0) };
        let target = (first_line - removed_lines).max(0);
        let now = send(self.edit, EM_GETFIRSTVISIBLELINE, 0, 0);
        send(self.edit, EM_LINESCROLL, 0, target - now);
    }

    fn trim(&mut self, incoming: usize) -> usize {
        if self.chars + incoming <= LOG_MAX_CHARS {
            return 0;
        }
        let cut_at = (self.chars + incoming).saturating_sub(LOG_KEEP_CHARS).min(self.chars);
        let line = send(self.edit, EM_LINEFROMCHAR, cut_at, 0);
        let next = send(self.edit, EM_LINEINDEX, (line + 1) as usize, 0);
        let cut = if next < 0 { self.chars } else { next as usize };
        let empty = wide("");
        send(self.edit, EM_SETSEL, 0, cut as isize);
        send(self.edit, EM_REPLACESEL, 0, empty.as_ptr() as isize);
        self.chars -= cut;
        cut
    }
}
