use super::*;
#[derive(Default, Clone)]
pub struct Rule {
    pub max: u64,
    pub daily: u64,
    pub times: u64,
    pub count: u64,
    pub left: u64,
}
impl Rule {
    pub(super) fn consume(&mut self, t: u64) -> bool {
        if self.left == 0 {
            return false;
        }
        self.left = self.left.saturating_sub(t);
        true
    }
    pub fn on(&self) -> bool {
        self.max + self.daily + self.times > 0
    }
    pub fn allowed(&self, used: u64) -> u64 {
        if self.times > 0 && self.count >= self.times {
            return 0;
        }
        let cap = if self.max == 0 { 3600 } else { self.max * 60 };
        if self.daily == 0 {
            cap
        } else {
            cap.min((self.daily * 60).saturating_sub(used))
        }
    }
    pub fn save(&self, db: &Db, n: &str, d: &str) -> bool {
        db.run(&format!(
            "insert or replace into limits values({},{},{},{},{},{})",
            q(n),
            self.max,
            self.daily,
            self.times,
            q(d),
            self.count
        ))
        .is_some()
    }
    pub fn label(&self) -> String {
        let mut v = vec![];
        if self.max > 0 {
            v.push(format!("{}m", self.max))
        }
        if self.daily > 0 {
            v.push(format!("{}m/日", self.daily))
        }
        if self.times > 0 {
            v.push(format!("{}次", self.times))
        }
        if v.is_empty() {
            "设置".into()
        } else {
            v.join(" ")
        }
    }
}
pub unsafe fn configure(w: HWND, a: &mut App, name: String) {
    let Some(item) = a.items.get(&name) else {
        return;
    };
    if item.kind == 3
        || matches!(
            name.as_str(),
            "explorer.exe" | "taskmgr.exe" | "starisle.exe"
        )
    {
        MessageBoxW(
            w,
            wide("系统窗口和不记录的应用无法设置限额。").as_ptr(),
            wide("星屿").as_ptr(),
            MB_OK,
        );
        return;
    }
    let mut r = item.rule.clone();
    let labels = [
        format!(
            "单次上限   {}",
            if r.max == 0 {
                "不限".into()
            } else {
                ui::duration(r.max * 60)
            }
        ),
        format!(
            "每日累计   {}",
            if r.daily == 0 {
                "不限".into()
            } else {
                ui::duration(r.daily * 60)
            }
        ),
        format!(
            "每日使用   {}",
            if r.times == 0 {
                "不限".into()
            } else {
                format!("{} 次", r.times)
            }
        ),
        "关闭全部限制".into(),
    ];
    let Some(i) = menu(w, &labels.iter().map(String::as_str).collect::<Vec<_>>()) else {
        return;
    };
    let values: &[u64] = match i {
        0 => &[0, 1, 2, 5, 10, 15, 20, 30, 60],
        1 => &[0, 5, 10, 15, 30, 45, 60, 90, 120, 180, 240],
        2 => &[0, 1, 2, 3, 5, 8, 10, 15, 20],
        _ => &[],
    };
    if i == 3 {
        r.max = 0;
        r.daily = 0;
        r.times = 0
    } else {
        let opts: Vec<String> = values
            .iter()
            .map(|n| {
                if *n == 0 {
                    "不限".into()
                } else if i == 2 {
                    format!("{n} 次")
                } else {
                    ui::duration(n * 60)
                }
            })
            .collect();
        let Some(j) = menu(w, &opts.iter().map(String::as_str).collect::<Vec<_>>()) else {
            return;
        };
        match i {
            0 => r.max = values[j],
            1 => r.daily = values[j],
            _ => r.times = values[j],
        }
    }
    r.left = 0;
    if r.save(&a.db, &name, &a.day) {
        a.ensure(&name).rule = r
    } else {
        a.failed = true
    }
}

#[derive(Default)]
pub struct Cover {
    pub hwnd: HWND,
    pub target: HWND,
    pub name: String,
    pub cap: u64,
}
impl Cover {
    pub unsafe fn hide(&mut self) {
        if !self.target.is_null() {
            KillTimer(self.hwnd, 1);
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.target = null_mut();
    }
}
pub unsafe fn tick(w: HWND, a: &mut App, fg: HWND, active: Option<String>) {
    if a.locked || a.paused || fg.is_null() {
        a.cover.hide();
        return;
    }
    let Some(n) = active else {
        a.cover.hide();
        return;
    };
    let Some(i) = a.items.get_mut(&n) else {
        a.cover.hide();
        return;
    };
    if !i.rule.on() || i.kind == 3 {
        a.cover.hide();
        return;
    }
    let r = &mut i.rule;
    let cap = r.allowed(i.secs);
    if r.left > 0 {
        if r.daily > 0 && i.secs >= r.daily * 60 {
            r.left = 0
        }
        if r.left > 0 {
            a.cover.hide();
            return;
        }
    }
    let mut rect = zeroed();
    if GetWindowRect(fg, &mut rect) == 0 || IsIconic(fg) != 0 {
        a.cover.hide();
        return;
    }
    let overlay = &mut a.cover;
    if overlay.hwnd.is_null() {
        overlay.hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("StarIsle.Limit").as_ptr(),
            null_mut(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        if overlay.hwnd.is_null() {
            return;
        }
        SetWindowLongPtrW(overlay.hwnd, GWLP_USERDATA, w as isize);
    }
    let changed = overlay.target != fg || overlay.cap != cap || overlay.name != n;
    if overlay.target.is_null() {
        SetTimer(overlay.hwnd, 1, 150, None);
    }
    overlay.target = fg;
    overlay.name = n;
    overlay.cap = cap;
    let mut clipped = rect;
    windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
        fg,
        9,
        &mut clipped as *mut _ as _,
        16,
    );
    let mut old = zeroed();
    if !changed
        && GetWindowRect(overlay.hwnd, &mut old) != 0
        && [old.left, old.right, old.top, old.bottom]
            == [clipped.left, clipped.right, clipped.top, clipped.bottom]
    {
        return;
    }
    SetWindowPos(
        overlay.hwnd,
        HWND_TOPMOST,
        clipped.left,
        clipped.top,
        clipped.right - clipped.left,
        clipped.bottom - clipped.top,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    InvalidateRect(overlay.hwnd, null_mut(), 0);
}
unsafe extern "system" fn procedure(w: HWND, m: u32, k: WPARAM, l: LPARAM) -> LRESULT {
    let parent = GetWindowLongPtrW(w, GWLP_USERDATA) as HWND;
    if parent.is_null() {
        return DefWindowProcW(w, m, k, l);
    }
    let ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut std::cell::RefCell<App>;
    if ptr.is_null() {
        return DefWindowProcW(w, m, k, l);
    }
    let Ok(mut app) = (*ptr).try_borrow_mut() else {
        return DefWindowProcW(w, m, k, l);
    };
    let a = &mut *app;
    if m == WM_TIMER {
        if GetForegroundWindow() != a.cover.target || IsIconic(a.cover.target) != 0 {
            a.cover.hide();
        }
        return 0;
    }
    let mut rc = zeroed();
    GetClientRect(w, &mut rc);
    let width = rc.right;
    let height = rc.bottom;
    let s = (GetDpiForSystem() as f32 / 96.)
        .min(width as f32 / 368.)
        .min(height as f32 / 186.);
    let rect = |x: f32, y: f32, dx: f32, dy: f32| RECT {
        left: width / 2 + (x * s) as i32,
        top: height / 2 + (y * s) as i32,
        right: width / 2 + ((x + dx) * s) as i32,
        bottom: height / 2 + ((y + dy) * s) as i32,
    };
    let leave = rect(-166., 24., 158., 46.);
    let allow = rect(8., 24., 158., 46.);
    match m {
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(w, &mut ps);
            let fill = |r: &RECT, c| {
                let b = CreateSolidBrush(c);
                FillRect(dc, r, b);
                DeleteObject(b);
            };
            fill(&rc, 0x241b14);
            fill(&leave, 0xf5d6a4);
            if a.cover.cap > 0 {
                fill(&allow, 0x48392c)
            }
            SetBkMode(dc, TRANSPARENT as _);
            let draw = |mut r: RECT, s1: &str, size: f32, col| {
                let font = CreateFontW(
                    -(size * s) as i32,
                    0,
                    0,
                    0,
                    500,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    wide("Microsoft YaHei UI").as_ptr(),
                );
                let old = SelectObject(dc, font);
                SetTextColor(dc, col);
                DrawTextW(
                    dc,
                    wide(s1).as_mut_ptr(),
                    -1,
                    &mut r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
                SelectObject(dc, old);
                DeleteObject(font);
            };
            draw(
                rect(-175., -82., 350., 35.),
                if a.cover.cap > 0 {
                    "这次打开，想做什么？"
                } else {
                    "今天的额度已用完"
                },
                21.,
                0xffffff,
            );
            draw(rect(-175., -39., 350., 32.), &a.cover.name, 14., 0xe4c6ab);
            draw(leave, "先离开", 16., 0x241b14);
            draw(
                allow,
                if a.cover.cap > 0 {
                    "申请使用"
                } else {
                    "明天再来"
                },
                16.,
                0xffffff,
            );
            EndPaint(w, &ps);
            0
        }
        WM_LBUTTONUP => {
            let pt = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            let fg = a.cover.target;
            let name = a.cover.name.clone();
            if fg.is_null()
                || GetForegroundWindow() != fg
                || watch::name_for(fg).as_ref() != Some(&name)
            {
                a.cover.hide();
                return 0;
            }
            if PtInRect(&leave, pt) != 0 {
                if a.cover.cap > 0
                    && a.clock
                        .cooldown
                        .is_none_or(|t| t.elapsed().as_secs() >= 300)
                {
                    a.clock.cooldown = Some(Instant::now());
                    a.clock.leaves += 1;
                    a.clock.save(&a.db, &a.day);
                }
                a.cover.hide();
                ShowWindowAsync(fg, SW_MINIMIZE);
            } else if PtInRect(&allow, pt) != 0 && a.cover.cap > 0 {
                let cap = a.cover.cap;
                let mut choices: Vec<u64> = [60, 120, 300, 600, 900, 1800]
                    .into_iter()
                    .filter(|n| *n < cap)
                    .collect();
                choices.push(cap);
                let names: Vec<_> = choices.iter().map(|n| ui::duration(*n)).collect();
                if let Some(i) = menu(w, &names.iter().map(String::as_str).collect::<Vec<_>>()) {
                    let mut rule = a.items[&name].rule.clone();
                    rule.left = choices[i];
                    rule.count += 1;
                    if rule.save(&a.db, &name, &a.day) {
                        a.ensure(&name).rule = rule;
                        a.cover.hide();
                        SetForegroundWindow(fg);
                    } else {
                        a.failed = true;
                    }
                } else {
                    SetForegroundWindow(fg);
                }
            }
            0
        }
        _ => DefWindowProcW(w, m, k, l),
    }
}
pub unsafe fn register() {
    let wc = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hInstance: GetModuleHandleW(null_mut()),
        ..zeroed()
    };

    let name = wide("StarIsle.Limit");
    RegisterClassW(&WNDCLASSW {
        lpszClassName: name.as_ptr(),
        ..wc
    });
}
#[test]
fn caps() {
    let mut r = Rule {
        max: 5,
        daily: 10,
        times: 2,
        ..Default::default()
    };
    assert_eq!(r.allowed(0), 300);
    assert_eq!(r.allowed(565), 35);
    assert_eq!(r.allowed(600), 0);
    r.count = 2;
    assert_eq!(r.allowed(0), 0)
}

#[test]
fn grants_persist_count_but_expire_on_exit() {
    let a = App::load(Db::new(":memory:").unwrap(), null_mut());
    let mut r = Rule {
        max: 5,
        times: 1,
        count: 1,
        left: 3,
        ..Default::default()
    };
    assert!(r.consume(2));
    assert_eq!(r.left, 1);
    assert!(r.save(&a.db, "focus.exe", &a.day));
    assert!(r.consume(2));
    assert!(!r.consume(2));
    let b = App::load(a.db, null_mut());
    let restored = &b.items["focus.exe"].rule;
    assert_eq!(restored.left, 0);
    assert_eq!(restored.allowed(0), 0);
    assert!(restored.save(&b.db, "focus.exe", "2000-01-01"));
    let c = App::load(b.db, null_mut());
    assert_eq!(c.items["focus.exe"].rule.allowed(0), 300);
}
