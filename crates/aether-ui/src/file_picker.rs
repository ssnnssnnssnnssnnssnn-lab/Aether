//! Native multi-file picker for the composer's "Upload a File" action.
//!
//! On Windows this calls `comdlg32!GetOpenFileNameW` directly through FFI
//! (matching the native Explorer-style dialog the official desktop client
//! opens) so no extra crate is required. Elsewhere it is a no-op until a
//! platform picker is wired up.

use std::path::PathBuf;

/// Parse the UTF-16 buffer filled by `GetOpenFileNameW` with
/// `OFN_ALLOWMULTISELECT | OFN_EXPLORER`.
///
/// A single selection is one NUL-terminated full path. Multiple selections
/// are a NUL-terminated directory followed by NUL-terminated file names and a
/// final empty string (double NUL).
pub fn parse_selection_buffer(buf: &[u16]) -> Vec<PathBuf> {
    let Some(first_end) = buf.iter().position(|&c| c == 0) else {
        // No terminator: still accept a single path rather than dropping it.
        if buf.is_empty() {
            return Vec::new();
        }
        return vec![PathBuf::from(String::from_utf16_lossy(buf))];
    };
    if first_end == 0 {
        return Vec::new();
    }
    let first = String::from_utf16_lossy(&buf[..first_end]);
    let rest = &buf[first_end + 1..];
    if rest.is_empty() || rest[0] == 0 {
        // Single selection: the buffer contains the complete path.
        return vec![PathBuf::from(first)];
    }
    let mut out = Vec::new();
    let mut idx = 0usize;
    while idx < rest.len() {
        let end = rest[idx..]
            .iter()
            .position(|&c| c == 0)
            .map(|p| idx + p)
            .unwrap_or(rest.len());
        if end == idx {
            break;
        }
        let name = String::from_utf16_lossy(&rest[idx..end]);
        out.push(PathBuf::from(&first).join(name));
        idx = end + 1;
    }
    out
}

#[cfg(windows)]
mod windows_impl {
    use super::parse_selection_buffer;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::path::PathBuf;
    use std::ptr;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut c_void,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *mut c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    const OFN_HIDEREADONLY: u32 = 0x0000_0004;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_ALLOWMULTISELECT: u32 = 0x0000_0200;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> *mut c_void;
    }

    pub fn pick_files() -> Vec<PathBuf> {
        let filter: Vec<u16> = "All Files\0*.*\0Images\0*.png;*.jpg;*.jpeg;*.gif;*.webp;*.bmp\0Videos\0*.mp4;*.mov;*.webm;*.mkv;*.avi\0Audio\0*.mp3;*.wav;*.ogg;*.flac;*.m4a\0Documents\0*.pdf;*.doc;*.docx;*.txt;*.md;*.csv;*.xls;*.xlsx\0\0"
            .encode_utf16()
            .collect();
        let title: Vec<u16> = "Upload a File\0".encode_utf16().collect();
        let mut buffer = vec![0u16; 32_768];
        let mut ofn = OpenFileNameW {
            l_struct_size: size_of::<OpenFileNameW>() as u32,
            hwnd_owner: unsafe { GetActiveWindow() },
            h_instance: ptr::null_mut(),
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: buffer.as_mut_ptr(),
            n_max_file: buffer.len() as u32,
            lpstr_file_title: ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: ptr::null(),
            lpstr_title: title.as_ptr(),
            flags: OFN_EXPLORER
                | OFN_FILEMUSTEXIST
                | OFN_PATHMUSTEXIST
                | OFN_NOCHANGEDIR
                | OFN_HIDEREADONLY
                | OFN_ALLOWMULTISELECT,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: ptr::null(),
            l_cust_data: 0,
            lpfn_hook: ptr::null_mut(),
            lp_template_name: ptr::null(),
            pv_reserved: ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        let ok = unsafe { GetOpenFileNameW(&mut ofn) };
        if ok == 0 {
            return Vec::new();
        }
        parse_selection_buffer(&buffer)
    }
}

/// Open the system multi-select file dialog and return the selected paths.
/// Cancel/close yields an empty list.
pub fn pick_files() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        windows_impl::pick_files()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn parses_single_selection() {
        let mut buf = wide("C:\\Users\\me\\report.pdf");
        buf.extend([0, 0]);
        assert_eq!(
            parse_selection_buffer(&buf),
            vec![PathBuf::from("C:\\Users\\me\\report.pdf")]
        );
    }

    #[test]
    fn parses_explorer_multi_selection() {
        // Explorer format: directory\0file1\0file2\0\0
        let mut buf = wide("C:\\Users\\me\\Pictures");
        buf.push(0);
        buf.extend(wide("cat.png"));
        buf.push(0);
        buf.extend(wide("dog photo.jpg"));
        buf.push(0);
        buf.push(0);
        assert_eq!(
            parse_selection_buffer(&buf),
            vec![
                PathBuf::from("C:\\Users\\me\\Pictures").join("cat.png"),
                PathBuf::from("C:\\Users\\me\\Pictures").join("dog photo.jpg"),
            ]
        );
    }

    #[test]
    fn parses_empty_buffer_as_cancel() {
        assert!(parse_selection_buffer(&[]).is_empty());
        assert!(parse_selection_buffer(&[0, 0, 0]).is_empty());
    }
}
