use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ureq::Agent;

pub fn default_google_creds() -> (&'static str, &'static str) {
    let cid = option_env!("GOOGLE_CLIENT_ID").unwrap_or("").trim();
    let csec = option_env!("GOOGLE_CLIENT_SECRET").unwrap_or("").trim();
    (cid, csec)
}

pub struct LoginResult {
    pub email: String,
    pub refresh_token: String,
}

pub struct SyncResult {
    pub ok: bool,
    pub message: String,
    pub pulled_profile: Option<(String, String, u64, Option<Vec<u8>>)>,
    #[allow(dead_code)]
    pub synced_events: usize,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const HP: [u32; 8] = [2, 3, 5, 7, 11, 13, 17, 19];
    const KP: [u32; 64] = [
        2,3,5,7,11,13,17,19,23,29,31,37,41,43,47,53,59,61,67,71,73,79,83,89,97,101,103,107,109,113,127,131,
        137,139,149,151,157,163,167,173,179,181,191,193,197,199,211,223,227,229,233,239,241,251,257,263,269,271,277,281,283,293,307,311,
    ];
    let mut h = [0u32; 8];
    for (i, &p) in HP.iter().enumerate() { h[i] = ((p as f64).sqrt().fract() * 4294967296.0).floor() as u32; }
    let mut k = [0u32; 64];
    for (i, &p) in KP.iter().enumerate() { k[i] = ((p as f64).cbrt().fract() * 4294967296.0).floor() as u32; }
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 { msg.push(0); }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]); }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(k[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1); d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f, g, hh].iter().enumerate() { h[i] = h[i].wrapping_add(*v); }
    }
    let mut out = [0u8; 32];
    for (i, &val) in h.iter().enumerate() { out[i*4..i*4+4].copy_from_slice(&val.to_be_bytes()); }
    out
}

fn b64_enc_inner(data: &[u8], tbl: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for ch in data.chunks(3) {
        let b0 = ch[0] as usize;
        let b1 = if ch.len() > 1 { ch[1] as usize } else { 0 };
        let b2 = if ch.len() > 2 { ch[2] as usize } else { 0 };
        out.push(tbl[b0 >> 2] as char);
        out.push(tbl[((b0 & 3) << 4) | (b1 >> 4)] as char);
        if ch.len() > 1 { out.push(tbl[((b1 & 15) << 2) | (b2 >> 6)] as char); } else if pad { out.push('='); }
        if ch.len() > 2 { out.push(tbl[b2 & 63] as char); } else if pad { out.push('='); }
    }
    out
}

pub fn base64_encode(data: &[u8]) -> String {
    b64_enc_inner(data, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", true)
}

fn base64url_nopad(data: &[u8]) -> String {
    b64_enc_inner(data, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_", false)
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for &b in s.as_bytes() {
        if b == b'=' || b.is_ascii_whitespace() { continue; }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | (v as u32);
        bits += 6;
        if bits >= 8 { bits -= 8; out.push(((buf >> bits) & 0xFF) as u8); }
    }
    Some(out)
}
fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { out.push(*b as char); }
        else { out.push_str(&format!("%{:02X}", b)); }
    }
    out
}

fn url_decode(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(hex) = std::str::from_utf8(&b[i+1..i+3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) { bytes.push(val); i += 3; continue; }
            }
        } else if b[i] == b'+' { bytes.push(b' '); i += 1; continue; }
        bytes.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).to_string()
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("pemutar_musik")
}

pub fn get_or_create_device_id() -> String {
    let p = app_data_dir().join("device_id.txt");
    if let Ok(s) = fs::read_to_string(&p) {
        let t = s.trim().to_string();
        if !t.is_empty() { return t; }
    }
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let id = format!("win-{:x}", nanos ^ (std::process::id() as u128));
    let _ = fs::create_dir_all(app_data_dir());
    let _ = fs::write(p, &id);
    id
}

pub fn pending_events_path() -> PathBuf { app_data_dir().join("pending_events.jsonl") }
pub fn synced_events_path() -> PathBuf { app_data_dir().join("synced_events.jsonl") }
pub fn remote_events_path() -> PathBuf { app_data_dir().join("remote_events.jsonl") }

pub fn log_play_event(device_id: &str, title: &str, artist: &str, album: &str, duration_secs: u64, listened_secs: u64) {
    let ts = now_secs();
    let eid = format!("{}_{}", device_id, ts);
    let obj = json!({
        "event_id": eid, "played_at": ts, "device_id": device_id,
        "title": title, "artist": artist, "album": album,
        "duration_secs": duration_secs, "listened_secs": listened_secs
    });
    let _ = fs::create_dir_all(app_data_dir());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(pending_events_path()) {
        let _ = writeln!(f, "{}", obj);
    }
}

pub fn count_pending_events() -> usize {
    fs::read_to_string(pending_events_path()).map(|s| s.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0)
}

fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).creation_flags(0x08000000).spawn();
    }
}

fn make_agent() -> Agent {
    Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("PemutarMusikDesktop/1.0").build().into()
}

pub fn login_with_google(client_id: &str, client_secret: &str) -> Result<LoginResult, String> {
    let cid = client_id.trim();
    let csec = client_secret.trim();
    if cid.is_empty() || csec.is_empty() { return Err("Isi Client ID dan Client Secret terlebih dahulu".to_string()); }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let _ = listener.set_nonblocking(true);
    let redirect_uri = format!("http://127.0.0.1:{}", port);

    let seed = format!("{}:{}:{}", now_secs(), std::process::id(), port);
    let verifier = format!("{}{}", base64url_nopad(&sha256(seed.as_bytes())), base64url_nopad(&sha256(b"pkce_salt_pm")));
    let challenge = base64url_nopad(&sha256(verifier.as_bytes()));
    let state = base64url_nopad(&sha256(format!("st:{}", seed).as_bytes()))[..18].to_string();

    let scope = "https://www.googleapis.com/auth/drive.appdata https://www.googleapis.com/auth/userinfo.email";
    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={}&code_challenge_method=S256&state={}&access_type=offline&prompt=consent",
        url_encode(cid), url_encode(&redirect_uri), url_encode(scope), url_encode(&challenge), url_encode(&state)
    );
    open_browser(&auth_url);

    let start = Instant::now();
    let mut auth_code = String::new();
    while start.elapsed() < Duration::from_secs(120) {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.set_nonblocking(false);
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let first = req.lines().next().unwrap_or("");
            let path = first.split_whitespace().nth(1).unwrap_or("/");
            if path.starts_with("/favicon") {
                let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                continue;
            }
            let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
            let mut got_state = String::new();
            let mut got_err = String::new();
            for kv in query.split('&') {
                if let Some((k, v)) = kv.split_once('=') {
                    if k == "code" { auth_code = url_decode(v); }
                    else if k == "state" { got_state = url_decode(v); }
                    else if k == "error" { got_err = url_decode(v); }
                }
            }
            let html = if !auth_code.is_empty() && got_state == state {
                "<html><body style='font-family:sans-serif;text-align:center;padding:48px'><h2>Login Berhasil!</h2><p>Silakan tutup tab ini dan kembali ke Pemutar Musik.</p></body></html>"
            } else {
                "<html><body style='font-family:sans-serif;text-align:center;padding:48px'><h2>Login Dibatalkan / Gagal</h2><p>Silakan tutup tab ini.</p></body></html>"
            };
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", html.len(), html);
            let _ = stream.write_all(resp.as_bytes());
            if !got_err.is_empty() { return Err(format!("Login ditolak: {}", got_err)); }
            if !auth_code.is_empty() && got_state == state { break; }
        }
        thread::sleep(Duration::from_millis(60));
    }
    if auth_code.is_empty() { return Err("Waktu login habis (120 detik)".to_string()); }

    let agent = make_agent();
    let form = format!(
        "code={}&client_id={}&client_secret={}&redirect_uri={}&code_verifier={}&grant_type=authorization_code",
        url_encode(&auth_code), url_encode(cid), url_encode(csec), url_encode(&redirect_uri), url_encode(&verifier)
    );
    let mut tok_resp = agent.post("https://oauth2.googleapis.com/token").header("Content-Type", "application/x-www-form-urlencoded").send(form.as_str()).map_err(|e| format!("Gagal tukar token: {}", e))?;
    let tok_str = tok_resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let tok_json: Value = serde_json::from_str(&tok_str).map_err(|e| e.to_string())?;
    let access_token = tok_json.get("access_token").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let refresh_token = tok_json.get("refresh_token").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if access_token.is_empty() || refresh_token.is_empty() { return Err("Token Google tidak lengkap".to_string()); }

    let mut ui_resp = agent.get("https://www.googleapis.com/oauth2/v2/userinfo").header("Authorization", &format!("Bearer {}", access_token)).call().map_err(|e| format!("Gagal ambil email: {}", e))?;
    let ui_str = ui_resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let ui_json: Value = serde_json::from_str(&ui_str).map_err(|e| e.to_string())?;
    let email = ui_json.get("email").and_then(|v| v.as_str()).unwrap_or("Akun Google").to_string();
    Ok(LoginResult { email, refresh_token })
}
fn refresh_access_token(agent: &Agent, client_id: &str, client_secret: &str, refresh_token: &str) -> Result<String, String> {
    let form = format!(
        "client_id={}&client_secret={}&refresh_token={}&grant_type=refresh_token",
        url_encode(client_id.trim()), url_encode(client_secret.trim()), url_encode(refresh_token.trim())
    );
    let mut resp = agent.post("https://oauth2.googleapis.com/token").header("Content-Type", "application/x-www-form-urlencoded").send(form.as_str()).map_err(|e| format!("Refresh token gagal: {}", e))?;
    let s = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    v.get("access_token").and_then(|x| x.as_str()).map(|x| x.to_string()).ok_or_else(|| "Access token kosong".to_string())
}

fn drive_find_file(agent: &Agent, token: &str, name: &str) -> Result<Option<String>, String> {
    let q = format!("name='{}' and trashed=false", name);
    let url = format!("https://www.googleapis.com/drive/v3/files?spaces=appDataFolder&fields=files(id,name)&q={}", url_encode(&q));
    let mut resp = agent.get(&url).header("Authorization", &format!("Bearer {}", token)).call().map_err(|e| format!("Drive list gagal: {}", e))?;
    let s = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    Ok(v.get("files").and_then(|f| f.as_array()).and_then(|a| a.first()).and_then(|x| x.get("id")).and_then(|x| x.as_str()).map(|x| x.to_string()))
}

fn drive_list_event_files(agent: &Agent, token: &str) -> Result<Vec<(String, String)>, String> {
    let q = "name contains 'events_' and trashed=false";
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?spaces=appDataFolder&pageSize=100&fields=files(id,name)&q={}",
        url_encode(q)
    );
    let mut resp = agent.get(&url).header("Authorization", &format!("Bearer {}", token)).call().map_err(|e| format!("Drive list events gagal: {}", e))?;
    let s = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("files").and_then(|f| f.as_array()) {
        for item in arr {
            if let (Some(id), Some(name)) = (
                item.get("id").and_then(|x| x.as_str()),
                item.get("name").and_then(|x| x.as_str()),
            ) {
                if name.starts_with("events_") && name.ends_with(".json") {
                    out.push((id.to_string(), name.to_string()));
                }
            }
        }
    }
    Ok(out)
}

fn drive_download_text(agent: &Agent, token: &str, file_id: &str) -> Result<String, String> {
    let url = format!("https://www.googleapis.com/drive/v3/files/{}?alt=media", file_id);
    let mut resp = agent.get(&url).header("Authorization", &format!("Bearer {}", token)).call().map_err(|e| format!("Drive download gagal: {}", e))?;
    resp.body_mut().read_to_string().map_err(|e| e.to_string())
}

fn drive_upsert_json(agent: &Agent, token: &str, existing_id: Option<&str>, name: &str, json_body: &str) -> Result<(), String> {
    if let Some(fid) = existing_id {
        let url = format!("https://www.googleapis.com/upload/drive/v3/files/{}?uploadType=media", fid);
        agent.patch(&url).header("Authorization", &format!("Bearer {}", token)).header("Content-Type", "application/json; charset=UTF-8").send(json_body).map_err(|e| format!("Drive update gagal: {}", e))?;
    } else {
        let bound = "pm_drive_boundary_77";
        let meta = json!({"name": name, "parents": ["appDataFolder"]}).to_string();
        let body = format!(
            "--{0}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{1}\r\n--{0}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{2}\r\n--{0}--",
            bound, meta, json_body
        );
        agent.post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart")
            .header("Authorization", &format!("Bearer {}", token))
            .header("Content-Type", &format!("multipart/related; boundary={}", bound))
            .send(body.as_str())
            .map_err(|e| format!("Drive upload gagal: {}", e))?;
    }
    Ok(())
}

pub fn sync_with_drive(
    client_id: &str,
    client_secret: &str,
    refresh_token: &str,
    email: &str,
    device_id: &str,
    local_user: &str,
    local_bio: &str,
    local_updated_at: u64,
    avatar_path: Option<&Path>,
    force_pull_on_login: bool,
) -> SyncResult {
    let agent = make_agent();
    let token = match refresh_access_token(&agent, client_id, client_secret, refresh_token) {
        Ok(t) => t,
        Err(e) => return SyncResult { ok: false, message: e, pulled_profile: None, synced_events: 0 },
    };

    let mut pulled_profile = None;
    let prof_id = match drive_find_file(&agent, &token, "profile.json") {
        Ok(id) => id,
        Err(e) => return SyncResult { ok: false, message: e, pulled_profile: None, synced_events: 0 },
    };

    let mut remote_val: Option<Value> = None;
    if let Some(ref fid) = prof_id {
        if let Ok(txt) = drive_download_text(&agent, &token, fid) {
            remote_val = serde_json::from_str(&txt).ok();
        }
    }

    let remote_ts = remote_val.as_ref().and_then(|v| v.get("updated_at")).and_then(|v| v.as_u64()).unwrap_or(0);
    if let Some(ref rv) = remote_val {
        if remote_ts > local_updated_at || (force_pull_on_login && remote_ts > 0) {
            let r_user = rv.get("username").and_then(|v| v.as_str()).unwrap_or(local_user).to_string();
            let r_bio = rv.get("bio").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let r_av = rv.get("avatar_b64").and_then(|v| v.as_str()).and_then(base64_decode);
            pulled_profile = Some((r_user, r_bio, remote_ts, r_av));
        }
    }

    if pulled_profile.is_none() && (remote_val.is_none() || local_updated_at > remote_ts) {
        let ts_use = if local_updated_at == 0 { now_secs() } else { local_updated_at };
        let av_b64 = avatar_path.and_then(|p| fs::read(p).ok()).map(|b| base64_encode(&b)).unwrap_or_default();
        let prof_json = json!({
            "account_email": email,
            "username": local_user,
            "bio": local_bio,
            "updated_at": ts_use,
            "avatar_b64": av_b64
        }).to_string();
        if let Err(e) = drive_upsert_json(&agent, &token, prof_id.as_deref(), "profile.json", &prof_json) {
            return SyncResult { ok: false, message: e, pulled_profile: None, synced_events: 0 };
        }
    }

    let mut synced_events = 0usize;
    let pending_raw = fs::read_to_string(pending_events_path()).unwrap_or_default();
    let pending_objs: Vec<Value> = pending_raw.lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).collect();
    if !pending_objs.is_empty() {
        let ev_name = format!("events_{}.json", device_id);
        let ev_id = drive_find_file(&agent, &token, &ev_name).unwrap_or(None);
        let mut merged: Vec<Value> = if let Some(ref fid) = ev_id {
            drive_download_text(&agent, &token, fid).ok().and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok()).unwrap_or_default()
        } else {
            Vec::new()
        };
        for obj in &pending_objs {
            let eid = obj.get("event_id").and_then(|v| v.as_str()).unwrap_or("");
            if !merged.iter().any(|m| m.get("event_id").and_then(|v| v.as_str()) == Some(eid)) {
                merged.push(obj.clone());
                synced_events += 1;
            }
        }
        let body = serde_json::to_string(&merged).unwrap_or_else(|_| "[]".to_string());
        if let Err(e) = drive_upsert_json(&agent, &token, ev_id.as_deref(), &ev_name, &body) {
            return SyncResult { ok: false, message: e, pulled_profile, synced_events: 0 };
        }
        if let Ok(mut sf) = OpenOptions::new().create(true).append(true).open(synced_events_path()) {
            let _ = write!(sf, "{}", pending_raw);
        }
        let _ = fs::write(pending_events_path(), "");
    }

    let need_pull_events = force_pull_on_login
        || fs::metadata(remote_events_path())
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|d| d.as_secs() >= 900)
            .unwrap_or(true);
    if need_pull_events {
        if let Ok(files) = drive_list_event_files(&agent, &token) {
            let mut seen_ids = std::collections::HashSet::new();
            let mut all_lines = String::new();
            for (fid, _) in files {
                if let Ok(txt) = drive_download_text(&agent, &token, &fid) {
                    if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&txt) {
                        for item in arr {
                            let eid = item.get("event_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !eid.is_empty() && seen_ids.insert(eid) {
                                all_lines.push_str(&item.to_string());
                                all_lines.push('\n');
                            }
                        }
                    }
                }
            }
            if !all_lines.is_empty() {
                let _ = fs::create_dir_all(app_data_dir());
                let _ = fs::write(remote_events_path(), all_lines);
            }
        }
    }

    SyncResult { ok: true, message: "Sinkronisasi Drive berhasil".to_string(), pulled_profile, synced_events }
}