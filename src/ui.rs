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
    0x2265bd, 0x058374, 0xb96011, 0xb6406d, 0x7650bb, 0x49596b, 0x287433,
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
struct Canvas {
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
            let mut t = self.rect(x, y, w, sz + 12);
            let mut buf = wide(s);
            DrawTextW(
                self.dc,
                buf.as_mut_ptr(),
                -1,
                &mut t,
                DT_NOPREFIX | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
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
    let mut g = Canvas {
        dc: mem,
        s: (rc.right as f32 / 920.).min(rc.bottom as f32 / 640.),
        hits: vec![],
    };
    let night = dark(a.theme);
    let (bg, rail, ink, sub, line, tint) = if night {
        (0x1b1d21, 0x23262a, 0xf5f6f8, 0xb5bdc9, 0x363b42, 0x343c48)
    } else {
        (0xffffff, 0xf3f6fa, 0x192532, 0x5b6979, 0xe4e9ef, 0xe2ebf7)
    };
    let accent = if night {
        [
            0x81beff, 0x69ddca, 0xffbd75, 0xff96ca, 0xbba1ff, 0xced6e1, 0x98de89,
        ][a.color]
    } else {
        COLORS[a.color]
    };
    let brush = CreateSolidBrush(rgb(bg));
    FillRect(mem, &rc, brush);
    DeleteObject(brush);

    let primary = COLORS[a.color];
    let fill = if night { 0x202934 } else { 0xeff4fa };
    if a.gate.mode != Mode::Open {
        let (heading, btn) = match a.gate.mode {
            Mode::New => ("设置星屿密码", "保存密码"),
            Mode::Remove => ("验证当前密码", "关闭密码锁"),
            _ => ("星屿已锁定", "解锁星屿"),
        };
        DrawIconEx(
            mem,
            g.u(430),
            g.u(104),
            a.icon,
            g.u(56),
            g.u(56),
            0,
            null_mut(),
            DI_NORMAL,
        );
        g.text(
            460 - 12 * heading.chars().count() as i32,
            181,
            312,
            heading,
            24,
            ink,
            true,
        );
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
        g.fill(312, action_y, 296, 43, primary, 6);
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
        g.fill(0, 0, 180, 740, rail, 0);
        DrawIconEx(
            mem,
            g.u(22),
            g.u(28),
            a.icon,
            g.u(38),
            g.u(38),
            0,
            null_mut(),
            DI_NORMAL,
        );
        g.text(72, 21, 100, "星屿", 21, ink, true);
        g.text(73, 45, 100, "StarIsle", 13, sub, false);
        let names = PAGES;
        for (i, y) in [104, 153, 520, 202, 251, 300, 349].into_iter().enumerate() {
            let active = a.page == i;
            if active {
                g.fill(10, y, 160, 43, tint, 7);
                g.fill(10, y + 10, 4, 23, accent, 2)
            }
            g.text(
                27,
                y + 7,
                28,
                [
                    "\u{e9d9}", "\u{e71d}", "\u{e713}", "\u{e916}", "\u{e734}", "\u{e9d2}",
                    "\u{e774}",
                ][i],
                17,
                if active { accent } else { sub },
                false,
            );
            g.text(59, y + 7, 110, names[i], 15, ink, active);
            g.hit(10, y, 160, 43, Action::Page(i));
        }
        if a.gate.enabled() {
            g.text(27, 477, 28, "\u{e72e}", 17, sub, false);
            g.text(59, 477, 108, "锁定星屿", 15, ink, false);
            g.hit(10, 470, 160, 42, Action::Lock);
        }
        g.fill(23, 576, 134, 1, line, 0);
        g.fill(26, 599, 8, 8, if a.paused { 0xe69a45 } else { 0x23b899 }, 4);
        g.text(
            44,
            590,
            124,
            if a.paused { "已暂停" } else { "记录中" },
            13,
            sub,
            false,
        );
        g.text(218, 32, 173, names[a.page], 26, ink, true);
        if a.page == 0 {
            g.text(365, 42, 190, &a.day, 14, sub, false);
        }
        g.fill(755, 33, 130, 38, fill, 6);
        g.text(
            768,
            38,
            25,
            if a.paused { "\u{e768}" } else { "\u{e769}" },
            15,
            accent,
            false,
        );
        g.text(
            795,
            39,
            85,
            if a.paused {
                "继续记录"
            } else {
                "暂停记录"
            },
            14,
            ink,
            false,
        );
        g.hit(755, 33, 130, 38, Action::Pause);
        match a.page {
            0 => {
                let total = a.bars.iter().sum::<u64>();
                let useful = a
                    .items
                    .values()
                    .filter(|i| i.kind == 1)
                    .map(|i| i.secs)
                    .sum();
                g.fill(217, 100, 668, 116, fill, 8);
                for (i, (label, value)) in [("电脑使用时长", total), ("有益应用时长", useful)]
                    .into_iter()
                    .enumerate()
                {
                    let x = 240 + i as i32 * 216;
                    g.text(x, 116, 177, label, 14, sub, false);
                    g.text(x, 144, 208, &duration(value), 31, ink, true);
                }
                island(&g, night, accent);
                g.text(218, 245, 220, "每小时使用", 17, ink, true);
                let peak = a.bars.iter().copied().max().unwrap_or(0);
                if peak > 0 {
                    g.text(
                        760,
                        245,
                        150,
                        &format!("峰值  {}", duration(peak)),
                        13,
                        sub,
                        false,
                    );
                }
                for y in [295, 333, 371] {
                    g.fill(218, y, 664, 1, line, 0)
                }
                for i in 0..24 {
                    let x = 220 + 28 * i as i32;
                    let n = (a.bars[i] * 78 / peak.max(60)) as i32;
                    if a.bars[i] > 0 {
                        g.fill(
                            x,
                            371 - n.max(4),
                            17,
                            n.max(4),
                            if i == a.hour {
                                accent
                            } else {
                                if night {
                                    0x7194bd
                                } else {
                                    0x76a1cc
                                }
                            },
                            3,
                        );
                    } else {
                        g.fill(x, 368, 17, 3, if i == a.hour { accent } else { line }, 1);
                    }
                    if i % 3 == 0 {
                        g.text(x, 377, 54, &format!("{i:02}:00"), 12, sub, false)
                    }
                }
                g.text(218, 423, 200, "常用应用", 17, ink, true);
                g.text(813, 426, 88, "全部应用", 14, accent, false);
                g.hit(805, 417, 85, 42, Action::Page(1));
                let mut list: Vec<_> = a.items.iter().filter(|(_, i)| i.secs > 0).collect();
                list.sort_by_key(|(_, i)| std::cmp::Reverse(i.secs));
                if list.is_empty() {
                    g.text(
                        220,
                        489,
                        451,
                        if a.paused {
                            "记录已暂停"
                        } else {
                            "今天还没有使用记录"
                        },
                        15,
                        sub,
                        false,
                    );
                }
                for (j, (n, it)) in list.iter().take(4).enumerate() {
                    let y = 467 + j as i32 * 39;
                    g.text(219, y, 198, n.trim_end_matches(".exe"), 14, ink, true);
                    g.fill(434, y + 11, 306, 6, line, 3);
                    g.fill(
                        434,
                        y + 11,
                        (306 * it.secs / total.max(1)).clamp(4, 306) as i32,
                        6,
                        match it.kind {
                            1 => 0x24b396,
                            2 => 0xe18a51,
                            _ => accent,
                        },
                        3,
                    );
                    g.text(775, y, 125, &duration(it.secs), 15, ink, false);
                }
            }
            1 => {
                g.fill(217, 103, 668, 40, rail, 5);
                for (x, t) in [
                    (227, "应用程序"),
                    (413, "分类"),
                    (536, "专注属性"),
                    (642, "使用限制"),
                    (792, "今日时长"),
                ] {
                    g.text(x, 110, 127, t, 13, sub, false)
                }
                for (j, (n, i)) in a.items.iter().skip(a.offset).take(8).enumerate() {
                    let y = 145 + 49 * j as i32;
                    g.fill(218, y + 48, 665, 1, line, 0);
                    g.text(227, y + 10, 172, n, 14, ink, false);
                    g.text(413, y + 10, 106, &a.categories[i.cat], 14, accent, false);
                    g.hit(403, y, 113, 47, Action::Category(n.clone()));
                    g.text(536, y + 10, 102, KIND[i.kind], 14, accent, false);
                    g.hit(524, y, 110, 47, Action::Kind(n.clone()));
                    g.text(642, y + 10, 143, &i.rule.label(), 13, accent, false);
                    g.hit(636, y, 148, 47, Action::Rule(n.clone()));
                    g.text(792, y + 10, 112, &duration(i.secs), 14, ink, false);
                }
                if a.items.is_empty() {
                    g.text(227, 235, 239, "暂无应用", 15, sub, false);
                }
                g.text(218, 570, 130, "＋ 添加应用", 15, accent, true);
                g.hit(213, 554, 129, 54, Action::Add);
                g.text(370, 570, 164, "扫描已安装应用", 15, accent, false);
                g.hit(361, 555, 167, 54, Action::Scan);
                g.text(
                    677,
                    570,
                    107,
                    &format!(
                        "第 {} / {} 页",
                        a.offset / 8 + 1,
                        a.items.len().div_ceil(8).max(1)
                    ),
                    14,
                    sub,
                    false,
                );
                for (x, v, s) in [(793, -8, "\u{e76b}"), (848, 8, "\u{e76c}")] {
                    let ok = if v < 0 {
                        a.offset != 0
                    } else {
                        a.offset + 8 < a.items.len()
                    };
                    g.text(x, 570, 36, s, 16, if ok { accent } else { line }, false);
                    if ok {
                        g.hit(x - 9, 560, 43, 44, Action::Next(v))
                    }
                }
            }
            3 => {
                let c = &a.clock;
                for (j, n) in focus::MODES.iter().enumerate() {
                    let x = 218 + 166 * j as i32;
                    if c.mode == j {
                        g.fill(x, 104, 150, 40, tint, 6)
                    }
                    g.text(
                        x + 38,
                        110,
                        109,
                        n,
                        16,
                        if c.mode == j { accent } else { sub },
                        c.mode == j,
                    );
                    g.hit(x, 104, 150, 40, Action::Focus(j));
                }
                g.text(
                    220,
                    193,
                    431,
                    if c.task.is_empty() {
                        "未命名任务"
                    } else {
                        &c.task
                    },
                    18,
                    ink,
                    true,
                );
                g.text(771, 193, 110, "编辑任务", 15, accent, false);
                g.hit(751, 184, 129, 44, Action::Focus(6));
                g.text(218, 246, 455, &c.label(), 54, ink, true);
                g.text(
                    656,
                    264,
                    220,
                    &format!("{}    已完成 {} 轮", c.state(), c.rounds),
                    16,
                    sub,
                    false,
                );
                g.fill(220, 332, 661, 6, line, 3);
                let span = if c.mode == 1 { c.goal * 60 } else { c.span() };
                let progress = (661 * c.elapsed / span).min(661);
                if progress > 0 {
                    g.fill(220, 332, progress as i32, 6, accent, 3)
                }
                g.fill(220, 372, 144, 45, primary, 6);
                g.text(
                    260,
                    380,
                    110,
                    if c.running {
                        "暂停计时"
                    } else if c.elapsed > 0 && !c.done {
                        "继续计时"
                    } else {
                        "开始专注"
                    },
                    16,
                    0xffffff,
                    true,
                );
                g.hit(220, 372, 144, 45, Action::Focus(4));
                for (x, s, k) in [
                    (396, "重置", 5),
                    (
                        518,
                        if c.mini.is_null() {
                            "迷你浮窗"
                        } else {
                            "关闭浮窗"
                        },
                        9,
                    ),
                    (
                        693,
                        if c.sound.is_empty() {
                            "声音   静音"
                        } else {
                            "声音   已开启"
                        },
                        10,
                    ),
                ] {
                    g.text(x, 380, 171, s, 15, accent, false);
                    g.hit(x - 7, 372, 117, 45, Action::Focus(k));
                }
                g.fill(218, 468, 665, 1, line, 0);
                g.text(
                    220,
                    495,
                    330,
                    &format!("今日专注    {}", duration(c.today)),
                    17,
                    ink,
                    true,
                );
                if c.mode != 1 {
                    g.text(
                        632,
                        495,
                        250,
                        &format!("单轮时长    {}", duration(c.target * 60)),
                        16,
                        accent,
                        false,
                    );
                    g.hit(620, 486, 247, 46, Action::Focus(7));
                }
                g.text(
                    220,
                    553,
                    630,
                    [
                        "每四轮结束一组，轮间休息 5min",
                        "累计本次专注时间",
                        "本轮结束后自动停止",
                        "轮间休息 5min，循环至手动停止",
                    ][c.mode],
                    14,
                    sub,
                    false,
                );
            }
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
                g.fill(218, 101, 666, 183, [0x102435, 0x101626, 0x322743][a.sky], 8);
                if a.sky != 0 {
                    let (light, shade) = if a.sky == 1 {
                        (0xb7cede, 0x365072)
                    } else {
                        (0xffc897, 0xb55076)
                    };
                    g.fill(666, 138, 108, 108, light, 54);
                    g.fill(670, 142, 104, 104, shade, 52);
                    for i in 0..187 {
                        let x = 626 + i;
                        let y = 206 - i * 27 / 187;
                        if i > 44 && i < 155 || i % 2 == 0 {
                            g.fill(x, y, 2, 2, light, 1)
                        }
                    }
                }
                for j in 0..77 {
                    let x = 229 + (j * 367 + 38) % 634;
                    let y = 113 + (j * j * 41 + j * 17) % 154;
                    if x > 520 || y > 243 {
                        g.fill(x, y, 2, 2, 0x6184a1, 1)
                    }
                }
                for j in 0..stars.min(42) as i32 {
                    let x = 546 + (j * 119 + j * j * 17) % 304;
                    let y = 125 + (j * 47 + j * j * 3) % 131;
                    g.fill(x - 4, y, 9, 1, 0xfce0a4, 0);
                    g.fill(x, y - 4, 1, 9, 0xffe6ac, 0);
                }
                g.text(
                    244,
                    127,
                    273,
                    &format!("星屿等级    Lv. {level}"),
                    16,
                    0x9fcbf6,
                    true,
                );
                g.text(242, 166, 290, &format!("{stars}  颗星"), 35, 0xffffff, true);
                g.text(
                    245,
                    226,
                    290,
                    &format!("连续达标   {streak} 天"),
                    15,
                    0xb7d3e5,
                    false,
                );
                g.text(220, 310, 234, "每日专注目标", 17, ink, true);
                g.text(
                    636,
                    310,
                    233,
                    &format!(
                        "{}  /  {}    修改",
                        duration(c.today),
                        duration(c.goal * 60)
                    ),
                    15,
                    accent,
                    false,
                );
                g.hit(626, 303, 250, 44, Action::Focus(8));
                g.fill(219, 358, 661, 6, line, 3);
                let progress = (661 * c.today / (c.goal * 60)).min(661);
                if progress > 0 {
                    g.fill(219, 358, progress as i32, 6, 0x23b899, 3)
                }
                g.text(219, 390, 250, "星星来源", 17, ink, true);
                for (j, (n, v)) in [("专注积累", mins), ("主动离开", skips), ("目标达成", goals)]
                    .into_iter()
                    .enumerate()
                {
                    g.text(
                        219 + 223 * j as i32,
                        437,
                        210,
                        &format!("{n}    {v}"),
                        15,
                        sub,
                        false,
                    );
                }
                g.text(219, 502, 270, "天体图鉴与徽章", 17, ink, true);
                for (j, (n, unlocked)) in [
                    ("晨星", stars > 0),
                    ("月湾", stars >= 10),
                    ("潮汐星", stars >= 50),
                    ("七日彗星", best >= 7),
                    ("月恒星云", best >= 30),
                ]
                .into_iter()
                .enumerate()
                {
                    g.text(
                        219 + 133 * j as i32,
                        551,
                        131,
                        &format!("{} {n}", if unlocked { "★" } else { "☆" }),
                        14,
                        if unlocked { accent } else { sub },
                        unlocked,
                    )
                }
            }
            5 => {
                let r = &a.report;
                let (s, e) = r.bounds(&a.db, &a.day);
                g.text(
                    218,
                    90,
                    331,
                    &format!("{}    {}   至   {}", report::PERIODS[r.period], s, e),
                    14,
                    accent,
                    true,
                );
                g.hit(210, 82, 333, 44, Action::Report(0));
                for (i, n) in report::VIEWS.iter().enumerate() {
                    let x = 218 + 112 * i as i32;
                    if r.view == i {
                        g.fill(x, 143, 102, 36, tint, 5)
                    }
                    g.text(
                        x + 16,
                        147,
                        84,
                        n,
                        15,
                        if r.view == i { accent } else { sub },
                        r.view == i,
                    );
                    g.hit(x, 143, 102, 36, Action::Report(i + 1));
                }
                let rows = r.rows(a);
                let count = if r.view == 5 { 84 } else { 8 };
                if r.view == 5 {
                    let sql=format!("with recursive days(d) as (select {} union all select date(d,'-1 day') from days where d>{} limit 3660) select d,strftime('%w',d) from days limit 84 offset {}",q(&e),q(&s),a.offset);
                    let days = a.db.run(&sql).unwrap_or_default();
                    let mut week = 0;
                    for row in days.iter() {
                        let t = rows
                            .iter()
                            .find(|v| v.0 == row[0])
                            .map(|v| v.1)
                            .unwrap_or(0);
                        let dow = row[1].parse::<i32>().unwrap_or(0);
                        let x = 815 - week * 48;
                        let y = 218 + dow * 39;
                        g.fill(
                            x,
                            y,
                            43,
                            34,
                            match t {
                                0 => rail,
                                1..=3600 => tint,
                                3601..=10800 => 0x387e99,
                                _ => 0x146261,
                            },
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
                    g.text(
                        220,
                        498,
                        580,
                        "按日统计       浅色  1h 内         蓝色  1 至 3h         绿色  超过 3h",
                        14,
                        sub,
                        false,
                    );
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
                for (x, n, k) in [
                    (218, "导出 CSV", 7),
                    (328, "导出 JSON", 8),
                    (458, "分时清理", 9),
                    (569, "保留期限", 10),
                ] {
                    g.text(x, 570, 107, n, 14, accent, false);
                    g.hit(x - 3, 561, 104, 43, Action::Report(k));
                }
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
                for (x, enabled, step, icon) in [
                    (775, a.offset > 0, -1, "\u{e76b}"),
                    (843, a.offset + count < len, 1, "\u{e76c}"),
                ] {
                    g.text(
                        x,
                        570,
                        32,
                        icon,
                        16,
                        if enabled { accent } else { line },
                        false,
                    );
                    if enabled {
                        g.hit(x - 9, 560, 43, 44, Action::Next(step * count as i32))
                    }
                }
            }
            6 => {
                g.text(219, 117, 315, "浏览器扩展", 18, ink, true);
                for (j, n) in browser::BROWSERS.iter().enumerate() {
                    let x = 221 + j as i32 * 212;
                    g.fill(x, 170, 191, 44, fill, 6);
                    g.text(x + 16, 177, 125, n, 17, accent, true);
                    g.text(x + 157, 180, 22, "\u{e70d}", 14, accent, false);
                    g.hit(x, 170, 191, 44, Action::Browser(j));
                }
                for (x, n, j) in [(220, "添加网站规则", 3), (432, "管理已有规则", 4)] {
                    g.text(x, 243, 205, n, 15, accent, false);
                    g.hit(x, 232, 190, 47, Action::Browser(j));
                }
                g.fill(219, 302, 661, 1, line, 0);
                g.text(220, 346, 230, "AI 辅助分类", 18, ink, true);
                let model = a.db.get("model");
                g.text(
                    220,
                    406,
                    650,
                    if a.job.is_some() {
                        "正在请求分类…"
                    } else if model.is_empty() {
                        "未配置"
                    } else {
                        &model
                    },
                    15,
                    sub,
                    false,
                );
                for (j, n) in ["配置服务", "测试连接", "预览待分类应用"]
                    .iter()
                    .enumerate()
                {
                    let x = 220 + 212 * j as i32;
                    g.text(x, 468, 184, n, 15, accent, false);
                    g.hit(x, 459, 190, 47, Action::Ai(j));
                }
            }
            _ => {
                for (y, title) in [
                    (121, "外观模式"),
                    (195, "强调色"),
                    (269, "星屿密码锁"),
                    (343, "电脑安全"),
                    (417, "历史数据"),
                    (491, "托盘管理"),
                ] {
                    g.text(219, y, 200, title, 16, ink, true);
                    g.fill(219, y + 51, 662, 1, line, 0)
                }
                for (i, title) in ["跟随系统", "浅色", "深色"].into_iter().enumerate() {
                    let x = 462 + 116 * i as i32;
                    if a.theme == i {
                        g.fill(x, 116, 110, 38, tint, 6);
                    }
                    g.text(
                        x + if i == 0 { 23 } else { 39 },
                        122,
                        92,
                        title,
                        15,
                        if i == a.theme { accent } else { sub },
                        a.theme == i,
                    );
                    g.hit(x, 116, 110, 38, Action::Theme(i));
                }
                for (i, c) in COLORS.into_iter().enumerate() {
                    let x = 474 + 50 * i as i32;
                    if a.color == i {
                        g.fill(x - 4, 191, 36, 36, ink, 18);
                        g.fill(x - 2, 193, 32, 32, bg, 16)
                    }
                    g.fill(x, 195, 28, 28, c, 14);
                    g.hit(x - 3, 192, 35, 35, Action::Color(i))
                }
                for (i, (y, label, value)) in [
                    (269, "启动页", PAGES[a.start]),
                    (343, "空闲暂停", IDLE[a.idle_idx]),
                    (491, "星空风格", SKY[a.sky]),
                ]
                .into_iter()
                .enumerate()
                {
                    g.text(640, y, 94, label, 14, sub, false);
                    g.text(741, y, 112, value, 15, accent, false);
                    g.text(854, y + 1, 24, "\u{e70d}", 13, accent, false);
                    g.hit(635, y - 6, 242, 44, Action::Option(i));
                }
                for (y, label, cmd) in [
                    (
                        269,
                        if a.gate.enabled() {
                            "关闭密码锁"
                        } else {
                            "设置密码"
                        },
                        Action::Password,
                    ),
                    (343, "锁定电脑", Action::LockPC),
                    (417, "清空使用记录", Action::Clear),
                    (491, "彻底退出星屿", Action::Quit),
                ] {
                    g.text(
                        474,
                        y,
                        230,
                        label,
                        15,
                        if y == 417 {
                            if night {
                                0xff9584
                            } else {
                                0xbb382d
                            }
                        } else {
                            accent
                        },
                        false,
                    );
                    g.hit(462, y - 6, 150, 43, cmd);
                }
                g.text(
                    219,
                    577,
                    470,
                    concat!("StarIsle  ", env!("CARGO_PKG_VERSION"), "     GPL-3.0"),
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
    a.hits = g.hits;
    BitBlt(dc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bm);
    DeleteDC(mem);
    EndPaint(w, &ps);
}

fn island(g: &Canvas, night: bool, accent: u32) {
    let ridge = if night { 0x486180 } else { 0x92b2d1 };
    let shore = if night { 0x0f1825 } else { 0x486b91 };
    g.fill(
        769,
        118,
        29,
        29,
        if night { 0xffdfac } else { 0xefb962 },
        14,
    );
    for x in 0..195 {
        let xx = x as f32;
        let h =
            |cx: f32, height: f32, slope: f32| (height - (xx - cx).abs() * slope).max(0.) as i32;
        let back = h(140., 37., 0.84)
            .max(h(56., 22., 0.62))
            .max(h(102., 24., 0.59));
        let front = h(92., 31., 0.54)
            .max(h(52., 15., 0.34))
            .max(h(147., 13., 0.33));
        if back > 0 {
            g.fill(673 + x, 181 - back, 1, back, ridge, 0)
        }
        if front > 0 {
            g.fill(673 + x, 181 - front, 1, front, shore, 0)
        }
    }
    g.fill(676, 182, 191, 1, ridge, 0);
    for (x, y, w) in [
        (697, 189, 32),
        (741, 187, 72),
        (769, 193, 27),
        (760, 198, 8),
        (826, 188, 27),
    ] {
        g.fill(x, y, w, 2, ridge, 1)
    }
    for (x, y) in [(707, 145), (738, 128), (831, 126), (854, 148)] {
        g.fill(x, y - 3, 1, 7, accent, 0);
        g.fill(x - 3, y, 7, 1, accent, 0)
    }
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
