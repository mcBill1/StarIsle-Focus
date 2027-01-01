use super::*;
use windows_sys::Win32::System::Registry::*;
const COLORS: [u32; 6] = [0x2265bd, 0x058374, 0xb96011, 0xb6406d, 0x7650bb, 0x49596b];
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
        [0x81beff, 0x69ddca, 0xffbd75, 0xff96ca, 0xbba1ff, 0xced6e1][a.color]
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
        let names = ["今日概览", "应用管理", "设置"];
        for (i, y) in [104, 153, 520].into_iter().enumerate() {
            let active = a.page == i;
            if active {
                g.fill(10, y, 160, 43, tint, 7);
                g.fill(10, y + 10, 4, 23, accent, 2)
            }
            g.text(
                27,
                y + 7,
                28,
                ["\u{e9d9}", "\u{e71d}", "\u{e713}"][i],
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
                    g.text(413, y + 10, 106, CAT[i.cat], 14, accent, false);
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
                g.text(219, 577, 470, "StarIsle  0.2.0     GPL-3.0", 13, sub, false);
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
