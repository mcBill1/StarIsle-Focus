use super::*;
use prompt::{ask, confirm, note};
use serde_json::{json, Value};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::*;
pub type Task = std::thread::JoinHandle<Option<Vec<(String, usize)>>>;
fn protect(bytes: &[u8], enc: bool) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as _,
            pbData: bytes.as_ptr() as _,
        };
        let mut out = zeroed();
        let ok = if enc {
            CryptProtectData(
                &input,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return None;
        }
        let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let result = bytes.to_vec();
        bytes.fill(0);
        LocalFree(out.pbData.cast());
        Some(result)
    }
}
fn endpoint(url: &str) -> bool {
    if url.contains(['"', '\\', '@', '#', '?'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    if let Some(s) = url.strip_prefix("https://") {
        return !s.starts_with('/') && !s.is_empty();
    }
    let Some(s) = url.strip_prefix("http://") else {
        return false;
    };
    let host = s
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1")
}
fn parse(response: &[u8], names: &[String]) -> Option<Vec<(String, usize)>> {
    let body: Value = serde_json::from_slice(response).ok()?;
    let text = body["choices"][0]["message"]["content"].as_str()?;
    let output: Value = serde_json::from_str(
        text.trim()
            .trim_start_matches("\u{60}\u{60}\u{60}json")
            .trim_end_matches("\u{60}\u{60}\u{60}"),
    )
    .ok()?;
    let rows: Vec<_> = names
        .iter()
        .filter_map(|n| {
            let i = output.get(n)?.as_u64()? as usize;
            (1..CAT.len()).contains(&i).then(|| (n.clone(), i))
        })
        .collect();
    (!rows.is_empty()).then_some(rows)
}
fn send(
    url: String,
    model: String,
    key: String,
    names: Vec<String>,
) -> Option<Vec<(String, usize)>> {
    if !endpoint(&url)
        || key
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\\'))
    {
        return None;
    }
    let body=json!({"model":model,"messages":[{"role":"system","content":"Classify app filenames. Output only a JSON object mapping exact names to integers: 1 productivity/education, 2 social, 3 entertainment, 4 games, 5 lifestyle, 6 tools."},{"role":"user","content":json!(names).to_string()}]}).to_string();
    struct Handle(*mut std::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    let handle = |p: *mut std::ffi::c_void| if p.is_null() { None } else { Some(Handle(p)) };
    unsafe {
        let secure = url.starts_with("https://");
        let url = wide(&url);
        let mut parts: URL_COMPONENTS = zeroed();
        parts.dwStructSize = size_of::<URL_COMPONENTS>() as u32;
        parts.dwHostNameLength = u32::MAX;
        parts.dwUrlPathLength = u32::MAX;
        if WinHttpCrackUrl(url.as_ptr(), 0, 0, &mut parts) == 0
            || parts.dwHostNameLength == 0
            || parts.dwUrlPathLength == 0
        {
            return None;
        }
        let mut host =
            std::slice::from_raw_parts(parts.lpszHostName, parts.dwHostNameLength as usize)
                .to_vec();
        host.push(0);
        let mut path =
            std::slice::from_raw_parts(parts.lpszUrlPath, parts.dwUrlPathLength as usize).to_vec();
        path.push(0);

        let session = handle(WinHttpOpen(
            wide("StarIsle").as_ptr(),
            if secure {
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
            } else {
                WINHTTP_ACCESS_TYPE_NO_PROXY
            },
            null_mut(),
            null_mut(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 10000, 25000);
        let conn = handle(WinHttpConnect(session.0, host.as_ptr(), parts.nPort, 0))?;
        let req = handle(WinHttpOpenRequest(
            conn.0,
            wide("POST").as_ptr(),
            path.as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            if secure { WINHTTP_FLAG_SECURE } else { 0 },
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &policy as *const _ as _,
            4,
        ) == 0
        {
            return None;
        }
        let mut headers = String::from("Content-Type: application/json\r\n");
        if !key.is_empty() {
            headers += &format!("Authorization: Bearer {key}\r\n")
        }
        if WinHttpSendRequest(
            req.0,
            wide(&headers).as_ptr(),
            u32::MAX,
            body.as_ptr().cast(),
            body.len() as _,
            body.len() as _,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut code = 0u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null_mut(),
            &mut code as *mut _ as _,
            &mut 4,
            null_mut(),
        ) == 0
            || code != 200
        {
            return None;
        }
        let mut data = Vec::new();
        while data.len() < 131072 {
            let mut buf = [0u8; 4096];
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), 4096, &mut n) == 0 {
                return None;
            }
            if n == 0 {
                return parse(&data, &names);
            }
            data.extend_from_slice(&buf[..n as usize]);
        }
        None
    }
}
pub unsafe fn start(w: HWND, a: &mut App, k: usize) {
    if a.job.is_some() {
        note(w, "分类请求正在进行");
        return;
    }
    let mut url = a.db.get("endpoint");
    let model = a.db.get("model");
    if k == 0 {
        if url.is_empty() {
            url = "http://127.0.0.1:11434/v1/chat/completions".into()
        }
        let Some(url) = ask(w, "OpenAI 兼容接口完整地址", &url, false) else {
            return;
        };
        if !endpoint(&url) {
            note(w, "请输入 HTTPS 地址或本机 HTTP 地址");
            return;
        }
        let Some(m) = ask(w, "模型名称", &model, false) else {
            return;
        };
        if m.is_empty() {
            return;
        }
        let Some(key) = ask(w, "API Key（留空清除）", "", true) else {
            return;
        };
        let blob = if key.is_empty() {
            String::new()
        } else {
            let Some(bytes) = protect(&key.into_bytes(), true) else {
                note(w, "凭据保存失败");
                return;
            };
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        };
        a.failed=a.db.run(&format!("BEGIN;insert or replace into kv values ('endpoint',{}),('model',{}),('api_key',{});COMMIT;",q(&url),q(&m),q(&blob))).is_none();
        return;
    }
    if model.is_empty() || url.is_empty() {
        note(w, "请先配置 AI 服务");
        return;
    }
    let test = k == 1;
    let names: Vec<String> = if test {
        vec!["notepad.exe".into()]
    } else {
        a.items
            .iter()
            .filter(|(_, i)| i.kind != 3 && i.cat == 0)
            .map(|(n, _)| n.clone())
            .take(12)
            .collect()
    };
    if names.is_empty() {
        note(w, "暂无待分类应用");
        return;
    }
    if !confirm(
        w,
        &format!("发送给 {url}  ·  {model} ？\n\n{}", names.join("\n")),
    ) {
        return;
    }
    let mut key = String::new();
    let blob = a.db.get("api_key");
    if !blob.is_empty() {
        if !blob.is_ascii() || blob.len() % 2 != 0 {
            return;
        }
        let bytes = (0..blob.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&blob[i..i + 2], 16))
            .collect::<Result<Vec<u8>, _>>();
        let Some(secret) = bytes
            .ok()
            .and_then(|b| protect(&b, false))
            .and_then(|b| String::from_utf8(b).ok())
        else {
            note(w, "无法读取密钥，请重新配置");
            return;
        };
        key = secret
    }
    a.job = Some((
        test,
        std::thread::spawn(move || send(url, model, key, names)),
    ));
}
pub unsafe fn poll(w: HWND, a: &mut App) {
    if !a.job.as_ref().is_some_and(|(_, j)| j.is_finished())
        || a.gate.mode != Mode::Open
        || IsWindowVisible(w) == 0
        || IsIconic(w) != 0
        || a.locked
    {
        return;
    }
    let (test, job) = a.job.take().unwrap();
    InvalidateRect(w, null_mut(), 0);
    let Some(rows) = job.join().ok().flatten() else {
        note(w, "连接失败或模型未返回有效分类");
        return;
    };
    if test {
        note(w, "连接和分类测试成功");
        return;
    }
    let list = rows
        .iter()
        .map(|(n, i)| format!("{n}    {}", CAT[*i]))
        .collect::<Vec<_>>()
        .join("\n");
    if confirm(w, &format!("应用以下建议？\n\n{list}")) {
        for (n, i) in rows {
            if a.items.get(&n).is_some_and(|x| x.cat == 0 && x.kind != 3) {
                a.ensure(&n).cat = i;
                a.save(&n)
            }
        }
    }
}
#[test]
fn preview() {
    let s =
        json!({"choices":[{"message":{"content":"{\"ok\":1,\"other\":3,\"bad\":8}"}}]}).to_string();
    assert_eq!(
        parse(s.as_bytes(), &["ok".into(), "bad".into()]).unwrap(),
        vec![("ok".into(), 1)]
    );
    assert!(!endpoint("http://localhost.example.org/"));
    let bytes = protect(b"example", true).unwrap();
    assert_eq!(protect(&bytes, false).unwrap(), b"example");
}
#[test]
fn local_api() {
    use std::io::{BufRead, BufReader, Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/v1/chat/completions",
        server.local_addr().unwrap()
    );
    let handle = std::thread::spawn(move || {
        let (mut client, _) = server.accept().unwrap();
        let mut rd = BufReader::new(&client);
        let mut size = 0;
        loop {
            let mut line = String::new();
            assert_ne!(rd.read_line(&mut line).unwrap(), 0);
            if line == "\r\n" {
                break;
            }
            if let Some(s) = line.to_lowercase().strip_prefix("content-length: ") {
                size = s.trim().parse().unwrap()
            }
        }
        let mut body = vec![0; size];
        rd.read_exact(&mut body).unwrap();
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(parsed["model"], "local");
        let result = json!({"choices":[{"message":{"content":json!({"test.exe":2}).to_string()}}]})
            .to_string();
        write!(
            client,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
            result.len(),
            result
        )
        .unwrap();
    });
    assert_eq!(
        send(url, "local".into(), String::new(), vec!["test.exe".into()]).unwrap()[0].1,
        2
    );
    handle.join().unwrap()
}
