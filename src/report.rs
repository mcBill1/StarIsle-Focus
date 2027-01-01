use super::*;
use prompt::{ask, confirm, note};

pub const VIEWS: [&str; 6] = ["应用排行", "分类", "专注属性", "任务", "网站", "日历"];
pub const PERIODS: [&str; 7] = ["今天", "昨天", "本周", "本月", "今年", "自定义", "近 12 周"];
#[derive(Default)]
pub struct Report {
    pub period: usize,
    pub view: usize,
    pub from: String,
    pub to: String,
}
impl Report {
    pub fn bounds(&self, db: &Db, day: &str) -> (String, String) {
        let d = q(day);
        let mut end = day.to_string();
        let start = match self.period {
            1 => format!("date({d},'-1 day')"),
            2 => format!("date({d},'-6 days','weekday 1')"),
            3 => format!("date({d},'start of month')"),
            4 => format!("date({d},'start of year')"),
            5 => return (self.from.clone(), self.to.clone()),
            6 => format!("date({d},'-83 days')"),
            _ => d,
        };
        let start = db.run(&format!("select {start}")).unwrap()[0][0].clone();
        if self.period == 1 {
            end = start.clone()
        }
        (start, end)
    }
    pub fn rows(&self, a: &App) -> Vec<(String, u64, u64)> {
        let (start, end) = self.bounds(&a.db, &a.day);
        let (s, e) = (q(&start), q(&end));
        let (name, table, cond) = match self.view {
            1 => (
                "coalesce(category,0)",
                "usage u left join apps a using(name)",
                "name<>''",
            ),
            2 => (
                "coalesce(kind,0)",
                "usage u left join apps a using(name)",
                "name<>''",
            ),
            3 => (
                "case when task='' then '未命名任务' else task end",
                "tasks",
                "1",
            ),
            4 => ("domain", "sites", "1"),
            5 => ("day", "usage", "name=''"),
            _ => ("name", "usage", "name<>''"),
        };
        let order = if self.view == 5 { "1 desc" } else { "2 desc,1" };
        let sql=format!("select {name},sum(case when day>={s} then sec else 0 end),sum(case when day<{s} then sec else 0 end) from {table} where {cond} and day between date({s},printf('-%d days',julianday({e})-julianday({s})+1)) and {e} group by 1 order by {order}");
        a.db.run(&sql)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|r| {
                let id = r[0].parse::<usize>().unwrap_or(0);
                let label = match self.view {
                    1 => a.categories.get(id).cloned().unwrap_or_default(),
                    2 => KIND[id % 4].into(),
                    5 if r[0] < start => return None,
                    _ => r[0].clone(),
                };
                Some((label, r[1].parse().unwrap_or(0), r[2].parse().unwrap_or(0)))
            })
            .collect()
    }
}
fn clear_range(db: &Db, start: &str, end: &str, h1: u8, h2: u8) -> bool {
    let cond = format!(
        "day between {} and {} and h between {h1} and {h2}",
        q(start),
        q(end)
    );
    db.run(&format!(
        "BEGIN;delete from usage where {cond};delete from sites where {cond};COMMIT;"
    ))
    .is_some()
}
#[test]
fn partial_clear() {
    let a = App::load(Db::new(":memory:").unwrap(), null_mut());
    a.db.run("insert into usage values('today',1,'a',10),('today',2,'a',20);insert into sites values('today',1,'a',15)");
    assert!(clear_range(&a.db, "today", "today", 1, 1));
    assert_eq!(a.db.run("select sum(sec) from usage").unwrap()[0][0], "20");
    assert!(a.db.run("select * from sites").unwrap().is_empty());
}
fn csv_field(n: &str) -> String {
    let prefix = if n.trim_start().starts_with(['+', '-', '=', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", n.replace('"', "\"\""))
}
pub fn prune(db: &Db, day: &str) {
    let n = db.read("retention");
    if n > 0 {
        let cond = format!("day < date({},'-{} days')", q(day), n - 1);
        db.run(&format!("BEGIN; delete from usage where {cond};delete from sites where {cond};delete from tasks where {cond};COMMIT;"));
    }
}
pub unsafe fn action(w: HWND, a: &mut App, k: usize) {
    a.flush();
    match k {
        0 => {
            if let Some(i) = menu(w, &PERIODS) {
                if i == 5 {
                    let Some(s) = ask(w, "开始日期  YYYY-MM-DD", &a.day, false) else {
                        return;
                    };
                    let Some(e) = ask(w, "结束日期  YYYY-MM-DD", &a.day, false) else {
                        return;
                    };
                    for n in [&s, &e] {
                        if a.db
                            .run(&format!("select date({},'+0 days')", q(n)))
                            .is_none_or(|r| &r[0][0] != n)
                            || s > e
                            || e > a.day
                        {
                            note(w, "日期无效或超出范围");
                            return;
                        }
                    }
                    a.report.from = s;
                    a.report.to = e;
                }
                a.report.period = i;
                a.offset = 0;
            }
        }
        1..=6 => {
            if k == 6 && a.report.period == 0 {
                a.report.period = 6
            } else if k != 6 && a.report.view == 5 && a.report.period == 6 {
                a.report.period = 0
            }
            a.report.view = k - 1;
            a.offset = 0;
        }
        7 | 8 => {
            let Some(path) = pick_file(
                w,
                if k == 7 {
                    "CSV\0*.csv\0"
                } else {
                    "JSON\0*.json\0"
                },
                true,
            ) else {
                return;
            };
            let rows = a.report.rows(a);
            let (start, end) = a.report.bounds(&a.db, &a.day);
            let data = if k == 7 {
                let mut s = String::from("\u{feff}开始,结束,名称,本期分钟,上期分钟\r\n");
                for (name, v, p) in rows {
                    s += &format!(
                        "{start},{end},{},{:.2},{:.2}\r\n",
                        csv_field(&name),
                        v as f64 / 60.,
                        p as f64 / 60.
                    );
                }
                s
            } else {
                let values:Vec<_>=rows.into_iter().map(|(n,v,p)|serde_json::json!({"name":n,"minutes":v as f64/60.0,"previous_minutes":p as f64/60.0})).collect();
                serde_json::json!({"start":start,"end":end,"view":VIEWS[a.report.view],"rows":values}).to_string()
            };
            if std::fs::write(&path, data).is_err() {
                note(w, "无法写入文件")
            }
        }
        9 => {
            let (start, end) = a.report.bounds(&a.db, &a.day);
            let Some(hours) = ask(w, "清除每天的小时范围（含首尾）", "0-23", false)
            else {
                return;
            };
            let Some((h1, h2)) = hours
                .split_once('-')
                .and_then(|(s, e)| Some((s.parse::<u8>().ok()?, e.parse::<u8>().ok()?)))
            else {
                return;
            };
            if h1 > h2 || h2 > 23 {
                note(w, "小时范围无效");
                return;
            }
            if confirm(
                w,
                &format!("永久清除 {start} 至 {end} 每天 {h1}:00 至 {h2}:59 的应用、网站统计？"),
            ) {
                if !clear_range(&a.db, &start, &end, h1, h2) {
                    note(w, "清除失败");
                    return;
                }
                if a.day >= start && a.day <= end {
                    a.bars = [0; 24];
                    for i in a.items.values_mut() {
                        i.secs = 0
                    }
                    for row in
                        a.db.run(&format!(
                            "select h,name,sec from usage where day={}",
                            q(&a.day)
                        ))
                        .unwrap_or_default()
                    {
                        let t = row[2].parse().unwrap_or(0);
                        if row[1].is_empty() {
                            a.bars[row[0].parse::<usize>().unwrap_or(0) % 24] = t
                        } else {
                            a.ensure(&row[1]).secs += t
                        }
                    }
                }
            }
        }
        10 => {
            if let Some(n) = menu(w, &["永久保留", "30 天", "90 天", "365 天"]) {
                if n == 0
                    || confirm(
                        w,
                        "立即清除保留期以外的使用记录、网站和任务明细？成长记录会保留。",
                    )
                {
                    a.db.set("retention", [0, 30, 90, 365][n]);
                    prune(&a.db, &a.day)
                }
            }
        }
        _ => {}
    }
}
#[test]
fn ranges() {
    let mut a = App::load(Db::new(":memory:").unwrap(), null_mut());
    a.day = "2026-01-01".into();
    a.db.run("insert into usage values('2025-12-31',1,'test',60),('2026-01-01',1,'test',120)");
    assert_eq!(a.report.rows(&a), vec![("test".into(), 120, 60)]);
    a.report.period = 2;
    assert_eq!(a.report.bounds(&a.db, &a.day).0, "2025-12-29");
    assert_eq!(csv_field("=1"), "\"'=1\"");
}
