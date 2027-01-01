use super::*;

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) bg: u32,
    pub(super) rail: u32,
    pub(super) ink: u32,
    pub(super) sub: u32,
    pub(super) line: u32,
    pub(super) tint: u32,
    pub(super) accent: u32,
    pub(super) primary: u32,
    pub(super) field: u32,
    pub(super) night: bool,
}
impl Canvas {
    pub(super) fn center(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        size: i32,
        col: u32,
        bold: bool,
    ) {
        self.label(x, y, w, h, s, size, col, bold, DT_CENTER)
    }
    pub(super) fn right(&self, x: i32, y: i32, w: i32, s: &str, size: i32, col: u32, bold: bool) {
        self.label(x, y, w, size + 12, s, size, col, bold, DT_RIGHT)
    }
    pub(super) fn panel(&self, x: i32, y: i32, w: i32, h: i32) {
        self.fill(x, y, w, h, self.p.line, 8);
        self.fill(x + 1, y + 1, w - 2, h - 2, self.p.bg, 7);
    }
    pub(super) fn button(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        icon: &str,
        strong: bool,
        cmd: Action,
    ) {
        let p = self.p;
        let col = if strong { 0xffffff } else { p.ink };
        if strong {
            self.fill(x, y, w, h, p.primary, 7)
        } else {
            self.panel(x, y, w, h)
        }
        if icon.is_empty() {
            self.center(x, y, w, h, s, 14, col, true)
        } else {
            let start = x + ((w - s.chars().count() as i32 * 14 - 23) / 2).max(5);
            self.center(start, y, 17, h, icon, 15, col, false);
            self.label(start + 23, y, w - (start - x) - 24, h, s, 14, col, true, 0)
        }
        self.hit(x, y, w, h, cmd)
    }
    pub(super) fn select(&mut self, x: i32, y: i32, w: i32, s: &str, cmd: Action) {
        self.fill(x, y, w, 34, self.p.field, 6);
        self.label(x + 11, y, w - 34, 34, s, 14, self.p.ink, false, 0);
        self.center(x + w - 27, y, 22, 34, "\u{e70d}", 11, self.p.sub, false);
        self.hit(x, y, w, 34, cmd)
    }
    pub(super) fn tabs(
        &mut self,
        y: i32,
        labels: &[&str],
        active: usize,
        cmd: impl Fn(usize) -> Action,
    ) {
        self.fill(206, y, 686, 42, self.p.field, 8);
        let step = 680 / labels.len() as i32;
        for (j, n) in labels.iter().enumerate() {
            let x = 209 + step * j as i32;
            if j == active {
                self.fill(x, y + 3, step, 36, self.p.bg, 6)
            }
            self.center(
                x,
                y + 3,
                step,
                36,
                n,
                14,
                if j == active {
                    self.p.accent
                } else {
                    self.p.sub
                },
                j == active,
            );
            self.hit(x, y + 3, step, 36, cmd(j))
        }
    }
    pub(super) fn pager(&mut self, len: usize, offset: usize, step: usize) {
        let p = self.p;
        self.center(
            718,
            570,
            78,
            38,
            &format!("{} / {}", offset / step + 1, len.div_ceil(step).max(1)),
            14,
            p.sub,
            false,
        );
        for (x, enable, d, i) in [
            (803, offset > 0, -1, "\u{e76b}"),
            (854, offset + step < len, 1, "\u{e76c}"),
        ] {
            self.fill(x, 570, 38, 38, p.field, 6);
            self.center(
                x,
                570,
                38,
                38,
                i,
                14,
                if enable { p.ink } else { p.line },
                false,
            );
            if enable {
                self.hit(x, 570, 38, 38, Action::Next(d * step as i32))
            }
        }
    }
    pub(super) fn meter(&self, x: i32, y: i32, w: i32, val: u64, total: u64, col: u32) {
        self.fill(x, y, w, 6, self.p.field, 3);
        if val > 0 {
            self.fill(
                x,
                y,
                (w as u64 * val / total.max(1)).clamp(4, w as u64) as i32,
                6,
                col,
                3,
            );
        }
    }
    pub(super) fn shell(&mut self, a: &App) {
        let p = self.p;
        self.fill(0, 0, 174, 760, p.rail, 0);
        self.fill(173, 0, 1, 760, p.line, 0);
        unsafe {
            DrawIconEx(
                self.dc,
                self.u(22),
                self.u(26),
                a.icon,
                self.u(34),
                self.u(34),
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
        self.text(66, 17, 93, "星屿", 20, p.ink, true);
        self.text(67, 40, 91, "StarIsle", 12, p.sub, false);
        for (i, y, icon) in [
            (0, 102, "\u{e80f}"),
            (1, 149, "\u{e71d}"),
            (3, 196, "\u{e916}"),
            (4, 243, "\u{e734}"),
            (5, 290, "\u{e9d2}"),
            (6, 337, "\u{e774}"),
            (2, 520, "\u{e713}"),
        ] {
            let active = i == a.page;
            if active {
                self.fill(12, y, 149, 41, p.tint, 7);
            }
            let col = if active { p.accent } else { p.ink };
            self.center(
                23,
                y,
                26,
                41,
                icon,
                17,
                if active { col } else { p.sub },
                false,
            );
            self.label(60, y, 98, 41, PAGES[i], 15, col, active, 0);
            self.hit(12, y, 149, 41, Action::Page(i));
        }
        if a.gate.enabled() {
            self.center(23, 470, 26, 41, "\u{e72e}", 17, p.sub, false);
            self.text(60, 477, 99, "锁定星屿", 15, p.ink, false);
            self.hit(12, 470, 149, 41, Action::Lock)
        }
        self.fill(21, 576, 131, 1, p.line, 0);
        self.fill(27, 601, 8, 8, if a.paused { 0xec9b43 } else { 0x25b998 }, 4);
        self.text(
            46,
            592,
            106,
            if a.paused {
                "已暂停"
            } else {
                "正在记录"
            },
            13,
            p.sub,
            false,
        );
        self.text(205, 23, 177, PAGES[a.page], 24, p.ink, true);
        if a.page == 0 {
            self.text(333, 31, 203, &a.day.replace("-", " / "), 14, p.sub, false)
        }
        self.button(
            775,
            24,
            117,
            36,
            if a.paused {
                "继续记录"
            } else {
                "暂停记录"
            },
            if a.paused { "\u{e768}" } else { "\u{e769}" },
            false,
            Action::Pause,
        );
    }
}
