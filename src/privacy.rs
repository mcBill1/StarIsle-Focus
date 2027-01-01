use super::*;
use windows_sys::Win32::{Security::Cryptography::*, UI::Input::KeyboardAndMouse::SetFocus};

fn derive(secret: &[u16], salt: &[u8]) -> Option<[u8; 32]> {
    unsafe {
        let mut alg = null_mut();
        if BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            null_mut(),
            BCRYPT_ALG_HANDLE_HMAC_FLAG,
        ) != 0
        {
            return None;
        }
        let mut out = [0u8; 32];
        let ok = BCryptDeriveKeyPBKDF2(
            alg,
            secret.as_ptr().cast(),
            std::mem::size_of_val(secret) as _,
            salt.as_ptr(),
            salt.len() as _,
            600_000,
            out.as_mut_ptr(),
            32,
            0,
        );
        BCryptCloseAlgorithmProvider(alg, 0);
        (ok == 0).then_some(out)
    }
}
fn encoded(secret: &[u16], salt: &[u8]) -> Option<String> {
    Some(
        salt.iter()
            .chain(derive(secret, salt)?.iter())
            .map(|v| format!("{v:02x}"))
            .collect(),
    )
}
fn create(secret: &[u16]) -> Option<String> {
    let mut salt = [0; 16];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            salt.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return None;
    }
    encoded(secret, &salt)
}
fn check(secret: &[u16], s: &str) -> bool {
    if s.len() != 96 || !s.is_ascii() {
        return false;
    }
    let Ok(salt) = (0..32)
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
    else {
        return false;
    };
    let Some(computed) = encoded(secret, &salt) else {
        return false;
    };
    computed
        .bytes()
        .zip(s.bytes())
        .fold(0u8, |x, (a, b)| x | (a ^ b))
        == 0
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Open,
    Locked,
    New,
    Remove,
}
pub struct Gate {
    pub mode: Mode,
    pub message: &'static str,
    pub edits: Vec<HWND>,
    font: HFONT,
    scale: f32,
    hash: String,
    attempts: u32,
    until: Instant,
}
impl Gate {
    pub fn load(db: &Db) -> Self {
        let hash = db
            .run("select v from kv where k='password_v1'")
            .map(|v| v.into_iter().flatten().next().unwrap_or_default())
            .unwrap_or_else(|| "!".into());
        Self {
            mode: if hash.is_empty() {
                Mode::Open
            } else {
                Mode::Locked
            },
            hash,
            message: "",
            edits: vec![],
            font: null_mut(),
            scale: 1.,
            attempts: 0,
            until: Instant::now(),
        }
    }
    pub fn enabled(&self) -> bool {
        !self.hash.is_empty()
    }
    pub unsafe fn clear(&mut self) {
        for e in self.edits.drain(..) {
            SetWindowTextW(e, wide("").as_ptr());
            DestroyWindow(e);
        }
        if !self.font.is_null() {
            DeleteObject(self.font);
            self.font = null_mut()
        }
        self.message = "";
    }
    pub unsafe fn begin(&mut self, w: HWND, m: Mode) {
        self.clear();
        self.mode = m;
        if m != Mode::Open {
            // Minimized windows may have a zero-size client area.
            let s = self.scale;
            let u = |v: i32| (s * v as f32).round() as i32;
            self.font = CreateFontW(
                -u(18),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").as_ptr(),
            );
            for i in 0..if m == Mode::New { 2 } else { 1 } {
                let edit = CreateWindowExW(
                    WS_EX_CLIENTEDGE,
                    wide("EDIT").as_ptr(),
                    null_mut(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | (ES_PASSWORD | ES_AUTOHSCROLL) as u32,
                    u(312),
                    u(275 + i * 66),
                    u(296),
                    u(34),
                    w,
                    null_mut(),
                    GetModuleHandleW(null_mut()),
                    null_mut(),
                );
                SendMessageW(edit, WM_SETFONT, self.font as _, 1);
                SendMessageW(edit, 0x00c5, 128, 0);
                self.edits.push(edit);
            }
            SetFocus(self.edits[0]);
        }
        InvalidateRect(w, null_mut(), 1);
    }
    pub unsafe fn init(&mut self, w: HWND) {
        let mut r = zeroed();
        GetClientRect(w, &mut r);
        self.scale = (r.right as f32 / 920.).min(r.bottom as f32 / 640.);
        if self.enabled() {
            self.relock(w);
        }
    }
    pub unsafe fn focus(&self) {
        if let Some(&edit) = self.edits.first() {
            SetFocus(edit);
        }
    }
    pub unsafe fn relock(&mut self, w: HWND) {
        self.begin(
            w,
            if self.enabled() {
                Mode::Locked
            } else {
                Mode::Open
            },
        )
    }
    pub unsafe fn submit(&mut self, w: HWND, db: &Db) {
        if self.mode == Mode::Open {
            return;
        }
        if Instant::now() < self.until {
            self.message = "请稍后重试";
            return;
        }
        let read = |e| {
            let mut v = vec![0u16; 130];
            let n = GetWindowTextW(e, v.as_mut_ptr(), 130);
            v.truncate(n as _);
            v
        };
        let mut pass = read(self.edits[0]);
        let mut confirm = self.edits.get(1).map(|e| read(*e)).unwrap_or_default();
        self.message = if self.mode == Mode::New {
            if String::from_utf16_lossy(&pass).trim().chars().count() < 6 {
                "请至少输入 6 个字符"
            } else if pass != confirm {
                "两次输入的密码不一致"
            } else if let Some(hash) = create(&pass) {
                if db
                    .run(&format!(
                        "insert or replace into kv values('password_v1',{})",
                        q(&hash)
                    ))
                    .is_some()
                {
                    self.hash = hash;
                    ""
                } else {
                    "保存失败"
                }
            } else {
                "密码设置失败"
            }
        } else if !check(&pass, &self.hash) {
            self.attempts += 1;
            SetWindowTextW(self.edits[0], wide("").as_ptr());
            if self.attempts % 5 == 0 {
                self.until = Instant::now() + std::time::Duration::from_secs(30);
                "尝试次数过多，请稍后重试"
            } else {
                "密码不正确"
            }
        } else if self.mode == Mode::Remove {
            if db.run("delete from kv where k='password_v1'").is_some() {
                self.hash.clear();
                ""
            } else {
                "保存失败"
            }
        } else {
            ""
        };
        for u in pass.iter_mut().chain(confirm.iter_mut()) {
            std::ptr::write_volatile(u, 0)
        }
        if self.message.is_empty() {
            self.attempts = 0;
            self.begin(w, Mode::Open)
        }
    }
}
#[test]
fn password_check() {
    let pw = wide("test-example");
    let key = create(&pw).unwrap();
    assert!(check(&pw, &key));
    assert!(!check(&wide("other"), &key));
    assert!(!check(&pw, "?"));
    assert_ne!(key, create(&pw).unwrap());
}
