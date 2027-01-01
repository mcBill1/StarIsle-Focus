#![windows_subsystem = "windows"]
mod ai;
mod browser;
mod focus;
mod limits;
mod privacy;
mod prompt;
mod report;
use privacy::{Gate, Mode};
mod db;
mod ui;
mod watch;
use db::{q, Db};
use std::{
    collections::{BTreeMap, BTreeSet},
    mem::{size_of, zeroed},
    ptr::null_mut,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::*, RemoteDesktop::*, SystemInformation::*},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn date() -> (String, usize) {
    let t = unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        t
    };
    (
        format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
        t.wHour as usize,
    )
}
const CAT: [&str; 7] = [
    "未分类",
    "效率与学习",
    "社交通讯",
    "娱乐",
    "游戏",
    "生活",
    "工具",
];
const KIND: [&str; 4] = ["中性", "有益", "分心", "不记录"];
fn category(name: &str) -> usize {
    match name.trim_end_matches(".exe") {
        "code" | "devenv" | "excel" | "winword" | "powerpnt" | "notion" | "obsidian" | "codex" => 1,
        "wechat" | "weixin" | "qq" | "telegram" | "discord" => 2,
        "spotify" | "bilibili" | "cloudmusic" | "douyin" => 3,
        "steam" | "epicgameslauncher" => 4,
        "explorer" | "windowsterminal" | "notepad" | "taskmgr" => 6,
        _ => 0,
    }
}
#[derive(Default)]
struct Item {
    rule: limits::Rule,
    cat: usize,
    kind: usize,
    secs: u64,
}
struct App {
    key: Option<usize>,
    hover: Option<usize>,
    scene: Option<ui::Scene>,
    idle_idx: usize,
    sky: usize,
    start: usize,
    job: Option<(bool, ai::Task)>,
    categories: Vec<String>,
    report: report::Report,
    clock: focus::Clock,
    gate: Gate,
    cover: limits::Cover,
    redraw: Instant,
    db: Db,
    day: String,
    hour: usize,
    bars: [u64; 24],
    items: BTreeMap<String, Item>,
    pending: BTreeMap<String, u64>,
    paused: bool,
    locked: bool,
    last: Instant,
    failed: bool,
    theme: usize,
    color: usize,
    page: usize,
    offset: usize,
    hits: Vec<(RECT, Action)>,
    icon: HICON,
    restore: u32,
}
#[derive(Clone)]
enum Action {
    Option(usize),
    Browser(usize),
    Ai(usize),
    Report(usize),
    Focus(usize),
    Rule(String),
    Password,
    Lock,
    LockPC,
    Submit,
    Cancel,
    Scan,
    Page(usize),
    Pause,
    Next(i32),
    Category(String),
    Kind(String),
    Theme(usize),
    Color(usize),
    Add,
    Clear,
    Quit,
    Show,
}
impl App {
    fn load(db: Db, icon: HICON) -> Self {
        let (day, hour) = date();
        db.run("CREATE TABLE IF NOT EXISTS rules(domain TEXT,path TEXT,mode TEXT,PRIMARY KEY(domain,path))");
        db.run("CREATE TABLE IF NOT EXISTS sites(day TEXT,h INTEGER,domain TEXT,sec INTEGER,PRIMARY KEY(day,h,domain));");
        let mut categories = CAT.map(String::from).to_vec();
        categories.extend(db.get("custom").lines().map(String::from));
        let clock = focus::Clock::new(&db, &day);
        report::prune(&db, &day);
        db.run("CREATE TABLE IF NOT EXISTS limits(name TEXT PRIMARY KEY,once_max INTEGER,daily INTEGER,times INTEGER,day TEXT,cnt INTEGER)");
        let mut a = Self {
            key: None,
            hover: None,
            scene: None,
            job: None,
            clock,
            categories,
            report: Default::default(),
            gate: Gate::load(&db),
            cover: limits::Cover::default(),
            redraw: Instant::now(),
            paused: db.read("pause") > 0,
            locked: false,
            last: Instant::now(),
            theme: db.read("theme") % 3,
            color: db.read("color") % 7,
            sky: db.read("sky") % 3,
            idle_idx: db.read("idle") % 5,
            start: db.read("start") % 7,
            page: db.read("start") % 7,
            db,
            day,
            hour,
            bars: [0; 24],
            items: BTreeMap::new(),
            pending: BTreeMap::new(),
            failed: false,

            offset: 0,
            hits: vec![],
            icon,
            restore: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
        };
        for r in
            a.db.run("select name,category,kind from apps")
                .unwrap_or_default()
        {
            a.items.insert(
                r[0].clone(),
                Item {
                    cat: r[1]
                        .parse::<usize>()
                        .unwrap_or(0)
                        .min(a.categories.len() - 1),
                    kind: r[2].parse::<usize>().unwrap_or(0) % 4,
                    secs: 0,
                    rule: Default::default(),
                },
            );
        }
        for r in a.db.run("select * from limits").unwrap_or_default() {
            let count = if r[4] == a.day {
                r[5].parse().unwrap_or(0)
            } else {
                0
            };
            a.ensure(&r[0]).rule = limits::Rule {
                max: r[1].parse().unwrap_or(0),
                daily: r[2].parse().unwrap_or(0),
                times: r[3].parse().unwrap_or(0),
                count,
                left: 0,
            };
        }
        for r in
            a.db.run(&format!(
                "select h,name,sec from usage where day={}",
                q(&a.day)
            ))
            .unwrap_or_default()
        {
            let t = r[2].parse().unwrap_or(0);
            if r[1].is_empty() {
                a.bars[r[0].parse::<usize>().unwrap_or(0) % 24] = t
            } else {
                a.ensure(&r[1]).secs += t
            }
        }
        a
    }
    fn ensure(&mut self, n: &str) -> &mut Item {
        self.items.entry(n.into()).or_insert_with(|| Item {
            cat: category(n),
            ..Default::default()
        })
    }
    fn save(&mut self, n: &str) {
        let i = &self.items[n];
        self.failed = self
            .db
            .run(&format!(
                "INSERT OR REPLACE INTO apps VALUES({},{},{})",
                q(n),
                i.cat,
                i.kind
            ))
            .is_none()
    }
    fn flush(&mut self) {
        if self.clock.today != self.clock.last_saved && !self.clock.save(&self.db, &self.day) {
            self.failed = true;
        }
        if self.pending.is_empty() {
            return;
        }
        let mut s = String::from("BEGIN;");
        for (name, t) in &self.pending {
            let d = q(&self.day);
            let h = self.hour;
            let n = q(name);
            s+=&format!("INSERT OR IGNORE INTO usage VALUES({d},{h},{n},0);UPDATE usage SET sec=sec+{t} WHERE day={d} AND h={h} AND name={n};");
        }
        s += "COMMIT;";
        self.failed = self.db.run(&s).is_none();
        if !self.failed {
            self.pending.clear()
        }
    }
    fn record(&mut self, apps: BTreeSet<String>, t: u64) {
        let mut counted = false;
        for n in apps {
            if !self.items.contains_key(&n) {
                self.ensure(&n);
                self.save(&n)
            }
            let i = self.items.get_mut(&n).unwrap();
            if i.kind == 3 {
                continue;
            }
            i.secs += t;
            *self.pending.entry(n).or_default() += t;
            counted = true;
        }
        if counted {
            self.bars[self.hour] += t;
            *self.pending.entry(String::new()).or_default() += t;
        }
        if self.pending.get("").copied().unwrap_or(0) >= 20 {
            self.flush()
        }
    }
    unsafe fn tick(&mut self, w: HWND) {
        let (d, h) = date();
        if self.day != d || self.hour != h {
            self.flush();
            if !self.pending.is_empty() {
                return;
            }
            if self.day != d {
                self.clock.today = 0;
                self.clock.last_saved = 0;
                self.clock.leaves = 0;
                self.day = d;
                report::prune(&self.db, &self.day);
                self.bars = [0; 24];
                for i in self.items.values_mut() {
                    i.secs = 0;
                    i.rule.count = 0;
                    i.rule.left = 0;
                }
            }
            self.hour = h
        }
        let t = self.last.elapsed().as_secs();
        if t == 0 {
            return;
        }
        self.last += std::time::Duration::from_secs(t);
        if self.paused || self.locked || t > 5 || watch::idle(self.idle_idx) {
            self.flush();
            if self.paused || self.locked {
                self.cover.hide()
            }
            return;
        }
        if self.clock.tick(t) {
            self.clock.refresh();
            if self.page == 3 || self.page == 4 {
                InvalidateRect(w, null_mut(), 0);
            }
        }
        if self.clock.today.saturating_sub(self.clock.last_saved) >= 30 {
            self.flush()
        }
        let mut visible = watch::visible();
        if self.items.values().any(|i| i.rule.on()) || !self.cover.target.is_null() {
            let fg = GetForegroundWindow();
            let active = watch::name_for(fg);
            visible.retain(|name| {
                let Some(i) = self.items.get_mut(name) else {
                    return true;
                };
                if !i.rule.on() {
                    return true;
                }
                active.as_ref() == Some(name) && i.rule.consume(t)
            });
            self.record(visible, t);
            limits::tick(w, self, fg, active);
        } else {
            self.record(visible, t)
        }
    }
}
unsafe fn tray(w: HWND, a: &App, op: u32) -> bool {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = size_of::<NOTIFYICONDATAW>() as _;
    d.hWnd = w;
    d.uID = 1;
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_APP + 2;
    d.hIcon = a.icon;
    let s = wide(if a.paused {
        "星屿 · 已暂停"
    } else {
        "星屿 · 记录中"
    });
    d.szTip[..s.len()].copy_from_slice(&s);
    Shell_NotifyIconW(op, &d) != 0
}
unsafe fn menu(w: HWND, names: &[&str]) -> Option<usize> {
    let m = CreatePopupMenu();
    for (i, n) in names.iter().enumerate() {
        AppendMenuW(m, MF_STRING, i + 1, wide(n).as_ptr());
    }
    let mut p = zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(w);
    let id = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        p.x,
        p.y,
        0,
        w,
        null_mut(),
    );
    DestroyMenu(m);
    (id as usize).checked_sub(1)
}
unsafe fn show(w: HWND) {
    ShowWindow(w, SW_RESTORE);
    SetForegroundWindow(w);
}
unsafe fn act(w: HWND, a: &mut App, action: Action) {
    if a.gate.mode != Mode::Open
        && !matches!(
            action,
            Action::Show | Action::Submit | Action::Cancel | Action::LockPC | Action::Quit
        )
    {
        show(w);
        return;
    }
    a.hits.clear();
    a.key = None;
    a.hover = None;
    InvalidateRect(w, null_mut(), 0);
    match action {
        Action::Option(i) => {
            let (name, labels, selected): (&str, &[&str], &mut usize) = match i {
                0 => ("start", &ui::PAGES, &mut a.start),
                1 => ("idle", &ui::IDLE, &mut a.idle_idx),
                _ => ("sky", &ui::SKY, &mut a.sky),
            };
            if let Some(v) = menu(w, labels) {
                *selected = v;
                a.failed = !a.db.set(name, v);
            }
        }
        Action::Browser(i) => browser::action(w, a, i),
        Action::Ai(i) => ai::start(w, a, i),
        Action::Report(k) => report::action(w, a, k),
        Action::Focus(k) => focus::action(w, a, k),
        Action::LockPC => {
            if windows_sys::Win32::System::Shutdown::LockWorkStation() == 0 {
                MessageBoxW(
                    w,
                    wide("请使用 Win + L 锁定电脑").as_ptr(),
                    wide("星屿").as_ptr(),
                    MB_OK,
                );
            }
        }
        Action::Rule(n) => limits::configure(w, a, n),
        Action::Password => a.gate.begin(
            w,
            if a.gate.enabled() {
                Mode::Remove
            } else {
                Mode::New
            },
        ),
        Action::Lock => a.gate.relock(w),
        Action::Submit => a.gate.submit(w, &a.db),
        Action::Cancel => {
            if a.gate.mode != Mode::Locked {
                a.gate.begin(w, Mode::Open)
            }
        }
        Action::Quit => {
            PostMessageW(w, WM_APP + 3, 0, 0);
        }
        Action::Show => show(w),
        Action::Page(i) => {
            if i == 5 {
                a.flush()
            }
            a.page = i;
            a.offset = 0
        }
        Action::Next(i) => a.offset = a.offset.saturating_add_signed(i as isize),
        Action::Pause => {
            a.flush();
            a.paused = !a.paused;
            if a.paused && a.clock.running {
                focus::action(w, a, 4);
            }
            if a.paused {
                a.cover.hide()
            }
            a.last = Instant::now();
            a.failed = !a.db.set("pause", a.paused as _);
            tray(w, a, NIM_MODIFY);
        }
        Action::Category(n) => {
            let mut names = a.categories.iter().map(String::as_str).collect::<Vec<_>>();
            names.push("＋ 新建分类");
            if let Some(v) = menu(w, &names) {
                if v == a.categories.len() {
                    let Some(name) = prompt::ask(w, "新分类（最多 12 个字符）", "", false)
                    else {
                        return;
                    };
                    if name.is_empty()
                        || name.chars().count() > 12
                        || a.categories.contains(&name)
                        || name.contains(['\n', '\r'])
                    {
                        prompt::note(w, "分类名称无效或重复");
                        return;
                    }
                    a.categories.push(name);
                    a.db.put("custom", &a.categories[7..].join("\n"));
                }
                a.ensure(&n).cat = v;
                a.save(&n)
            }
        }
        Action::Kind(n) => {
            if let Some(v) = menu(w, &KIND) {
                a.ensure(&n).kind = v;
                if v == 3 {
                    a.ensure(&n).rule = Default::default();
                    a.db.run(&format!("delete from limits where name={}", q(&n)));
                }
                a.save(&n)
            }
        }
        Action::Theme(v) => {
            a.theme = v;
            a.failed = !a.db.set("theme", v)
        }
        Action::Color(i) => {
            a.color = i;
            a.failed = !a.db.set("color", i)
        }
        Action::Scan => {
            let mut n = 0;
            for name in watch::installed() {
                if !a.items.contains_key(&name) {
                    a.ensure(&name);
                    a.save(&name);
                    n += 1
                }
            }
            a.offset = 0;
            MessageBoxW(
                w,
                wide(&format!("新增 {n} 个已注册应用")).as_ptr(),
                wide("星屿").as_ptr(),
                MB_OK,
            );
        }
        Action::Add => {
            use windows_sys::Win32::UI::Controls::Dialogs::*;
            let mut f: OPENFILENAMEW = zeroed();
            let mut path = [0u16; 2048];
            f.lStructSize = size_of::<OPENFILENAMEW>() as _;
            f.hwndOwner = w;
            let filter = wide("应用程序\0*.exe\0");
            f.lpstrFilter = filter.as_ptr();
            f.lpstrFile = path.as_mut_ptr();
            f.nMaxFile = 2048;
            f.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;
            if GetOpenFileNameW(&mut f) != 0 {
                let s = String::from_utf16_lossy(
                    &path[..path.iter().position(|c| *c == 0).unwrap_or(2048)],
                );
                let n = s.rsplit('\\').next().unwrap_or("").to_lowercase();
                a.ensure(&n);
                a.save(&n);
                a.offset = a.items.keys().position(|x| x == &n).unwrap_or(0) / 8 * 8;
            }
        }
        Action::Clear => {
            if MessageBoxW(
                w,
                wide("永久删除全部使用时长？分类与隐私设置将保留。").as_ptr(),
                wide("星屿").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            ) == IDYES
            {
                a.failed =
                    a.db.run("BEGIN;DELETE FROM usage;DELETE FROM sites;DELETE FROM tasks;COMMIT;")
                        .is_none();
                if !a.failed {
                    a.pending.clear();
                    a.bars = [0; 24];
                    for i in a.items.values_mut() {
                        i.secs = 0;
                    }
                }
            }
        }
    }
    InvalidateRect(w, null_mut(), 0);
}

unsafe extern "system" fn wnd(w: HWND, m: u32, k: WPARAM, l: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *mut std::cell::RefCell<App>;
    if ptr.is_null() {
        return DefWindowProcW(w, m, k, l);
    }
    let Ok(mut app) = (*ptr).try_borrow_mut() else {
        return DefWindowProcW(w, m, k, l);
    };
    let a = &mut *app;
    match m {
        WM_TIMER => {
            let empty = a.bars.iter().all(|b| *b == 0);
            let count = a.items.len();
            let hour = a.hour;
            a.tick(w);
            ai::poll(w, a);
            let changed =
                empty != a.bars.iter().all(|b| *b == 0) || count != a.items.len() || hour != a.hour;
            if a.gate.mode == Mode::Open
                && IsWindowVisible(w) != 0
                && IsIconic(w) == 0
                && (changed || a.redraw.elapsed().as_secs() >= 60)
            {
                a.redraw = Instant::now();
                InvalidateRect(w, null_mut(), 0);
            }
        }
        WM_PAINT => ui::paint(w, a),
        WM_SETFOCUS => a.gate.focus(),
        WM_SIZE if k == SIZE_MINIMIZED as usize => {
            a.scene = None;
            a.hits.clear();
            a.key = None;
            a.hover = None;
            a.gate.relock(w);
        }
        WM_SIZE | WM_SHOWWINDOW | WM_SETTINGCHANGE => {
            InvalidateRect(w, null_mut(), 1);
        }
        msg if msg == WM_APP + 4 => act(w, a, Action::Submit),
        msg if msg == WM_APP + 5 => act(w, a, Action::Cancel),
        WM_ERASEBKGND => return 1,
        WM_WTSSESSION_CHANGE => {
            if k == 7 || k == 8 {
                a.locked = k == 7;
                if a.locked {
                    a.hits.clear();
                    a.key = None;
                    a.hover = None;
                    a.gate.relock(w);
                    a.cover.hide()
                }
                a.flush();
                a.last = Instant::now()
            }
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
            if a.hover.take().is_some() {
                InvalidateRect(w, null_mut(), 0);
            }
        }
        WM_MOUSEMOVE => {
            let pt = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            let hit = a.hits.iter().position(|(r, _)| PtInRect(r, pt) != 0);
            if hit.is_some() {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            }
            if hit != a.hover {
                if a.hover.is_none() {
                    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                        dwFlags: TME_LEAVE,
                        hwndTrack: w,
                        dwHoverTime: 0,
                    });
                }
                a.hover = hit;
                InvalidateRect(w, null_mut(), 0);
            }
        }
        WM_KEYDOWN if k == 9 && !a.hits.is_empty() => {
            let len = a.hits.len();
            let rev = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(16) < 0;
            a.key = Some(if rev {
                (a.key.unwrap_or(0) + len - 1) % len
            } else {
                (a.key.unwrap_or(len - 1) + 1) % len
            });
            InvalidateRect(w, null_mut(), 0);
        }
        WM_KEYDOWN if k == 13 || k == 32 => {
            if l & (1 << 30) == 0 {
                if let Some((_, action)) = a.key.and_then(|i| a.hits.get(i)).cloned() {
                    act(w, a, action)
                }
            }
        }
        WM_LBUTTONUP => {
            let x = l as i16 as i32;
            let y = (l >> 16) as i16 as i32;
            if let Some((_, cmd)) = a
                .hits
                .iter()
                .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                .cloned()
            {
                act(w, a, cmd)
            }
        }
        WM_CLOSE => {
            a.scene = None;
            a.hits.clear();
            a.key = None;
            a.hover = None;
            a.gate.relock(w);
            a.flush();
            if tray(w, a, NIM_MODIFY) {
                ShowWindow(w, SW_HIDE);
            } else {
                PostMessageW(w, WM_APP + 3, 0, 0);
            }
        }
        WM_ENDSESSION => a.flush(),
        msg if msg == a.restore => {
            tray(w, a, NIM_ADD);
        }
        msg if msg == WM_APP + 2 => match l as u32 {
            WM_LBUTTONUP => show(w),
            WM_RBUTTONUP => {
                if let Some(i) = menu(
                    w,
                    &[
                        "打开星屿",
                        if a.paused {
                            "继续记录"
                        } else {
                            "暂停记录"
                        },
                        "锁定电脑",
                        "退出星屿",
                        if a.clock.running {
                            "暂停专注"
                        } else {
                            "开始专注"
                        },
                    ],
                ) {
                    act(
                        w,
                        a,
                        [
                            Action::Show,
                            Action::Pause,
                            Action::LockPC,
                            Action::Quit,
                            Action::Focus(4),
                        ][i]
                            .clone(),
                    )
                }
            }
            _ => (),
        },
        msg if msg == WM_APP + 3 => {
            a.flush();
            a.gate.clear();
            if !a.cover.hwnd.is_null() {
                DestroyWindow(a.cover.hwnd);
            }
            tray(w, a, NIM_DELETE);
            WTSUnRegisterSessionNotification(w);
            SetWindowLongPtrW(w, GWLP_USERDATA, 0);
            DestroyWindow(w);
            PostQuitMessage(0);
        }
        _ => {
            drop(app);
            return DefWindowProcW(w, m, k, l);
        }
    }
    0
}
fn data_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("StarIsle")
}
unsafe fn pick_file(w: HWND, filter: &str, save: bool) -> Option<String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut f: OPENFILENAMEW = zeroed();
    let mut path = [0u16; 2048];
    let filter = wide(filter);
    f.lStructSize = size_of::<OPENFILENAMEW>() as _;
    f.hwndOwner = w;
    f.lpstrFilter = filter.as_ptr();
    f.lpstrFile = path.as_mut_ptr();
    f.nMaxFile = 2048;
    f.Flags = OFN_NOCHANGEDIR
        | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST
        };
    let ok = if save {
        GetSaveFileNameW(&mut f)
    } else {
        GetOpenFileNameW(&mut f)
    };
    (ok != 0).then(|| {
        String::from_utf16_lossy(&path[..path.iter().position(|x| *x == 0).unwrap_or(2048)])
    })
}
fn main() {
    if browser::native() {
        return;
    }
    unsafe {
        SetProcessDPIAware();
        let class = wide("StarIsle.Focus.App");
        let old = FindWindowW(class.as_ptr(), null_mut());
        if !old.is_null() {
            show(old);
            return;
        }
        let path = data_dir();
        let _ = std::fs::create_dir_all(&path);
        let Some(db) = Db::new(&path.join("local.db").to_string_lossy()) else {
            MessageBoxW(
                null_mut(),
                wide("无法打开本地数据库").as_ptr(),
                wide("星屿").as_ptr(),
                MB_ICONERROR,
            );
            return;
        };
        let inst = GetModuleHandleW(null_mut());
        let icon = ui::make_icon();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd),
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hInstance: inst,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        limits::register();
        let mut work: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as _, 0);
        let scale = (GetDpiForSystem() as f32 / 96.)
            .min((work.right - work.left) as f32 / 960.)
            .min((work.bottom - work.top) as f32 / 720.);
        let width = (940. * scale) as i32;
        let height = (690. * scale) as i32;
        let mut a = std::cell::RefCell::new(App::load(db, icon));
        let w = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("星屿  ·  StarIsle").as_ptr(),
            WS_CLIPCHILDREN | WS_OVERLAPPEDWINDOW & !WS_MAXIMIZEBOX & !WS_THICKFRAME,
            (work.right + work.left - width) / 2,
            (work.bottom + work.top - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        if w.is_null() {
            return;
        }
        SetWindowLongPtrW(w, GWLP_USERDATA, &mut a as *mut _ as isize);
        WTSRegisterSessionNotification(w, 0);
        a.get_mut().gate.init(w);
        SetTimer(w, 1, 2000, None);
        if !tray(w, &a.borrow(), NIM_ADD) || !std::env::args().any(|v| v == "--tray") {
            show(w)
        }
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN && a.borrow().gate.edits.contains(&msg.hwnd) {
                match msg.wParam {
                    13 | 27 => {
                        SendMessageW(
                            w,
                            if msg.wParam == 13 {
                                WM_APP + 4
                            } else {
                                WM_APP + 5
                            },
                            0,
                            0,
                        );
                        continue;
                    }
                    9 => {
                        let edits = &a.borrow().gate.edits;
                        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(
                            edits[if edits.len() > 1 && msg.hwnd == edits[0] {
                                1
                            } else {
                                0
                            }],
                        );
                        continue;
                    }
                    _ => {}
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DestroyIcon(icon);
    }
}
#[test]
fn multi_window_privacy() {
    {
        let mut a = App::load(Db::new(":memory:").unwrap(), null_mut());
        a.ensure("private").kind = 3;
        a.record(
            ["editor", "editor", "media", "private"]
                .into_iter()
                .map(String::from)
                .collect(),
            30,
        );
        assert_eq!(a.bars.iter().sum::<u64>(), 30);
        assert_eq!(a.items["editor"].secs, 30);
        assert_eq!(a.items["media"].secs, 30);
        assert_eq!(a.items["private"].secs, 0);
        let b = App::load(a.db, null_mut());
        assert_eq!(b.items["editor"].secs, 30);
        assert_eq!(b.bars.iter().sum::<u64>(), 30);
    }
}
