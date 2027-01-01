use super::*;
use prompt::{ask, confirm, note};
use serde_json::{json, Value};
use std::io::{Read, Write};
use windows_sys::Win32::System::Registry::*;
const CHROME: &str = "chrome-extension://jdbhllchbfjfopglceobglhpfohomghp/";
const FIREFOX: &str = "focus@starisle.local";
const HOST: &str = "org.starisle.focus";
pub const BROWSERS: [&str; 3] = ["Chrome", "Edge", "Firefox"];
fn domain_ok(d: &str) -> bool {
    !d.is_empty()
        && d.len() <= 253
        && d.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}
fn response(db: &Db, msg: Value, active: bool) -> Value {
    let domain = msg["domain"].as_str().unwrap_or("");
    if !active || !domain_ok(domain) || db.read("pause") != 0 {
        return json!({"enabled":false});
    }
    let (day, h) = date();
    let mut rules = Vec::new();
    let mut skip = false;
    for r in db
        .run(&format!(
            "select path,mode from rules where domain={}",
            q(domain)
        ))
        .unwrap_or_default()
    {
        if r[0] == "/" && r[1] == "skip" {
            skip = true
        }
        rules.push(json!({"path":r[0],"mode":r[1]}));
    }
    if !skip && msg["seconds"].as_u64() == Some(15) {
        let d = q(&day);
        let n = q(domain);
        db.run(&format!("begin;insert or ignore into sites values({d},{h},{n},0);update sites set sec=sec+15 where day={d} and h={h} and domain={n};commit;"));
    }
    json!({"enabled":true,"rules":rules})
}
pub fn native() -> bool {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !args.iter().any(|s| s == CHROME || s == FIREFOX) {
        return false;
    }
    let mut input = std::io::stdin().lock();
    let mut header = [0; 4];
    if input.read_exact(&mut header).is_err() {
        return true;
    }
    let n = u32::from_le_bytes(header);
    if n > 4096 {
        return true;
    }
    let mut bytes = vec![0; n as usize];
    if input.read_exact(&mut bytes).is_err() {
        return true;
    }
    let active = unsafe { !FindWindowW(wide("StarIsle.Focus.App").as_ptr(), null_mut()).is_null() };
    let body = if active {
        Db::new(&data_dir().join("local.db").to_string_lossy())
            .map(|db| {
                response(
                    &db,
                    serde_json::from_slice(&bytes).unwrap_or_default(),
                    !watch::idle(db.read("idle")),
                )
            })
            .unwrap_or_default()
    } else {
        json!({"enabled":false})
    }
    .to_string();
    let mut out = std::io::stdout().lock();
    let _ = out
        .write_all(&(body.len() as u32).to_le_bytes())
        .and_then(|_| out.write_all(body.as_bytes()));
    true
}
fn files(dir: &std::path::Path, i: usize) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut ext = json!({"manifest_version":3,"name":"星屿 StarIsle","version":env!("CARGO_PKG_VERSION"),"permissions":["nativeMessaging"],"host_permissions":["http://*/*","https://*/*"],"content_scripts":[{"matches":["http://*/*","https://*/*"],"js":["content.js"]}]});
    let mut host = json!({"name":HOST,"description":"StarIsle","type":"stdio","path":std::env::current_exe()?});
    if i == 2 {
        ext["background"] = json!({"scripts":["background.js"]});
        ext["browser_specific_settings"] =
            json!({"gecko":{"id":FIREFOX,"data_collection_permissions":{"required":["none"]}}});
        host["allowed_extensions"] = json!([FIREFOX]);
    } else {
        ext["background"] = json!({"service_worker":"background.js"});
        ext["key"]=json!("MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAszfB2zW3c3m1VlpgoDA8AT06PDGB1PlFqn7VS23r/6v4v9/VDRfPSwtVMTBnnjUAC1F17nOmQOGZ8H6Fyuyz12QezlBi0uO/tZ33+KZdHOgib50Mbh/5MbS0rk+L7BtwFiKvfFR6Gbwr0IhwQS48QEtgNKnu6p1eov4HgAm/4Kbt4sUK67ppH/NgXMVooiLIkBLf2POP+rsuDcsL/RXHnGd3rqUD1s+uzTmBQr6kLisK5HsSRjaibn2ZWu/pbNwzYp+PmWgblEpAqjWuORf2SAKLVFyPxkXKfCM2m8cSiHBBX9s3dYq4pkJE3n92DhY9Dry52Znd8EWJZOQUTYw+HQIDAQAB");
        host["allowed_origins"] = json!([CHROME]);
    }
    let src = dir.join("extension");
    std::fs::create_dir_all(&src)?;
    std::fs::write(src.join("manifest.json"), ext.to_string())?;
    std::fs::write(
        src.join("content.js"),
        include_str!("../extension/content.js"),
    )?;
    std::fs::write(
        src.join("background.js"),
        include_str!("../extension/background.js"),
    )?;
    std::fs::write(dir.join("host.json"), host.to_string())
}
pub unsafe fn action(w: HWND, a: &mut App, k: usize) {
    if k < 3 {
        let Some(choice) = menu(w, &["授权并导出扩展", "断开连接"]) else {
            return;
        };
        let dir = data_dir().join(BROWSERS[k]);
        let root = [r"Google\Chrome", r"Microsoft\Edge", "Mozilla"][k];
        let key = wide(&format!(r"Software\{root}\NativeMessagingHosts\{HOST}"));
        if choice == 1 {
            if confirm(w, "断开此浏览器的连接？请同时在浏览器扩展管理页移除扩展。")
            {
                RegDeleteKeyW(HKEY_CURRENT_USER, key.as_ptr());
            }
            return;
        }
        if !confirm(
            w,
            &format!(
                "允许 {} 的星屿扩展连接此程序？仅统计前台域名和使用时间。仍需在浏览器中手动授权。",
                BROWSERS[k]
            ),
        ) {
            return;
        }
        let path = wide(&dir.join("host.json").to_string_lossy());
        if files(&dir, k).is_err()
            || RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                null_mut(),
                REG_SZ,
                path.as_ptr().cast(),
                (path.len() * 2) as _,
            ) != 0
        {
            note(w, "注册失败");
            return;
        }
        ShellExecuteW(
            w,
            wide("open").as_ptr(),
            wide(&dir.to_string_lossy()).as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOW,
        );
        note(
            w,
            if k == 2 {
                "在 about:debugging 中临时加载 extension 目录的 manifest.json。"
            } else {
                "在扩展管理页启用开发者模式，加载刚打开目录中的 extension 文件夹。"
            },
        );
    } else if k == 3 {
        let Some(input) = ask(w, "域名及可选路径前缀", "example.com/", false) else {
            return;
        };
        let (domain, path) = input.split_once('/').unwrap_or((&input, ""));
        let d = domain.to_ascii_lowercase();
        if !domain_ok(&d) || path.contains(['?', '#']) {
            note(w, "请填写域名及路径，不含协议、查询或锚点。");
            return;
        }
        if let Some(i) = menu(w, &["拦截", "不记录", "允许（例外）", "删除规则"]) {
            let d = q(&d);
            let p = q(&format!("/{path}"));
            let sql = if i == 3 {
                format!("delete from rules where domain={d} and path={p}")
            } else {
                format!(
                    "insert or replace into rules values({d},{p},'{}')",
                    ["block", "skip", "allow"][i]
                )
            };
            a.failed = a.db.run(&sql).is_none()
        }
    } else {
        let Some(rows) =
            a.db.run("select domain,path,mode from rules order by domain,path")
        else {
            return;
        };
        let labels: Vec<_> = rows
            .iter()
            .map(|r| format!("{}{}   {}", r[0], r[1], r[2]))
            .collect();
        if rows.is_empty() {
            note(w, "暂无网站规则");
            return;
        }
        if let Some(i) = menu(w, &labels.iter().map(String::as_str).collect::<Vec<_>>()) {
            if confirm(w, "删除此规则？") {
                a.db.run(&format!(
                    "delete from rules where domain={} and path={}",
                    q(&rows[i][0]),
                    q(&rows[i][1])
                ));
            }
        }
    }
}
#[test]
fn export_manifests() {
    let root = std::env::temp_dir().join(format!("StarIsleManifest-{}", std::process::id()));
    for (i, name) in BROWSERS.iter().enumerate() {
        let dir = root.join(name);
        files(&dir, i).unwrap();
        let read = |file: &str| {
            serde_json::from_slice::<Value>(&std::fs::read(dir.join(file)).unwrap()).unwrap()
        };
        let host = read("host.json");
        let ext = read("extension/manifest.json");
        assert_eq!(ext["manifest_version"], 3);
        if i == 2 {
            assert_eq!(host["allowed_extensions"][0], FIREFOX);
            assert_eq!(ext["background"]["scripts"][0], "background.js");
        } else {
            assert_eq!(host["allowed_origins"][0], CHROME);
            assert_eq!(ext["background"]["service_worker"], "background.js");
        }
    }
}
#[test]
fn privacy() {
    let a = App::load(Db::new(":memory:").unwrap(), null_mut());
    let msg = json!({"domain":"example.com","seconds":15});
    response(&a.db, msg.clone(), true);
    response(&a.db, msg.clone(), false);
    a.db.run("insert into rules values('example.com','/','skip')");
    response(&a.db, msg, true);
    assert!(!domain_ok("https://example.com/?private"));
    assert_eq!(a.db.run("select sum(sec) from sites").unwrap()[0][0], "15");
}
