use super::*;
impl Canvas {
    pub(super) fn overview(&mut self, a: &App) {
        let p = self.p;
        let total = a.bars.iter().sum::<u64>();
        let useful = a
            .items
            .values()
            .filter(|i| i.kind == 1)
            .map(|i| i.secs)
            .sum::<u64>();
        self.scene(174, 83, 755, 132, a.sky);
        self.text(206, 104, 219, "电脑使用时长", 14, 0xc8e4ed, false);
        self.text(205, 132, 230, &duration(total), 36, 0xffffff, true);
        self.text(451, 104, 180, "有益应用时长", 14, 0xc8e4ed, false);
        self.text(450, 132, 194, &duration(useful), 31, 0xffffff, true);
        self.text(206, 237, 170, "每小时使用", 17, p.ink, true);
        let peak = *a.bars.iter().max().unwrap();
        let scale = peak.max(1).div_ceil(600) * 600;
        self.right(
            583,
            239,
            304,
            &format!("峰值   {}", duration(peak)),
            14,
            p.sub,
            false,
        );
        for i in 0..=2 {
            let y = 290 + i * 43;
            self.fill(206, y, 631, 1, p.line, 0);
            self.right(
                837,
                y - 12,
                55,
                &duration((2 - i) as u64 * scale / 2),
                12,
                p.sub,
                false,
            );
        }
        for (i, t) in a.bars.iter().enumerate() {
            let x = 211 + i as i32 * 26;
            if *t > 0 {
                let h = (86 * t / scale).max(3) as i32;
                self.fill(
                    x,
                    376 - h,
                    16,
                    h,
                    if *t == peak {
                        p.accent
                    } else if p.night {
                        0x608ca4
                    } else {
                        0x8cb4c6
                    },
                    3,
                )
            }
            if i % 3 == 0 {
                self.text(x - 3, 382, 50, &format!("{i:02}:00"), 12, p.sub, false)
            }
        }
        self.text(206, 420, 190, "常用应用", 17, p.ink, true);
        self.button(
            772,
            415,
            120,
            35,
            "全部应用",
            "\u{e71d}",
            false,
            Action::Page(1),
        );
        let mut list: Vec<_> = a.items.iter().filter(|(_, v)| v.secs > 0).collect();
        list.sort_by_key(|(_, v)| std::cmp::Reverse(v.secs));
        if list.is_empty() {
            self.center(
                206,
                481,
                681,
                56,
                if a.paused {
                    "记录已暂停"
                } else {
                    "今天还没有使用记录"
                },
                15,
                p.sub,
                false,
            );
        }
        for (j, (n, i)) in list.iter().take(4).enumerate() {
            let y = 461 + j as i32 * 40;
            self.text(207, y, 166, n.trim_end_matches(".exe"), 15, p.ink, true);
            self.text(385, y, 116, &a.categories[i.cat], 14, p.sub, false);
            self.meter(
                508,
                y + 11,
                247,
                i.secs,
                total,
                match i.kind {
                    1 => 0x32b49a,
                    2 => 0xe48854,
                    _ => p.accent,
                },
            );
            self.right(757, y, 133, &duration(i.secs), 15, p.ink, true)
        }
    }
    pub(super) fn apps(&mut self, a: &App) {
        let p = self.p;
        self.button(206, 88, 134, 38, "添加应用", "\u{e710}", true, Action::Add);
        self.button(
            352,
            88,
            168,
            38,
            "扫描已安装应用",
            "\u{e721}",
            false,
            Action::Scan,
        );
        self.right(
            589,
            94,
            300,
            &format!("共 {} 个应用", a.items.len()),
            14,
            p.sub,
            false,
        );
        for (x, t) in [
            (207, "应用程序"),
            (397, "分类"),
            (526, "专注属性"),
            (636, "使用限制"),
        ] {
            self.text(x, 145, 122, t, 13, p.sub, false)
        }
        self.right(784, 145, 106, "今日时长", 13, p.sub, false);
        self.fill(206, 177, 685, 1, p.line, 0);
        for (j, (n, i)) in a.items.iter().skip(a.offset).take(8).enumerate() {
            let y = 184 + 46 * j as i32;
            self.text(208, y + 4, 166, n, 14, p.ink, true);
            self.select(
                385,
                y,
                122,
                &a.categories[i.cat],
                Action::Category(n.clone()),
            );
            self.select(515, y, 101, KIND[i.kind], Action::Kind(n.clone()));
            self.select(624, y, 151, &i.rule.label(), Action::Rule(n.clone()));
            self.right(777, y + 4, 113, &duration(i.secs), 14, p.ink, false);
        }
        if a.items.is_empty() {
            self.center(206, 270, 685, 60, "暂无应用", 16, p.sub, false)
        }
        self.pager(a.items.len(), a.offset, 8)
    }
    pub(super) fn focus(&mut self, a: &App) {
        let c = &a.clock;
        let p = self.p;
        self.tabs(94, &focus::MODES, c.mode, Action::Focus);
        self.scene(174, 162, 755, 246, a.sky);
        self.text(
            207,
            186,
            437,
            if c.task.is_empty() {
                "未命名任务"
            } else {
                &c.task
            },
            18,
            0xeffaff,
            true,
        );
        self.button(
            759,
            182,
            123,
            37,
            "编辑任务",
            "\u{e70f}",
            false,
            Action::Focus(6),
        );
        self.text(202, 225, 452, &c.label(), 62, 0xffffff, true);
        self.text(
            209,
            324,
            424,
            &format!("{}      已完成 {} 轮", c.state(), c.rounds),
            16,
            0xc4e4eb,
            false,
        );
        let span = if c.mode == 1 { c.goal * 60 } else { c.span() };
        self.fill(174, 404, 756, 4, 0x264356, 0);
        if c.elapsed > 0 {
            self.fill(
                174,
                404,
                (756 * c.elapsed / span).min(756) as i32,
                4,
                0x68e1be,
                0,
            )
        }
        self.button(
            206,
            432,
            168,
            46,
            if c.running {
                "暂停计时"
            } else if c.elapsed > 0 && !c.done {
                "继续计时"
            } else {
                "开始专注"
            },
            if c.running { "\u{e769}" } else { "\u{e768}" },
            true,
            Action::Focus(4),
        );
        self.button(
            387,
            432,
            100,
            46,
            "重置",
            "\u{e72c}",
            false,
            Action::Focus(5),
        );
        self.button(
            565,
            432,
            141,
            46,
            if c.mini.is_null() {
                "迷你浮窗"
            } else {
                "关闭浮窗"
            },
            "\u{e8a7}",
            false,
            Action::Focus(9),
        );
        self.button(
            718,
            432,
            174,
            46,
            if c.sound.is_empty() {
                "声音已关闭"
            } else {
                "声音已开启"
            },
            if c.sound.is_empty() {
                "\u{e74f}"
            } else {
                "\u{e767}"
            },
            false,
            Action::Focus(10),
        );
        self.fill(206, 510, 685, 1, p.line, 0);
        self.text(207, 544, 148, "今日专注", 15, p.sub, false);
        self.text(320, 537, 193, &duration(c.today), 23, p.ink, true);
        if c.mode != 1 {
            self.text(612, 544, 111, "单轮时长", 15, p.sub, false);
            self.select(717, 540, 175, &duration(c.target * 60), Action::Focus(7))
        }
    }
}
