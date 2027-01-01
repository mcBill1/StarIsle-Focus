use super::*;
use prompt::{ask, note};
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u16, module: HINSTANCE, flags: u32) -> i32;
}
pub const MODES: [&str; 4] = ["番茄钟", "正计时", "倒计时", "循环专注"];
pub struct Clock {
    pub mode: usize,
    pub target: u64,
    pub elapsed: u64,
    pub rounds: u64,
    pub rest: bool,
    pub running: bool,
    pub task: String,
    pub today: u64,
    pub leaves: u64,
    pub goal: u64,
    pub mini: HWND,
    pub sound: String,
    pub cooldown: Option<Instant>,
    pub done: bool,
    pub last_saved: u64,
}
impl Clock {
    pub fn new(db: &Db, d: &str) -> Self {
        db.run("CREATE TABLE IF NOT EXISTS focus(day TEXT PRIMARY KEY,sec INTEGER,leaves INTEGER,met INTEGER); CREATE TABLE IF NOT EXISTS tasks(day TEXT,task TEXT,sec INTEGER,PRIMARY KEY(day,task));");
        let mut c = Self {
            mode: db.read("mode") % 4,
            target: db.read("target") as u64,
            elapsed: 0,
            rounds: 0,
            rest: false,
            running: false,
            task: db.get("task"),
            today: 0,
            leaves: 0,
            goal: db.read("goal") as u64,
            mini: null_mut(),
            sound: String::new(),
            cooldown: None,
            done: false,
            last_saved: 0,
        };
        if c.target == 0 {
            c.target = 25
        }
        if c.goal == 0 {
            c.goal = 120
        }
        if let Some(row) = db
            .run(&format!("select sec,leaves from focus where day={}", q(d)))
            .and_then(|v| v.into_iter().next())
        {
            c.today = row[0].parse().unwrap_or(0);
            c.leaves = row[1].parse().unwrap_or(0);
        }
        c.last_saved = c.today;
        c
    }
    pub fn save(&mut self, db: &Db, d: &str) -> bool {
        let add = self.today.saturating_sub(self.last_saved);
        let day = q(d);
        let mut sql=format!("BEGIN; insert or replace into focus values({day},{},{},max(coalesce((select met from focus where day={day}),0),{}));",self.today,self.leaves,(self.today>=self.goal*60) as i32);
        if add > 0 {
            let n = q(&self.task);
            sql+=&format!("insert or ignore into tasks values({day},{n},0);update tasks set sec=sec+{add} where day={day} and task={n};");
        }
        if db.run(&(sql + "COMMIT;")).is_some() {
            self.last_saved = self.today;
            true
        } else {
            false
        }
    }
    pub fn reset(&mut self) {
        self.running = false;
        self.elapsed = 0;
        self.rounds = 0;
        self.rest = false;
        self.done = false;
        self.play(false)
    }
    pub fn span(&self) -> u64 {
        if self.rest {
            300
        } else {
            self.target * 60
        }
    }
    pub fn label(&self) -> String {
        ui::duration(if self.mode == 1 {
            self.elapsed
        } else {
            self.span().saturating_sub(self.elapsed)
        })
    }
    pub fn state(&self) -> &'static str {
        if self.done {
            "已完成"
        } else if self.rest {
            "休息"
        } else if self.running {
            "专注中"
        } else if self.elapsed > 0 {
            "已暂停"
        } else {
            "准备开始"
        }
    }
    pub fn tick(&mut self, t: u64) -> bool {
        if !self.running {
            return false;
        }
        let old = self.label();
        let t = if self.mode == 1 {
            t
        } else {
            t.min(self.span().saturating_sub(self.elapsed))
        };
        if !self.rest {
            self.today += t
        }
        self.elapsed += t;
        if self.mode != 1 && self.elapsed >= self.span() {
            if !self.rest {
                self.rounds += 1;
            }
            if self.mode == 3 || (self.mode == 0 && self.rounds < 4) {
                self.rest = !self.rest;
                self.elapsed = 0;
            } else {
                self.running = false;
                self.done = true
            }
            self.play(self.running && !self.rest);
            return true;
        }
        old != self.label()
    }
    fn play(&self, on: bool) {
        unsafe {
            if !on || self.sound.is_empty() {
                PlaySoundW(std::ptr::null(), null_mut(), 0);
            } else {
                PlaySoundW(wide(&self.sound).as_ptr(), null_mut(), 0x2000b);
            }
        }
    }
    pub unsafe fn refresh(&self) {
        if !self.mini.is_null() {
            SetWindowTextW(
                self.mini,
                wide(&format!("星屿    {}   {}", self.state(), self.label())).as_ptr(),
            );
            if self.done {
                ShowWindow(self.mini, SW_SHOWNOACTIVATE);
            }
        }
    }
    pub unsafe fn toggle_mini(&mut self) {
        if !self.mini.is_null() {
            DestroyWindow(self.mini);
            self.mini = null_mut();
            return;
        }
        self.mini = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            null_mut(),
            WS_POPUP | WS_CAPTION | WS_VISIBLE,
            32,
            48,
            (245 * GetDpiForSystem() / 96) as i32,
            GetSystemMetrics(SM_CYSMCAPTION) + 4,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        self.refresh()
    }
}
fn noise() -> Option<String> {
    use std::io::Write;
    let path = data_dir().join("sea.wav");
    let mut f = std::fs::File::create(&path).ok()?;
    let n = 22050u32 * 12;
    f.write_all(b"RIFF").ok()?;
    f.write_all(&(36 + n).to_le_bytes()).ok()?;
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x22\x56\0\0\x22\x56\0\0\x01\0\x08\0data")
        .ok()?;
    f.write_all(&n.to_le_bytes()).ok()?;
    let mut s = 31u32;
    let mut v = 0i32;
    let samples: Vec<_> = (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            v = (v * 15 + (s >> 24) as i32 - 128) / 16;
            (128 + v / 2) as u8
        })
        .collect();
    f.write_all(&samples).ok()?;
    Some(path.to_string_lossy().into())
}
pub unsafe fn action(w: HWND, a: &mut App, k: usize) {
    let c = &mut a.clock;
    if !c.save(&a.db, &a.day) {
        a.failed = true;
        return;
    }
    match k {
        0..=3 => {
            c.reset();
            c.mode = k;
            a.db.set("mode", k);
        }
        4 => {
            if a.paused && !c.running {
                note(w, "请先继续记录");
                return;
            }
            if c.done {
                c.reset()
            }
            c.running = !c.running;
            c.play(c.running && !c.rest);
            a.last = Instant::now();
        }
        5 => c.reset(),
        6 => {
            if let Some(name) = ask(w, "当前任务", &c.task, false) {
                c.task = name.chars().take(64).collect();
                a.db.put("task", &c.task);
            }
        }
        7 | 8 => {
            if let Some(n) = ask(
                w,
                if k == 7 {
                    "每轮专注分钟数（1 至 720）"
                } else {
                    "每日专注目标（分钟）"
                },
                &if k == 7 { c.target } else { c.goal }.to_string(),
                false,
            ) {
                if let Ok(n @ 1..=720) = n.parse::<u64>() {
                    if k == 7 {
                        c.reset();
                        c.target = n;
                        a.db.set("target", n as usize);
                    } else {
                        c.goal = n;
                        a.db.set("goal", n as usize);
                        c.save(&a.db, &a.day);
                    }
                } else {
                    note(w, "请输入 1 到 720 的整数")
                }
            }
        }
        9 => c.toggle_mini(),
        10 => {
            if let Some(i) = menu(w, &["静音", "海风噪声", "本地 WAV 文件"]) {
                let path = match i {
                    0 => Some(String::new()),
                    1 => noise(),
                    _ => crate::pick_file(w, "WAV\0*.wav\0", false),
                };
                if let Some(p) = path {
                    c.sound = p;
                    c.play(c.running && !c.rest)
                }
            }
        }
        _ => {}
    }
    c.refresh()
}
#[test]
fn cycle_and_pause() {
    let db = Db::new(":memory:").unwrap();
    let mut c = Clock::new(&db, "today");
    c.target = 1;
    c.mode = 3;
    c.running = true;
    c.tick(60);
    assert!(c.rest);
    c.tick(300);
    assert!(!c.rest);
    assert_eq!(c.today, 60);
    c.running = false;
    c.tick(80);
    assert!(c.save(&db, "today"));
    assert!(c.save(&db, "today"));
    assert_eq!(db.run("select sec from tasks").unwrap()[0][0], "60");
}
