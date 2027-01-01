use super::*;
use windows_sys::Win32::System::Registry::*;
pub const PAGES: [&str; 7] = [
    "今日概览",
    "应用管理",
    "设置",
    "专注计时",
    "我的星空",
    "使用报表",
    "连接服务",
];
pub const SKY: [&str; 3] = ["极简", "深空", "梦幻"];
pub const IDLE: [&str; 5] = ["3min", "1min", "5min", "10min", "30min"];
const COLORS: [u32; 7] = [
    0x126581, 0x058374, 0xb96011, 0xb6406d, 0x7650bb, 0x49596b, 0x287433,
];
fn chains(days: impl Iterator<Item = i32>) -> (u64, u64) {
    let (mut current, mut best, mut length, mut last) = (0, 0, 0, -100);
    for d in days.filter(|d| *d >= 0) {
        length = if d == last + 1 { length + 1 } else { 1 };
        best = best.max(length);
        if d + 1 - length as i32 <= 1 {
            current = length
        }
        last = d;
    }
    (current, best)
}
#[test]
fn streaks() {
    assert_eq!(chains([0, 1, 4, 5, 6].into_iter()), (2, 3));
    assert_eq!(chains(1..8), (7, 7));
    assert_eq!(chains(3..33), (0, 30));
}
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub fn duration(s: u64) -> String {
    let m = s / 60;
    match (s, m) {
        (0, _) => "0min".into(),
        (_, 0) => "<1min".into(),
        (_, 1..=59) => format!("{m}min"),
        _ if m % 60 == 0 => format!("{}h", m / 60),
        _ => format!("{}h {:02}min", m / 60, m % 60),
    }
}
unsafe fn dark(theme: usize) -> bool {
    let mut val = 1u32;
    let mut n = 4;
    if theme == 0 {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut val as *mut _ as _,
            &mut n,
        );
        val == 0
    } else {
        theme == 2
    }
}
pub unsafe fn make_icon() -> HICON {
    let mut bytes = [0u32; 1024];
    for y in 0..32i32 {
        for x in 0..32i32 {
            let dx = (x - 16).abs();
            let dy = (y - 13).abs();
            if (dx - 11).max(0).pow(2) + ((y - 16).abs() - 11).max(0).pow(2) < 25 {
                bytes[(y * 32 + x) as usize] =
                    if (dx + 1) * (dy + 1) < 11 || (y == 24 && dx < 9) || (y == 26 && dx < 5) {
                        0xfff3fbff
                    } else {
                        0xff2064bd
                    };
            }
        }
    }
    CreateIcon(
        GetModuleHandleW(null_mut()),
        32,
        32,
        1,
        32,
        [0u8; 128].as_ptr(),
        bytes.as_ptr() as _,
    )
}
mod controls;
mod pages;
mod scene;
use controls::Palette;
pub use scene::Scene;
struct Canvas {
    scene: Option<Scene>,
    p: Palette,
    dc: HDC,
    s: f32,
    hits: Vec<(RECT, Action)>,
}
impl Canvas {
    fn u(&self, x: i32) -> i32 {
        (self.s * x as f32).round() as i32
    }
    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: self.u(x),
            top: self.u(y),
            right: self.u(x + w),
            bottom: self.u(y + h),
        }
    }
    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, a: Action) {
        self.hits.push((self.rect(x, y, w, h), a))
    }
    fn fill(&self, x: i32, y: i32, w: i32, h: i32, col: u32, r: i32) {
        unsafe {
            let b = CreateSolidBrush(rgb(col));
            let old = SelectObject(self.dc, b);
            let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
            let t = self.rect(x, y, w, h);
            RoundRect(
                self.dc,
                t.left,
                t.top,
                t.right + 1,
                t.bottom + 1,
                self.u(r * 2),
                self.u(r * 2),
            );
            SelectObject(self.dc, old);
            SelectObject(self.dc, pen);
            DeleteObject(b);
        }
    }
    fn text(&self, x: i32, y: i32, w: i32, s: &str, sz: i32, c: u32, bold: bool) {
        self.label(x, y, w, sz + 12, s, sz, c, bold, 0)
    }
    fn label(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        sz: i32,
        c: u32,
        bold: bool,
        align: u32,
    ) {
        unsafe {
            let icon = s.starts_with('\u{e000}')
                || s.chars()
                    .next()
                    .is_some_and(|v| ('\u{e000}'..='\u{f8ff}').contains(&v));
            let face = if icon {
                "Segoe MDL2 Assets"
            } else if s.is_ascii() {
                "Segoe UI"
            } else {
                "Microsoft YaHei UI"
            };
            let f = CreateFontW(
                -self.u(sz),
                0,
                0,
                0,
                if bold { 600 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide(face).as_ptr(),
            );
            let old = SelectObject(self.dc, f);
            SetTextColor(self.dc, rgb(c));
            let mut t = self.rect(x, y, w, h);
            let mut buf = wide(s);
            DrawTextW(
                self.dc,
                buf.as_mut_ptr(),
                -1,
                &mut t,
                align | DT_NOPREFIX | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
            );
            SelectObject(self.dc, old);
            DeleteObject(f);
        }
    }
}
pub unsafe fn paint(w: HWND, a: &mut App) {
    let mut ps = zeroed();
    let dc = BeginPaint(w, &mut ps);
    let mut rc = zeroed();
    GetClientRect(w, &mut rc);
    if rc.right <= 0 || rc.bottom <= 0 {
        EndPaint(w, &ps);
        return;
    }
    let mem = CreateCompatibleDC(dc);
    let bm = CreateCompatibleBitmap(dc, rc.right, rc.bottom);
    let old = SelectObject(mem, bm);
    SetBkMode(mem, TRANSPARENT as _);
    let night = dark(a.theme);
    let (bg, rail, ink, sub, line, tint) = if night {
        (0x171b20, 0x101419, 0xf0f4f5, 0xa9b5bf, 0x37424a, 0x243740)
    } else {
        (0xffffff, 0xf2f6f6, 0x1c2d36, 0x516372, 0xd9e2e6, 0xdceef1)
    };
    let accent = if night {
        [
            0x82d9e5, 0x69ddca, 0xffbd75, 0xff96ca, 0xbba1ff, 0xced6e1, 0x98de89,
        ][a.color]
    } else {
        COLORS[a.color]
    };
    let brush = CreateSolidBrush(rgb(bg));
    FillRect(mem, &rc, brush);
    DeleteObject(brush);

    let primary = COLORS[a.color];
    let fill = if night { 0x252c32 } else { 0xf0f4f6 };
    let mut g = Canvas {
        scene: a.scene.take(),
        dc: mem,
        s: (rc.right as f32 / 920.).min(rc.bottom as f32 / 640.),
        hits: vec![],
        p: Palette {
            bg,
            rail,
            ink,
            sub,
            line,
            tint,
            accent,
            primary,
            field: fill,
            night,
        },
    };
    if a.gate.mode != Mode::Open {
        let (heading, btn) = match a.gate.mode {
            Mode::New => ("设置星屿密码", "保存密码"),
            Mode::Remove => ("验证当前密码", "关闭密码锁"),
            _ => ("星屿已锁定", "解锁星屿"),
        };
        g.scene(0, 0, 960, 146, a.sky);
        g.center(308, 165, 304, 52, heading, 24, ink, true);
        let action_y = if a.gate.mode == Mode::New { 425 } else { 359 };
        g.text(
            312,
            244,
            290,
            if a.gate.mode == Mode::New {
                "新密码   最少 6 个字符"
            } else {
                "密码"
            },
            14,
            sub,
            false,
        );
        if a.gate.mode == Mode::New {
            g.text(312, 310, 260, "确认密码", 14, sub, false)
        }
        g.text(
            312,
            action_y - 39,
            350,
            a.gate.message,
            14,
            if night { 0xff9584 } else { 0xb43230 },
            false,
        );
        g.fill(312, action_y, 296, 43, primary, 7);
        g.text(
            460 - 15 * btn.chars().count() as i32 / 2,
            action_y + 7,
            162,
            btn,
            15,
            0xffffff,
            true,
        );
        g.hit(312, action_y, 296, 43, Action::Submit);
        if a.gate.mode != Mode::Locked {
            g.text(445, action_y + 64, 107, "取消", 15, accent, false);
            g.hit(388, action_y + 61, 149, 38, Action::Cancel);
        }
    } else {
        g.shell(a);
        match a.page {
            0 => g.overview(a),
            1 => g.apps(a),
            3 => g.focus(a),
            4 => {
                let c = &a.clock;
                let hist=a.db.run(&format!("select day,sec/900,leaves,met,cast(julianday({})-julianday(day) as integer) from focus order by day desc",q(&a.day))).unwrap_or_default();
                let (mut mins, mut skips, mut goals) = (0u64, 0u64, 0u64);
                let (streak, best) = chains(
                    hist.iter()
                        .filter(|row| row[3] == "1")
                        .filter_map(|row| row[4].parse::<i32>().ok()),
                );
                for row in hist {
                    if row[0] != a.day {
                        mins += row[1].parse::<u64>().unwrap_or(0);
                        skips += row[2].parse::<u64>().unwrap_or(0);
                    }
                    if row[3] == "1" {
                        goals += 3
                    }
                }
                mins += c.today / 900;
                skips += c.leaves;
                let stars = mins + skips + goals;
                let level = stars / 20 + 1;

                g.scene(174, 83, 755, 180, a.sky);
                for j in 0..stars.min(42) as i32 {
                    // Permute a jittered grid so new stars don't obscure existing ones.
                    let cell = (j * 19 + 7) % 42;
                    let x = 506 + (cell % 14) * 28 + (j * 13 % 17);
                    let y = 95 + (cell / 14) * 19 + (j * 7 % 13);
                    if j % 5 == 0 {
                        g.fill(x - 2, y, 5, 1, 0xffe9c1, 0);
                        g.fill(x, y - 3, 1, 7, 0xffe9c1, 0);
                    } else {
                        let d = 1 + j % 2;
                        g.fill(x, y, d, d, 0xd3e6e9, 1);
                    }
                }
                g.text(
                    207,
                    103,
                    250,
                    &format!("星屿等级    Lv. {level}"),
                    15,
                    0xc8e4ed,
                    true,
                );
                g.text(205, 135, 354, &format!("{stars} 颗星"), 36, 0xffffff, true);
                g.text(
                    208,
                    202,
                    355,
                    &format!("连续达标   {streak} 天      最长   {best} 天"),
                    15,
                    0xc8e4ed,
                    false,
                );
                g.text(206, 288, 185, "每日专注目标", 17, ink, true);
                g.right(
                    428,
                    289,
                    310,
                    &format!("{}  /  {}", duration(c.today), duration(c.goal * 60)),
                    16,
                    ink,
                    true,
                );
                g.button(
                    762,
                    283,
                    130,
                    38,
                    "修改目标",
                    "\u{e70f}",
                    false,
                    Action::Focus(8),
                );
                g.meter(207, 339, 684, c.today, c.goal * 60, accent);
                g.text(206, 370, 190, "星星来源", 17, ink, true);
                for (j, (n, v)) in [("专注积累", mins), ("主动离开", skips), ("目标达成", goals)]
                    .into_iter()
                    .enumerate()
                {
                    let x = 206 + 233 * j as i32;
                    g.text(x, 413, 120, n, 14, sub, false);
                    g.right(x + 110, 406, 87, &v.to_string(), 23, ink, true);
                    if j != 2 {
                        g.fill(x + 212, 411, 1, 30, line, 0)
                    }
                }
                g.fill(206, 467, 684, 1, line, 0);
                g.text(206, 486, 300, "天体图鉴与徽章", 17, ink, true);
                for (j, (n, earned, goal, icon)) in [
                    ("晨星", stars > 0, "1 颗星", "\u{e734}"),
                    ("月湾", stars >= 10, "10 颗星", "\u{e708}"),
                    ("潮汐星", stars >= 50, "50 颗星", "\u{e706}"),
                    ("七日彗星", best >= 7, "连续 7 天", "\u{e945}"),
                    ("月恒星云", best >= 30, "连续 30 天", "\u{e753}"),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 204 + j as i32 * 139;
                    g.center(
                        x,
                        529,
                        124,
                        30,
                        icon,
                        23,
                        if earned { accent } else { sub },
                        false,
                    );
                    g.center(x, 562, 124, 29, n, 15, ink, true);
                    g.center(
                        x,
                        591,
                        124,
                        24,
                        if earned { "已解锁" } else { goal },
                        13,
                        if earned { accent } else { sub },
                        false,
                    );
                }
            }
            5 => {
                let r = &a.report;
                let (s, e) = r.bounds(&a.db, &a.day);
                g.select(206, 87, 126, report::PERIODS[r.period], Action::Report(0));
                g.text(346, 90, 259, &format!("{s}   至   {e}"), 14, sub, false);
                g.button(
                    624,
                    85,
                    124,
                    38,
                    "导出 CSV",
                    "\u{e896}",
                    false,
                    Action::Report(7),
                );
                g.button(
                    759,
                    85,
                    133,
                    38,
                    "导出 JSON",
                    "\u{e896}",
                    false,
                    Action::Report(8),
                );
                g.tabs(143, &report::VIEWS, r.view, |i| Action::Report(i + 1));
                let rows = r.rows(a);
                let count = if r.view == 5 { 84 } else { 8 };
                if r.view == 5 {
                    let sql=format!("with recursive days(d) as (select {} union all select date(d,'-1 day') from days where d>{} limit 3660) select d,strftime('%w',d) from days limit 84 offset {}",q(&e),q(&s),a.offset);
                    let days = a.db.run(&sql).unwrap_or_default();
                    for (i, label) in ["日", "一", "二", "三", "四", "五", "六"]
                        .iter()
                        .enumerate()
                    {
                        g.center(206, 218 + i as i32 * 39, 41, 34, label, 13, sub, false);
                    }
                    let bands = [rail, tint, 0x32738d, 0x146261];
                    let mut week = 0;
                    for row in days.iter() {
                        let t = rows
                            .iter()
                            .find(|v| v.0 == row[0])
                            .map(|v| v.1)
                            .unwrap_or(0);
                        let dow = row[1].parse::<i32>().unwrap_or(0);
                        let x = 844 - week * 48;
                        let y = 218 + dow * 39;
                        g.fill(
                            x,
                            y,
                            43,
                            34,
                            bands[match t {
                                0 => 0,
                                1..=3600 => 1,
                                3601..=10800 => 2,
                                _ => 3,
                            }],
                            4,
                        );
                        g.text(
                            x + 6,
                            y + 3,
                            38,
                            &row[0][5..],
                            12,
                            if t > 3600 { 0xffffff } else { ink },
                            false,
                        );
                        if dow == 0 {
                            week += 1;
                        }
                    }
                    for (i, label) in ["无记录", "1h 以内", "1h 至 3h", "超过 3h"]
                        .iter()
                        .enumerate()
                    {
                        let x = 265 + i as i32 * 161;
                        g.fill(x, 508, 14, 14, bands[i], 3);
                        g.text(x + 23, 502, 132, label, 14, sub, false);
                    }
                } else {
                    g.text(220, 194, 150, "名称", 14, sub, false);
                    g.text(645, 194, 100, "本期", 14, sub, false);
                    g.text(774, 194, 95, "上期", 14, sub, false);
                    for (j, (n, t, p)) in rows.iter().skip(a.offset).take(count).enumerate() {
                        let y = 230 + j as i32 * 38;
                        g.text(220, y, 263, n, 14, ink, false);
                        g.fill(485, y + 10, 124, 5, line, 2);
                        if *t > 0 {
                            g.fill(
                                485,
                                y + 10,
                                (124 * t / rows[0].1.max(1)).max(3) as i32,
                                5,
                                accent,
                                2,
                            )
                        }
                        g.text(645, y, 121, &duration(*t), 14, ink, false);
                        g.text(774, y, 116, &duration(*p), 14, sub, false);
                    }
                    if rows.is_empty() {
                        g.text(220, 255, 400, "所选时段没有记录", 15, sub, false);
                    }
                }
                g.button(
                    206,
                    570,
                    135,
                    38,
                    "分时清理",
                    "\u{e74d}",
                    false,
                    Action::Report(9),
                );
                let retention = a.db.read("retention");
                g.select(
                    356,
                    572,
                    161,
                    &if retention == 0 {
                        "永久保留".into()
                    } else {
                        format!("保留 {retention} 天")
                    },
                    Action::Report(10),
                );
                let len = if r.view == 5 {
                    a.db.run(&format!(
                        "select cast(julianday({})-julianday({})+1 as int)",
                        q(&e),
                        q(&s)
                    ))
                    .and_then(|v| v[0][0].parse::<usize>().ok())
                    .unwrap_or(0)
                } else {
                    rows.len()
                };
                g.pager(len, a.offset, count);
            }
            6 => {
                g.text(206, 101, 255, "浏览器扩展", 18, ink, true);
                g.fill(206, 146, 686, 1, line, 0);
                for (i, name) in browser::BROWSERS.iter().enumerate() {
                    let x = 206 + i as i32 * 234;
                    g.select(x, 172, 217, name, Action::Browser(i))
                }
                g.text(206, 246, 200, "网站规则", 16, ink, true);
                g.button(
                    586,
                    241,
                    147,
                    39,
                    "管理规则",
                    "\u{e71d}",
                    false,
                    Action::Browser(4),
                );
                g.button(
                    745,
                    241,
                    147,
                    39,
                    "添加规则",
                    "\u{e710}",
                    true,
                    Action::Browser(3),
                );
                g.text(206, 334, 224, "AI 辅助分类", 18, ink, true);
                g.fill(206, 378, 686, 1, line, 0);
                let model = a.db.get("model");
                g.text(206, 408, 155, "当前模型", 15, sub, false);
                g.text(
                    339,
                    408,
                    360,
                    if a.job.is_some() {
                        "正在分类…"
                    } else if model.is_empty() {
                        "未配置"
                    } else {
                        &model
                    },
                    15,
                    ink,
                    true,
                );
                g.button(
                    745,
                    402,
                    147,
                    39,
                    "配置服务",
                    "\u{e713}",
                    false,
                    Action::Ai(0),
                );
                g.button(
                    206,
                    481,
                    185,
                    42,
                    "预览待分类应用",
                    "\u{e71d}",
                    true,
                    Action::Ai(2),
                );
                g.button(
                    405,
                    481,
                    133,
                    42,
                    "测试连接",
                    "\u{e774}",
                    false,
                    Action::Ai(1),
                );
            }
            _ => {
                g.text(206, 90, 196, "外观", 17, ink, true);
                g.fill(206, 125, 686, 1, line, 0);
                g.text(206, 149, 135, "外观模式", 15, sub, false);
                g.fill(413, 143, 369, 39, fill, 7);
                for (i, n) in ["跟随系统", "浅色", "深色"].into_iter().enumerate() {
                    let x = 416 + i as i32 * 121;
                    if a.theme == i {
                        g.fill(x, 146, 121, 33, bg, 6)
                    }
                    g.center(
                        x,
                        146,
                        121,
                        33,
                        n,
                        14,
                        if a.theme == i { accent } else { ink },
                        i == a.theme,
                    );
                    g.hit(x, 146, 121, 33, Action::Theme(i));
                }
                g.text(206, 202, 135, "强调色", 15, sub, false);
                for (i, c) in COLORS.into_iter().enumerate() {
                    let x = 418 + i as i32 * 53;
                    g.fill(x, 200, 32, 32, c, 16);
                    if a.color == i {
                        g.center(x, 200, 32, 32, "\u{e73e}", 14, 0xffffff, true);
                    }
                    g.hit(x - 2, 198, 36, 36, Action::Color(i));
                }
                g.text(206, 260, 135, "星空风格", 15, sub, false);
                g.select(414, 255, 183, SKY[a.sky], Action::Option(2));
                g.text(206, 319, 202, "启动与隐私", 17, ink, true);
                g.fill(206, 353, 686, 1, line, 0);
                g.text(206, 378, 154, "启动页", 15, sub, false);
                g.select(414, 374, 183, PAGES[a.start], Action::Option(0));
                g.text(633, 378, 93, "空闲暂停", 15, sub, false);
                g.select(726, 374, 166, IDLE[a.idle_idx], Action::Option(1));
                g.text(206, 438, 159, "星屿密码锁", 15, sub, false);
                g.button(
                    414,
                    431,
                    183,
                    39,
                    if a.gate.enabled() {
                        "关闭密码锁"
                    } else {
                        "设置密码"
                    },
                    "\u{e72e}",
                    false,
                    Action::Password,
                );
                g.button(
                    726,
                    431,
                    166,
                    39,
                    "锁定电脑",
                    "\u{e7f4}",
                    false,
                    Action::LockPC,
                );
                g.fill(206, 503, 686, 1, line, 0);
                g.button(
                    206,
                    528,
                    160,
                    39,
                    "清空使用记录",
                    "\u{e74d}",
                    false,
                    Action::Clear,
                );
                g.button(
                    726,
                    528,
                    166,
                    39,
                    "彻底退出星屿",
                    "\u{e7e8}",
                    false,
                    Action::Quit,
                );
                g.text(
                    206,
                    591,
                    461,
                    concat!("StarIsle    ", env!("CARGO_PKG_VERSION"), "     GPL-3.0"),
                    13,
                    sub,
                    false,
                );
            }
        }
        if a.failed {
            g.text(522, 43, 221, "本地数据保存失败", 14, 0xdb5945, false);
        }
    }
    if let Some((r, _)) = a.key.or(a.hover).and_then(|i| g.hits.get(i)) {
        let b = CreateSolidBrush(rgb(if a.key.is_some() { accent } else { sub }));
        FrameRect(mem, r, b);
        DeleteObject(b);
    }
    if IsWindowVisible(w) != 0 && (a.gate.mode != Mode::Open || matches!(a.page, 0 | 3 | 4)) {
        a.scene = g.scene;
    }
    a.hits = g.hits;
    BitBlt(dc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bm);
    DeleteDC(mem);
    EndPaint(w, &ps);
}

#[test]
fn minute_labels() {
    for (v, s) in [
        (0, "0min"),
        (1, "<1min"),
        (59, "<1min"),
        (60, "1min"),
        (61, "1min"),
        (3599, "59min"),
        (3600, "1h"),
        (3959, "1h 05min"),
    ] {
        assert_eq!(duration(v), s)
    }
}
