use super::*;
use windows_sys::Win32::System::Registry::*;
const COLORS: [u32; 6] = [0x2265bd, 0x058374, 0xb96011, 0xb6406d, 0x7650bb, 0x49596b];
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
fn duration(s: u64) -> String {
    if s >= 3600 {
        format!("{} 小时 {} 分", s / 3600, s / 60 % 60)
    } else if s >= 60 {
        format!("{} 分 {} 秒", s / 60, s % 60)
    } else {
        format!("{s} 秒")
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
    g.fill(0, 0, 183, 760, rail, 0);
    DrawIconEx(
        mem,
        g.u(21),
        g.u(26),
        a.icon,
        g.u(34),
        g.u(34),
        0,
        null_mut(),
        DI_NORMAL,
    );
    g.text(66, 18, 100, "星屿", 20, ink, true);
    g.text(67, 43, 100, "StarIsle", 12, sub, false);
    let names = ["今日概览", "应用管理", "设置"];
    for (i, y) in [96, 146, 518].into_iter().enumerate() {
        let active = a.page == i;
        if active {
            g.fill(10, y, 163, 42, tint, 6);
            g.fill(10, y + 10, 4, 22, accent, 2)
        }
        g.text(
            27,
            y + 6,
            28,
            ["\u{e80f}", "\u{e71d}", "\u{e713}"][i],
            17,
            if active { accent } else { sub },
            false,
        );
        g.text(59, y + 7, 110, names[i], 15, ink, active);
        g.hit(10, y, 163, 42, Action::Page(i));
    }
    g.fill(20, 572, 140, 1, line, 0);
    g.text(26, 586, 140, "StarIsle  0.1.0", 13, sub, false);
    g.text(219, 26, 200, names[a.page], 25, ink, true);
    g.text(
        219,
        68,
        460,
        if a.failed {
            "数据保存失败，请检查磁盘空间"
        } else {
            &a.day
        },
        14,
        if a.failed { 0xcc5641 } else { sub },
        false,
    );
    g.fill(745, 34, 139, 38, if night { 0x323941 } else { rail }, 6);
    g.text(
        760,
        40,
        25,
        if a.paused { "\u{e768}" } else { "\u{e769}" },
        15,
        accent,
        false,
    );
    g.text(
        788,
        40,
        90,
        if a.paused {
            "继续记录"
        } else {
            "暂停记录"
        },
        14,
        ink,
        false,
    );
    g.hit(745, 34, 139, 38, Action::Pause);
    match a.page {
        0 => {
            let total = a.bars.iter().sum::<u64>();
            let count = a.items.values().filter(|i| i.secs > 0).count();
            let useful = a
                .items
                .values()
                .filter(|i| i.kind == 1)
                .map(|i| i.secs)
                .sum();
            for (i, (label, value)) in [
                ("电脑使用时长", duration(total)),
                ("有益应用时长", duration(useful)),
                ("活跃应用", format!("{count} 个")),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 219 + i as i32 * 232;
                g.text(x, 117, 206, label, 14, sub, false);
                g.text(
                    x,
                    146,
                    219,
                    &value,
                    25,
                    if i == 0 { accent } else { ink },
                    true,
                );
            }
            g.fill(219, 204, 664, 1, line, 0);
            g.text(219, 219, 230, "每小时使用", 17, ink, true);
            let peak = a
                .bars
                .iter()
                .max()
                .copied()
                .unwrap_or(0)
                .max(60)
                .div_ceil(60)
                * 60;
            g.text(
                740,
                219,
                151,
                &format!(
                    "峰值 {}",
                    duration(a.bars.iter().copied().max().unwrap_or(0))
                ),
                13,
                sub,
                false,
            );
            for i in 0..24 {
                let x = 220 + 28 * i as i32;
                let n = (a.bars[i] * 88 / peak) as i32;
                g.fill(x, 263, 18, 88, line, 4);
                if n > 0 || a.bars[i] > 0 {
                    g.fill(x, 351 - n.max(3), 18, n.max(3), accent, 3)
                }
                if i % 3 == 0 {
                    g.text(x, 354, 54, &format!("{i:02}:00"), 12, sub, false)
                }
            }
            g.text(219, 395, 200, "常用应用", 17, ink, true);
            g.text(802, 396, 90, "查看全部  ›", 14, accent, false);
            g.hit(796, 390, 97, 39, Action::Page(1));
            let mut list: Vec<_> = a.items.iter().filter(|(_, i)| i.secs > 0).collect();
            list.sort_by_key(|(_, i)| std::cmp::Reverse(i.secs));
            if list.is_empty() {
                g.text(
                    220,
                    464,
                    510,
                    if a.paused {
                        "记录已暂停"
                    } else {
                        "今天还没有应用记录"
                    },
                    16,
                    sub,
                    false,
                )
            }
            for (j, (name, it)) in list.iter().take(4).enumerate() {
                let y = 439 + j as i32 * 44;
                g.text(220, y, 199, name, 14, ink, false);
                g.fill(436, y + 11, 279, 6, line, 3);
                g.fill(
                    436,
                    y + 11,
                    (279 * it.secs / total.max(1)).clamp(3, 279) as i32,
                    6,
                    accent,
                    3,
                );
                g.text(749, y, 148, &duration(it.secs), 14, sub, false);
            }
        }
        1 => {
            g.text(218, 113, 225, "应用程序", 13, sub, false);
            g.text(464, 113, 110, "分类", 13, sub, false);
            g.text(622, 113, 117, "专注属性", 13, sub, false);
            g.text(756, 113, 129, "今日时长", 13, sub, false);
            for (j, (n, i)) in a.items.iter().skip(a.offset).take(8).enumerate() {
                let y = 145 + 49 * j as i32;
                g.fill(218, y, 665, 1, line, 0);
                g.text(219, y + 10, 220, n, 15, ink, false);
                g.text(
                    464,
                    y + 10,
                    143,
                    &format!("{}  ﹀", CAT[i.cat]),
                    14,
                    accent,
                    false,
                );
                g.hit(454, y, 148, 47, Action::Category(n.clone()));
                g.text(
                    622,
                    y + 10,
                    119,
                    &format!("{}  ﹀", KIND[i.kind]),
                    14,
                    accent,
                    false,
                );
                g.hit(611, y, 124, 47, Action::Kind(n.clone()));
                g.text(756, y + 10, 134, &duration(i.secs), 14, ink, false);
            }
            g.text(370, 565, 163, "扫描已安装应用", 15, accent, false);
            g.hit(361, 556, 175, 45, Action::Scan);
            if a.items.is_empty() {
                g.text(219, 244, 300, "暂无应用", 16, sub, false)
            }
            g.text(219, 565, 125, "＋ 添加应用", 15, accent, true);
            g.hit(213, 558, 127, 41, Action::Add);
            g.text(
                677,
                565,
                194,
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
                g.text(x, 565, 36, s, 16, if ok { accent } else { line }, false);
                if ok {
                    g.hit(x - 9, 557, 43, 44, Action::Next(v))
                }
            }
        }
        _ => {
            for (y, title) in [
                (126, "外观模式"),
                (208, "强调色"),
                (290, "记录位置"),
                (372, "历史数据"),
                (454, "托盘管理"),
            ] {
                g.text(219, y, 200, title, 16, ink, true);
                g.fill(219, y + 54, 662, 1, line, 0)
            }
            g.text(
                473,
                126,
                245,
                ["跟随系统  ﹀", "浅色  ﹀", "深色  ﹀"][a.theme],
                15,
                accent,
                false,
            );
            g.hit(467, 115, 219, 51, Action::Theme);
            for (i, c) in COLORS.into_iter().enumerate() {
                let x = 474 + 50 * i as i32;
                if a.color == i {
                    g.fill(x - 4, 204, 36, 36, ink, 18);
                    g.fill(x - 2, 206, 32, 32, bg, 16)
                }
                g.fill(x, 208, 28, 28, c, 14);
                g.hit(x - 3, 205, 35, 35, Action::Color(i))
            }
            g.text(473, 290, 402, "%LOCALAPPDATA%\\StarIsle", 15, sub, false);
            g.text(
                473,
                372,
                300,
                "清空使用记录",
                15,
                if night { 0xff9584 } else { 0xbb382d },
                false,
            );
            g.hit(466, 364, 158, 46, Action::Clear);
            g.text(473, 454, 237, "彻底退出星屿", 15, accent, false);
            g.hit(466, 445, 160, 48, Action::Quit);
            g.text(
                219,
                550,
                560,
                "StarIsle  ·  GPL-3.0  ·  本地数据库",
                14,
                sub,
                false,
            );
        }
    }
    a.hits = g.hits;
    BitBlt(dc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bm);
    DeleteDC(mem);
    EndPaint(w, &ps);
}
