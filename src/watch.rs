use super::*;
use windows_sys::Win32::{Graphics::Dwm::*, System::Threading::*, UI::Input::KeyboardAndMouse::*};

// App Paths is a public inventory of launchable apps. Keep only the exe names.
pub fn installed() -> BTreeSet<String> {
    unsafe {
        use windows_sys::Win32::System::Registry::*;
        let mut names = BTreeSet::new();
        let path = wide(r"Software\Microsoft\Windows\CurrentVersion\App Paths");
        for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            for view in [KEY_WOW64_32KEY, KEY_WOW64_64KEY] {
                let mut key = null_mut();
                if RegOpenKeyExW(
                    root,
                    path.as_ptr(),
                    0,
                    KEY_ENUMERATE_SUB_KEYS | view,
                    &mut key,
                ) != ERROR_SUCCESS
                {
                    continue;
                }
                for index in 0..4096 {
                    let mut buf = [0u16; 512];
                    let mut count = 512;
                    if RegEnumKeyExW(
                        key,
                        index,
                        buf.as_mut_ptr(),
                        &mut count,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    ) != ERROR_SUCCESS
                    {
                        break;
                    }
                    let name = String::from_utf16_lossy(&buf[..count as usize]).to_lowercase();
                    if name.ends_with(".exe") && name != "starisle.exe" {
                        names.insert(name);
                    }
                }
                RegCloseKey(key);
            }
        }
        names
    }
}

pub fn name_for(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc.is_null() {
            return None;
        }
        let mut buf = [0u16; 2048];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(proc);
        if ok == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..n as usize]);
        let name = full.rsplit('\\').next()?.to_lowercase();
        if matches!(
            name.as_str(),
            "shellexperiencehost.exe"
                | "searchhost.exe"
                | "startmenuexperiencehost.exe"
                | "lockapp.exe"
                | "textinputhost.exe"
                | "dwm.exe"
                | "systemsettings.exe"
        ) {
            None
        } else {
            Some(name)
        }
    }
}

pub fn idle(idx: usize) -> bool {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as _,
            dwTime: 0,
        };
        GetLastInputInfo(&mut info) == 0
            || GetTickCount().wrapping_sub(info.dwTime) > [3, 1, 5, 10, 30][idx % 5] * 60000
    }
}
struct Scan {
    covered: HRGN,
    apps: BTreeSet<String>,
}
unsafe extern "system" fn visit(w: HWND, p: LPARAM) -> i32 {
    if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || w == GetShellWindow() {
        return 1;
    }
    let style = GetWindowLongW(w, GWL_EXSTYLE) as u32;
    if style & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) != 0 {
        return 1;
    }
    let mut cloak: u32 = 0;
    DwmGetWindowAttribute(w, DWMWA_CLOAKED as _, &mut cloak as *mut _ as _, 4);
    if cloak != 0 {
        return 1;
    }
    let mut r: RECT = zeroed();
    if DwmGetWindowAttribute(
        w,
        DWMWA_EXTENDED_FRAME_BOUNDS as _,
        &mut r as *mut _ as _,
        16,
    ) != 0
    {
        GetWindowRect(w, &mut r);
    }
    if r.right - r.left < 48 || r.bottom - r.top < 36 {
        return 1;
    }
    let s = &mut *(p as *mut Scan);
    let region = CreateRectRgn(r.left, r.top, r.right, r.bottom);
    let rest = CreateRectRgn(0, 0, 0, 0);
    CombineRgn(rest, region, s.covered, RGN_DIFF);
    let mut visible: RECT = zeroed();
    if GetRgnBox(rest, &mut visible) > 1
        && visible.right - visible.left >= 24
        && visible.bottom - visible.top >= 24
        && !MonitorFromRect(&visible, MONITOR_DEFAULTTONULL).is_null()
    {
        if let Some(name) = name_for(w) {
            s.apps.insert(name);
        }
    }
    CombineRgn(s.covered, s.covered, region, RGN_OR);
    DeleteObject(region);
    DeleteObject(rest);
    1
}
pub fn visible() -> BTreeSet<String> {
    unsafe {
        let mut scan = Scan {
            covered: CreateRectRgn(0, 0, 0, 0),
            apps: BTreeSet::new(),
        };
        EnumWindows(Some(visit), &mut scan as *mut _ as _);
        DeleteObject(scan.covered);
        scan.apps
    }
}
