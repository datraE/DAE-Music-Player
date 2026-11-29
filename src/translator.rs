use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use ureq::Agent;

pub struct TranslationResult {
    pub path: PathBuf,
    pub lang: String,
    pub lines: Vec<String>, pub ai_note: Option<String>,
}

pub fn normalize_lang_code(raw: &str) -> String {
    let t = raw.trim();
    match t {
        "Romanji" | "Romaji" | "romaji" | "Romanisasi" => "romaji".to_string(),
        "Bahasa Indonesia" | "Indonesia" | "id" => "id".to_string(),
        "English" | "Inggris" | "en" => "en".to_string(),
        "Jepang" | "ja" | "jp" => "ja".to_string(),
        "Korea" | "ko" | "kr" => "ko".to_string(),
        "Mandarin" | "zh" | "zh-CN" => "zh-CN".to_string(),
        "Melayu" | "ms" => "ms".to_string(),
        "Arab" | "ar" => "ar".to_string(),
        "Spanyol" | "es" => "es".to_string(),
        "Prancis" | "fr" => "fr".to_string(),
        "Jerman" | "de" => "de".to_string(),
        "Thailand" | "th" => "th".to_string(),
        other => other.to_lowercase(),
    }
}

fn lang_english_name(code: &str) -> &str {
    match code {
        "id" => "Indonesian",
        "en" => "English",
        "ja" => "Japanese",
        "ko" => "Korean",
        "zh-CN" => "Simplified Chinese",
        "ms" => "Malay",
        "ar" => "Arabic",
        "es" => "Spanish",
        "fr" => "French",
        "de" => "German",
        "th" => "Thai",
        other => other,
    }
}

fn trans_cache_path(audio_path: &Path, lang: &str, use_ai: bool) -> PathBuf {
    let lrc_path = crate::scraper::lyrics_path_for(audio_path);
    let stem = lrc_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("track");
    let safe_lang: String = lang
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let suffix = if use_ai && lang != "romaji" { "_ai" } else { "" };
    crate::scraper::lyrics_cache_dir().join(format!("{}_{}{}.tr.json", stem, safe_lang, suffix))
}


pub fn load_cached_translation_with_key(
    audio_path: &Path,
    raw_lang: &str,
    expected_len: usize,
    has_ai_key: bool,
) -> Option<Vec<String>> {
    let lang = normalize_lang_code(raw_lang);
    if lang.is_empty() || expected_len == 0 {
        return None;
    }
    if has_ai_key && lang != "romaji" {
        let ai_path = trans_cache_path(audio_path, &lang, true);
        if let Ok(raw) = fs::read_to_string(ai_path) {
            if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&raw) {
                if parsed.len() == expected_len {
                    return Some(parsed);
                }
            }
        }
        return None;
    }
    let path = trans_cache_path(audio_path, &lang, false);
    let raw = fs::read_to_string(path).ok()?;
    let parsed: Vec<String> = serde_json::from_str(&raw).ok()?;
    if parsed.len() == expected_len {
        Some(parsed)
    } else {
        None
    }
}

fn save_cached_translation(audio_path: &Path, lang: &str, use_ai: bool, lines: &[String]) {
    let dir = crate::scraper::lyrics_cache_dir();
    let _ = fs::create_dir_all(dir);
    let path = trans_cache_path(audio_path, lang, use_ai);
    if let Ok(json_str) = serde_json::to_string(lines) {
        let _ = fs::write(path, json_str);
    }
}

pub fn clear_cache_for_track(audio_path: &Path) {
    let lrc_path = crate::scraper::lyrics_path_for(audio_path);
    let _ = fs::remove_file(&lrc_path);
    let Some(stem) = lrc_path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let prefix = format!("{}_", stem);
    if let Ok(entries) = fs::read_dir(crate::scraper::lyrics_cache_dir()) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.starts_with(&prefix) && name.ends_with(".tr.json") {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }
}


fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else if *b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn has_non_latin_script(s: &str) -> bool {
    s.chars()
        .any(|c| c.is_alphabetic() && !matches!(c, 'A'..='Z' | 'a'..='z' | '\u{00C0}'..='\u{024F}'))
}

fn call_google_translate(agent: &Agent, text: &str, tl: &str, is_romaji: bool) -> Option<String> {
    let target = if is_romaji { "en" } else { tl };
    let dt_param = if is_romaji { "dt=rm" } else { "dt=t" };
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&{}&q={}",
        percent_encode(target),
        dt_param,
        percent_encode(text)
    );
    let mut resp = agent.get(&url).call().ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    let json: Value = serde_json::from_str(&body).ok()?;
    let arr = json.get(0)?.as_array()?;

    let mut out = String::new();
    for seg in arr {
        if is_romaji {
            if let Some(rm) = seg.get(3).and_then(|v| v.as_str()) {
                out.push_str(rm);
            }
        } else if let Some(tr) = seg.get(0).and_then(|v| v.as_str()) {
            out.push_str(tr);
        }
    }
    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn translate_batch_google(agent: &Agent, batch: &[String], lang: &str, is_romaji: bool) -> Vec<String> {
    if batch.is_empty() {
        return Vec::new();
    }
    let joined = batch.join("\n");
    if let Some(res) = call_google_translate(agent, &joined, lang, is_romaji) {
        let split: Vec<String> = res.lines().map(|s| s.trim().to_string()).collect();
        if split.len() == batch.len() {
            return split;
        }
    }

    if batch.len() > 4 {
        let mid = batch.len() / 2;
        let mut left = translate_batch_google(agent, &batch[..mid], lang, is_romaji);
        let right = translate_batch_google(agent, &batch[mid..], lang, is_romaji);
        left.extend(right);
        return left;
    }

    let mut out = Vec::with_capacity(batch.len());
    for line in batch {
        if is_romaji && !has_non_latin_script(line) {
            out.push(String::new());
            continue;
        }
        let one = call_google_translate(agent, line, lang, is_romaji)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        out.push(one);
    }
    out
}

fn parse_ai_lines_json(raw_text: &str, expected_len: usize) -> Option<Vec<Option<String>>> {
    let trimmed = raw_text.trim();
    let cleaned = trimmed.strip_prefix("```json").or_else(|| trimmed.strip_prefix("```")).map(|s| s.trim().strip_suffix("```").unwrap_or(s).trim()).unwrap_or(trimmed);
    let val: Value = serde_json::from_str(cleaned).or_else(|_| {
        if let (Some(a), Some(b)) = (cleaned.find('{'), cleaned.rfind('}')) { serde_json::from_str(&cleaned[a..=b]) }
        else if let (Some(a), Some(b)) = (cleaned.find('['), cleaned.rfind(']')) { serde_json::from_str(&cleaned[a..=b]) }
        else { Err(serde_json::Error::io(std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid json"))) }
    }).ok()?;
    if let Some(obj) = val.get("items").and_then(|v| v.as_object()).or_else(|| val.as_object()) {
        if !obj.contains_key("lines") {
            let mut out = vec![None; expected_len];
            let mut hit = 0usize;
            for i in 0..expected_len {
                if let Some(s) = obj.get(&i.to_string()).and_then(|v| v.as_str()) {
                    let st = s.trim().to_string();
                    if !st.is_empty() { out[i] = Some(st); hit += 1; }
                }
            }
            if hit * 2 >= expected_len.max(1) { return Some(out); }
        }
    }
    let arr = val.get("lines").and_then(|v| v.as_array()).or_else(|| val.as_array())?;
    if arr.len() == expected_len {
        return Some(arr.iter().map(|v| v.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())).collect());
    }
    None
}

fn post_json_str(agent: &Agent, url: &str, auth: Option<&str>, payload: &Value) -> Result<String, String> {
    let body_str = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let mut req = agent.post(url).header("Content-Type", "application/json");
    if let Some(a) = auth { req = req.header("Authorization", a); }
    let mut resp = req.send(body_str.as_str()).map_err(|e| e.to_string())?;
    resp.body_mut().read_to_string().map_err(|e| e.to_string())
}

fn translate_with_ai(agent: &Agent, lines: &[String], lang: &str, api_key: &str, title: &str, artist: &str) -> Result<Vec<Option<String>>, String> {
    let key = api_key.trim();
    if key.is_empty() || lines.is_empty() { return Err("Key kosong".to_string()); }
    let target_name = lang_english_name(lang);
    let mut numbered = String::new();
    for (i, line) in lines.iter().enumerate() { numbered.push_str(&format!("{}: {}\n", i, line)); }
    let ctx_info = if title.trim().is_empty() { String::new() } else { format!("Song: \"{}\" by \"{}\". ", title.trim(), artist.trim()) };
    let prompt = format!(
        "{}Step 1: Read ALL lines to understand the song's story, mood, perspective, and idioms. Check grammar carefully—especially negatives/conditionals (e.g. Japanese '-nakute mo' = 'even without / no need to', NOT 'even if') and emotional idioms (e.g. 'left side hurts' in a sad song means heart/chest pain, like 'dada kiriku sakit' in Indonesian). Step 2: Translate each numbered line into natural, idiomatic everyday {} like a human lyric translator (prefer natural 'aku/kamu' in Indonesian, avoid stiff literal words like repetitive 'sedang', keep phrases natural like 'kamu yang berjiwa rock', and never insert '~'). Return ONLY a valid JSON object mapping every index \"0\"..\"{}\" to its translated string.\n\n{}",
        ctx_info, target_name, lines.len().saturating_sub(1), numbered
    );
    let mut last_err = String::from("Gagal memanggil AI");
    if key.starts_with("AIza") {
        for model in ["gemini-2.5-flash", "gemini-2.5-flash-lite"] {
            let url = format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}", model, percent_encode(key));
            let payload = json!({"contents":[{"parts":[{"text":prompt}]}],"generationConfig":{"temperature":0.55,"maxOutputTokens":8192,"responseMimeType":"application/json","thinkingConfig":{"thinkingBudget":1024}}});
            match post_json_str(agent, &url, None, &payload) {
                Ok(s) => {
                    if let Some(txt) = serde_json::from_str::<Value>(&s).ok().and_then(|v| v.get("candidates")?.get(0)?.get("content")?.get("parts")?.as_array()?.iter().filter_map(|p| p.get("text")?.as_str()).last().map(|x| x.to_string())) {
                        if let Some(parsed) = parse_ai_lines_json(&txt, lines.len()) { return Ok(parsed); }
                        last_err = "Format JSON AI tidak cocok".to_string();
                    }
                }
                Err(e) => last_err = e,
            }
        }
    } else if key.starts_with("sk-or-") {
        let auth = format!("Bearer {}", key);
        let payload = json!({"model":"openrouter/free","temperature":0.55,"max_tokens":8192,"messages":[{"role":"user","content":prompt}]});
        match post_json_str(agent, "https://openrouter.ai/api/v1/chat/completions", Some(&auth), &payload) {
            Ok(s) => {
                if let Some(txt) = serde_json::from_str::<Value>(&s).ok().and_then(|v| v.get("choices")?.get(0)?.get("message")?.get("content")?.as_str().map(|x| x.to_string())) {
                    if let Some(parsed) = parse_ai_lines_json(&txt, lines.len()) { return Ok(parsed); }
                    last_err = "Format JSON AI tidak cocok".to_string();
                }
            }
            Err(e) => last_err = e,
        }
    } else if key.starts_with("sk-") {
        let auth = format!("Bearer {}", key);
        for model in ["gpt-4.1-mini", "gpt-4o-mini"] {
            let payload = json!({"model":model,"temperature":0.55,"max_tokens":8192,"response_format":{"type":"json_object"},"messages":[{"role":"user","content":prompt}]});
            match post_json_str(agent, "https://api.openai.com/v1/chat/completions", Some(&auth), &payload) {
                Ok(s) => {
                    if let Some(txt) = serde_json::from_str::<Value>(&s).ok().and_then(|v| v.get("choices")?.get(0)?.get("message")?.get("content")?.as_str().map(|x| x.to_string())) {
                        if let Some(parsed) = parse_ai_lines_json(&txt, lines.len()) { return Ok(parsed); }
                        last_err = "Format JSON AI tidak cocok".to_string();
                    }
                }
                Err(e) => last_err = e,
            }
        }
    } else {
        let auth = format!("Bearer {}", key);
        for model in ["openai/gpt-oss-120b", "openai/gpt-oss-20b"] {
            let payload = json!({"model":model,"temperature":0.55,"max_completion_tokens":16384,"reasoning_effort":"low","include_reasoning":false,"response_format":{"type":"json_object"},"messages":[{"role":"user","content":prompt}]});
            match post_json_str(agent, "https://api.groq.com/openai/v1/chat/completions", Some(&auth), &payload) {
                Ok(s) => {
                    if let Some(txt) = serde_json::from_str::<Value>(&s).ok().and_then(|v| v.get("choices")?.get(0)?.get("message")?.get("content")?.as_str().map(|x| x.to_string())) {
                        if let Some(parsed) = parse_ai_lines_json(&txt, lines.len()) { return Ok(parsed); }
                        last_err = "Format JSON AI tidak cocok".to_string();
                    }
                }
                Err(e) => last_err = e,
            }
        }
    }
    Err(last_err)
}
pub fn fetch_translation_with_key(audio_path: PathBuf, raw_lines: Vec<String>, raw_lang: String, api_key: &str, title: &str, artist: &str) -> TranslationResult {
    let lang = normalize_lang_code(&raw_lang);
    if lang.is_empty() || raw_lines.is_empty() {
        return TranslationResult { path: audio_path, lang, lines: Vec::new(), ai_note: None };
    }
    let has_key = !api_key.trim().is_empty() && lang != "romaji";
    if let Some(cached) = load_cached_translation_with_key(&audio_path, &lang, raw_lines.len(), has_key) {
        return TranslationResult { path: audio_path, lang, lines: cached, ai_note: None };
    }
    let is_romaji = lang == "romaji";
    let mut out = vec![String::new(); raw_lines.len()];
    let mut active_indices: Vec<usize> = Vec::new();
    let mut active_texts: Vec<String> = Vec::new();
    for (idx, txt) in raw_lines.iter().enumerate() {
        let t = txt.trim();
        if t.is_empty() || t == "\u{2022}  \u{2022}  \u{2022}" { continue; }
        if is_romaji && !has_non_latin_script(t) { continue; }
        active_indices.push(idx);
        active_texts.push(t.to_string());
    }
    if active_texts.is_empty() {
        save_cached_translation(&audio_path, &lang, has_key, &out);
        return TranslationResult { path: audio_path, lang, lines: out, ai_note: None };
    }
    let cfg = Agent::config_builder().timeout_global(Some(Duration::from_secs(25))).user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36").build();
    let agent: Agent = cfg.into();
    let mut ai_note: Option<String> = None;
    if has_key {
        match translate_with_ai(&agent, &active_texts, &lang, api_key, title, artist) {
            Ok(ai_lines) => {
                let mut miss_idx = Vec::new();
                let mut miss_txt = Vec::new();
                for (pos, opt) in ai_lines.into_iter().enumerate() {
                    if let Some(tr_txt) = opt { out[active_indices[pos]] = tr_txt; }
                    else { miss_idx.push(active_indices[pos]); miss_txt.push(active_texts[pos].clone()); }
                }
                if !miss_txt.is_empty() {
                    let filled = translate_batch_google(&agent, &miss_txt, &lang, false);
                    for (k, tr_txt) in filled.into_iter().enumerate() { if !tr_txt.is_empty() { out[miss_idx[k]] = tr_txt; } }
                }
                save_cached_translation(&audio_path, &lang, true, &out);
                return TranslationResult { path: audio_path, lang, lines: out, ai_note: Some("Lirik diterjemahkan dengan AI".to_string()) };
            }
            Err(err) => {
                let short_e: String = err.chars().take(36).collect();
                ai_note = Some(format!("AI gagal ({}) — pakai Google", short_e));
                if let Some(google_cached) = load_cached_translation_with_key(&audio_path, &lang, raw_lines.len(), false) {
                    return TranslationResult { path: audio_path, lang, lines: google_cached, ai_note };
                }
            }
        }
    }
    let mut pos = 0usize;
    let mut any_success = false;
    while pos < active_texts.len() {
        let mut end = pos;
        let mut char_sum = 0usize;
        while end < active_texts.len() && (end - pos) < 40 {
            let add = active_texts[end].len() + 2;
            if end > pos && char_sum + add > 2000 { break; }
            char_sum += add; end += 1;
        }
        let batch = &active_texts[pos..end];
        let translated = translate_batch_google(&agent, batch, &lang, is_romaji);
        for (offset, tr_txt) in translated.into_iter().enumerate() {
            let orig_idx = active_indices[pos + offset];
            if !tr_txt.is_empty() && !(is_romaji && tr_txt.eq_ignore_ascii_case(raw_lines[orig_idx].trim())) {
                out[orig_idx] = tr_txt;
                any_success = true;
            }
        }
        pos = end;
        if pos < active_texts.len() { thread::sleep(Duration::from_millis(25)); }
    }
    if any_success { save_cached_translation(&audio_path, &lang, false, &out); }
    TranslationResult { path: audio_path, lang, lines: out, ai_note }
}