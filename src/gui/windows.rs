//! Small Windows common-file-dialog boundary. No model or worker logic.

use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OPENFILENAMEW,
    OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;

pub(super) fn choose_model(save: bool, current: &str) -> Result<Option<String>, String> {
    let filter = "Python and YAML files\0*.py;*.yml;*.yaml\0Python source (*.py)\0*.py\0YAML (*.yml;*.yaml)\0*.yml;*.yaml\0All files (*.*)\0*.*\0\0";
    let extension = if current.ends_with(".yml") { "yml\0" } else if current.ends_with(".yaml") { "yaml\0" } else { "py\0" };
    choose_file(save, current, filter, extension)
}

pub(super) fn choose_project() -> Result<Option<String>, String> {
    choose_file(false, "", "CBPF project (proj.yml)\0proj.yml\0All files (*.*)\0*.*\0\0", "yml\0")
}

fn choose_file(save: bool, current: &str, filter: &str, extension: &str) -> Result<Option<String>, String> {
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let extension: Vec<u16> = extension.encode_utf16().collect();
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

/// Use the Windows Shell folder picker, without another dialog dependency.
pub(super) fn choose_folder() -> Result<Option<std::path::PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Shell::{BROWSEINFOW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS,
        SHBrowseForFolderW, SHGetPathFromIDListEx};

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) { unsafe { CoUninitialize() } }
    }
    // SAFETY: initialize the current UI thread for the synchronous Shell dialog.
    // Balance both S_OK and S_FALSE; refuse an incompatible apartment.
    let result = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    if result < 0 { return Err(format!("Folder dialog COM error: {result:#x}")); }
    let _apartment = Apartment;
    let title: Vec<u16> = "Select a local folder\0".encode_utf16().collect();
    let mut display = [0u16; 260];
    // SAFETY: this is a C structure. All buffers remain alive during the dialog.
    let mut info: BROWSEINFOW = unsafe { std::mem::zeroed() };
    info.hwndOwner = unsafe { GetActiveWindow() };
    info.pszDisplayName = display.as_mut_ptr();
    info.lpszTitle = title.as_ptr();
    info.ulFlags = BIF_NEWDIALOGSTYLE | BIF_RETURNONLYFSDIRS;
    let selected = unsafe { SHBrowseForFolderW(&info) };
    if selected.is_null() { return Ok(None); }
    let mut path = vec![0u16; 32768];
    // SAFETY: the returned item list belongs to this caller. Release it once
    // after extracting its filesystem path.
    let ok = unsafe {
        let ok = SHGetPathFromIDListEx(selected, path.as_mut_ptr(), path.len() as u32, 0);
        CoTaskMemFree(selected.cast());
        ok
    };
    if ok == 0 { return Err("The selected item is not a filesystem folder".into()); }
    let end = path.iter().position(|&value| value == 0).ok_or("Folder path is unterminated")?;
    Ok(Some(std::path::PathBuf::from(std::ffi::OsString::from_wide(&path[..end]))))
}
