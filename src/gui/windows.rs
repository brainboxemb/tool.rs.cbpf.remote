//! Small Windows common-file-dialog boundary. No model or worker logic.

use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OPENFILENAMEW,
    OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;

pub(super) fn choose_model(save: bool, current: &str) -> Result<Option<String>, String> {
    let filter: Vec<u16> = "Python source (*.py)\0*.py\0All files (*.*)\0*.*\0\0"
        .encode_utf16().collect();
    let extension: Vec<u16> = "py\0".encode_utf16().collect();
    let mut buffer = vec![0u16; 32768];
    if save {
        let initial: Vec<u16> = current.encode_utf16().collect();
        if initial.len() >= buffer.len() { return Err("Model path is too long".into()); }
        buffer[..initial.len()].copy_from_slice(&initial);
    }
    // SAFETY: OPENFILENAMEW is a C structure of integers, raw pointers and an
    // optional callback. Zero initializes the unused members. All referenced
    // UTF-16 buffers remain allocated until the synchronous API returns.
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = unsafe { GetActiveWindow() };
    dialog.lpstrFilter = filter.as_ptr();
    dialog.nFilterIndex = 1;
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.lpstrDefExt = extension.as_ptr();
    dialog.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY
        | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    // SAFETY: the initialized structure and its writable buffer satisfy the
    // common-dialog API contract; no pointers are retained after return.
    let selected = unsafe {
        if save { GetSaveFileNameW(&mut dialog) } else { GetOpenFileNameW(&mut dialog) }
    };
    if selected == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 { Ok(None) } else { Err(format!("File dialog error: {error:#x}")) };
    }
    let end = buffer.iter().position(|&value| value == 0)
        .ok_or("File dialog returned an unterminated path")?;
    String::from_utf16(&buffer[..end]).map(Some).map_err(|_| "Invalid UTF-16 filename".into())
}
