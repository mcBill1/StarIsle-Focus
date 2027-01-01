use super::*;

// A native modal dialog keeps Tab, Return, Esc and password masking in Windows.
pub unsafe fn ask(owner: HWND, title: &str, value: &str, secret: bool) -> Option<String> {
    struct Input {
        value: String,
        secret: bool,
        ok: bool,
    }
    unsafe extern "system" fn proc(w: HWND, m: u32, k: WPARAM, l: LPARAM) -> isize {
        match m {
            WM_INITDIALOG => {
                SetWindowLongPtrW(w, GWLP_USERDATA, l);
                let input = &*(l as *const Input);
                let edit = GetDlgItem(w, 100);
                SendMessageW(edit, 0x00c5, 1024, 0);
                if input.secret {
                    SendMessageW(edit, 0x00cc, 0x25cf, 0);
                }
                SetWindowTextW(edit, wide(&input.value).as_ptr());
                1
            }
            WM_COMMAND if k as u16 == 1 || k as u16 == 2 => {
                if k as u16 == 1 {
                    let input = &mut *(GetWindowLongPtrW(w, GWLP_USERDATA) as *mut Input);
                    let mut buf = [0u16; 1025];
                    let len = GetDlgItemTextW(w, 100, buf.as_mut_ptr(), 1025);
                    input.value = String::from_utf16_lossy(&buf[..len as usize]).trim().into();
                    input.ok = true;
                }
                EndDialog(w, 0);
                1
            }
            _ => 0,
        }
    }
    let mut input = Input {
        value: value.into(),
        secret,
        ok: false,
    };
    let style = WS_POPUP
        | WS_CAPTION
        | WS_SYSMENU
        | DS_MODALFRAME as u32
        | DS_CENTER as u32
        | DS_SETFONT as u32;
    let mut buf = vec![
        style as u16,
        (style >> 16) as u16,
        0,
        0,
        3,
        0,
        0,
        275,
        65,
        0,
        0,
    ];
    buf.extend(wide(title));
    buf.push(10);
    buf.extend(wide("Microsoft YaHei UI"));
    for (x, y, dx, dy, id, cls, label, flags) in [
        (
            10,
            9,
            255,
            16,
            100,
            0x81,
            "",
            WS_BORDER | ES_AUTOHSCROLL as u32,
        ),
        (144, 36, 57, 19, 1, 0x80, "确定", 1),
        (208, 36, 57, 19, 2, 0x80, "取消", 0),
    ] {
        if buf.len() % 2 != 0 {
            buf.push(0)
        }
        let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | flags;
        buf.extend([
            style as u16,
            (style >> 16) as u16,
            0,
            0,
            x,
            y,
            dx,
            dy,
            id,
            0xffff,
            cls,
        ]);
        buf.extend(wide(label));
        buf.push(0);
    }
    DialogBoxIndirectParamW(
        GetModuleHandleW(null_mut()),
        buf.as_ptr().cast(),
        owner,
        Some(proc),
        &mut input as *mut _ as isize,
    );
    input.ok.then_some(input.value)
}
pub unsafe fn note(w: HWND, s: &str) {
    MessageBoxW(w, wide(s).as_ptr(), wide("星屿").as_ptr(), MB_OK);
}
pub unsafe fn confirm(w: HWND, s: &str) -> bool {
    MessageBoxW(
        w,
        wide(s).as_ptr(),
        wide("星屿").as_ptr(),
        MB_YESNO | MB_DEFBUTTON2,
    ) == IDYES
}
