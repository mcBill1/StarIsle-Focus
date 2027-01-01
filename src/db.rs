use std::{
    ffi::{c_char, c_void, CStr, CString},
    ptr::null_mut,
};

#[cfg_attr(target_env = "msvc", link(name = "winsqlite3", kind = "raw-dylib"))]
extern "C" {
    fn sqlite3_open(file: *const c_char, db: *mut *mut c_void) -> i32;
    fn sqlite3_close(db: *mut c_void) -> i32;
    fn sqlite3_exec(
        db: *mut c_void,
        sql: *const c_char,
        cb: Option<
            unsafe extern "C" fn(*mut c_void, i32, *mut *mut c_char, *mut *mut c_char) -> i32,
        >,
        data: *mut c_void,
        err: *mut *mut c_char,
    ) -> i32;
}

pub struct Db(*mut c_void);
impl Drop for Db {
    fn drop(&mut self) {
        unsafe {
            sqlite3_close(self.0);
        }
    }
}
pub fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}
impl Db {
    pub fn get(&self, key: &str) -> String {
        self.run(&format!("select v from kv where k={}", q(key)))
            .and_then(|r| r.into_iter().flatten().next())
            .unwrap_or_default()
    }
    pub fn put(&self, key: &str, val: &str) -> bool {
        self.run(&format!(
            "insert or replace into kv values({},{})",
            q(key),
            q(val)
        ))
        .is_some()
    }
    pub fn new(file: &str) -> Option<Self> {
        unsafe {
            let mut db = Self(null_mut());
            let path = CString::new(file).ok()?;
            if sqlite3_open(path.as_ptr(), &mut db.0) != 0 {
                return None;
            }
            db.run("CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY,v TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS apps(name TEXT PRIMARY KEY,category INTEGER,kind INTEGER);
 CREATE TABLE IF NOT EXISTS usage(day TEXT,h INTEGER,name TEXT,sec INTEGER,PRIMARY KEY(day,h,name));")?;
            Some(db)
        }
    }
    pub fn run(&self, s: &str) -> Option<Vec<Vec<String>>> {
        unsafe {
            unsafe extern "C" fn collect(
                data: *mut c_void,
                n: i32,
                p: *mut *mut c_char,
                _: *mut *mut c_char,
            ) -> i32 {
                let rows = &mut *(data as *mut Vec<Vec<String>>);
                rows.push(
                    std::slice::from_raw_parts(p, n as usize)
                        .iter()
                        .map(|v| {
                            if v.is_null() {
                                String::new()
                            } else {
                                CStr::from_ptr(*v).to_string_lossy().into_owned()
                            }
                        })
                        .collect(),
                );
                0
            }
            let mut rows = Vec::new();
            let sql = CString::new(s).ok()?;
            let rc = sqlite3_exec(
                self.0,
                sql.as_ptr(),
                Some(collect),
                &mut rows as *mut _ as _,
                null_mut(),
            );
            if rc == 0 {
                Some(rows)
            } else {
                sqlite3_exec(self.0, c"ROLLBACK".as_ptr(), None, null_mut(), null_mut());
                None
            }
        }
    }
    pub fn read(&self, key: &str) -> usize {
        self.run(&format!("SELECT v FROM kv WHERE k={}", q(key)))
            .and_then(|r| r.first()?.first()?.parse().ok())
            .unwrap_or(0)
    }
    pub fn set(&self, key: &str, n: usize) -> bool {
        self.run(&format!(
            "INSERT OR REPLACE INTO kv VALUES({},'{n}')",
            q(key)
        ))
        .is_some()
    }
}
#[test]
fn local_store() {
    let db = Db::new(":memory:").unwrap();
    db.set("a'b", 25);
    assert_eq!(db.read("a'b"), 25);
    assert!(db
        .run("BEGIN;INSERT INTO kv VALUES('x','1');bad query;COMMIT")
        .is_none());
    assert_eq!(db.read("x"), 0);
}
