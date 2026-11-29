use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{Accessor, ItemKey, Tag};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use ureq::Agent;

#[derive(Clone, Debug)]
pub struct MissingInfo {
    pub need_artist: bool,
    pub need_album: bool,
    pub need_cover: bool,
    pub need_lyrics: bool,
}

impl MissingInfo {
    pub fn any(&self) -> bool {
        self.need_artist || self.need_album || self.need_cover || self.need_lyrics
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.need_artist || self.need_album {
            parts.push("Tag");
        }
        if self.need_cover {
            parts.push("Cover");
        }
        if self.need_lyrics {
            parts.push("Lirik");
        }
        parts.join(" • ")
    }
}

#[derive(Clone, Debug)]
pub struct FetchedMetadata {
    pub path: PathBuf,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover_bytes: Option<Vec<u8>>,
    pub lyrics: Option<String>,
    pub source_note: String,
}

pub fn lyrics_cache_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("pemutar_musik").join("lyrics")
}

pub fn lyrics_path_for(audio_path: &Path) -> PathBuf {
    let mut hash: u64 = 14695981039346656037;
    for b in audio_path.to_string_lossy().as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    lyrics_cache_dir().join(format!("{:016x}.lrc", hash))
}

pub fn check_missing_metadata(path: &Path, title: &str, artist: &str, album: &str) -> MissingInfo {
    let need_artist = artist.trim().is_empty() || artist == "Artis Tidak Diketahui";
    let need_album = album.trim().is_empty() || album == "Single" || album == "-";
    let mut need_cover = true;
    let mut need_lyrics = !lyrics_path_for(path).exists();

    if let Ok(tagged) = lofty::read_from_path(path) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if !tag.pictures().is_empty() {
                need_cover = false;
            }
            if tag.get_string(ItemKey::Lyrics).is_some()
                || tag.get_string(ItemKey::UnsyncLyrics).is_some()
            {
                need_lyrics = false;
            }
        }
    }

    let _ = title;
    MissingInfo {
        need_artist,
        need_album,
        need_cover,
        need_lyrics,
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else if *b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn percent_encode_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn is_yt_junk(text: &str) -> bool {
    let low = text.to_lowercase();
    const JUNK: [&str; 22] = [
        "official", "mv", "music video", "lyric", "audio", "full ver", "version",
        "hd", "hq", "4k", "1080p", "original", "オリジナル", "歌ってみた",
        "cover", "live", "remaster", "topic", "prod.", "feat.", "ft.", "featuring",
    ];
    JUNK.iter().any(|k| low.contains(k))
}

fn strip_junk_brackets(s: &str, open: char, close: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find(open) {
        out.push_str(&rest[..start]);
        let after = &rest[start + open.len_utf8()..];
        if let Some(end) = after.find(close) {
            let inner = &after[..end];
            if !is_yt_junk(inner) {
                out.push(open);
                out.push_str(inner);
                out.push(close);
            }
            rest = &after[end + close.len_utf8()..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn strip_feat_tail(s: &str) -> String {
    let low = s.to_lowercase();
    let mut cut = s.len();
    for marker in [" feat.", " feat ", " ft.", " ft ", " featuring ", "feat."] {
        if let Some(pos) = low.find(marker) {
            cut = cut.min(pos);
        }
    }
    s[..cut].trim().to_string()
}

pub fn sanitize_title_and_artist(raw_title: &str, raw_artist: &str) -> (String, String) {
    let mut t = raw_title.replace('_', " ");
    for (o, c) in [('(', ')'), ('[', ']'), ('【', '】'), ('「', '」')] {
        t = strip_junk_brackets(&t, o, c);
    }

    for word in [
        "Official Music Video",
        "Official Video",
        "Official Audio",
        "Official MV",
        "Music Video",
        "Lyric Video",
        "OFFICIAL MV",
        "MV",
    ] {
        t = t.replace(word, "");
    }
    t = strip_feat_tail(&t);
    let clean_t = t.split_whitespace().collect::<Vec<_>>().join(" ");

    let mut clean_a = if raw_artist == "Artis Tidak Diketahui" {
        String::new()
    } else {
        raw_artist.trim().to_string()
    };

    if clean_a.is_empty() {
        if let Some((left, right)) = clean_t.split_once(" - ") {
            let l = left.trim().to_string();
            let r = right.trim().to_string();
            if !l.is_empty() && !r.is_empty() {
                return (r, l);
            }
        }
    }

    clean_a = strip_feat_tail(&clean_a);
    (clean_t, clean_a)
}

fn strip_bonus_tag(s: &str) -> String {
    let mut out = s.to_string();
    for pat in [
        "(Bonus Track)", "[Bonus Track]", "(bonus track)",
        "(Bonus)", "[Bonus]", "(Deluxe Edition)", "(Remastered)",
    ] {
        out = out.replace(pat, "");
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_cmp(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

fn is_non_latin_alpha(c: char) -> bool {
    c.is_alphabetic() && !matches!(c, 'A'..='Z' | 'a'..='z' | '\u{00C0}'..='\u{024F}')
}

fn has_non_latin(s: &str) -> bool {
    s.chars().any(is_non_latin_alpha)
}

fn non_latin_tail(s: &str) -> Option<&str> {
    let pos = s.char_indices().find(|&(_, c)| is_non_latin_alpha(c)).map(|(i, _)| i)?;
    if pos > 0 {
        Some(s[pos..].trim())
    } else {
        None
    }
}

fn duration_matches(file_dur: u64, cand_dur: u64) -> bool {
    if file_dur < 10 || cand_dur < 10 {
        return true;
    }
    file_dur.abs_diff(cand_dur) <= 12
}

fn has_ver_tag(text: &str, tag: &str) -> bool {
    if text.contains(tag) {
        return true;
    }
    if tag == "ver." {
        return text
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "ver");
    }
    false
}

fn version_compatible(ref_title: &str, cand_title: &str) -> bool {
    let r = ref_title.to_lowercase();
    let c = cand_title.to_lowercase();
    const TAGS: [&str; 13] = [
        "version", "ver.", "remix", "mixed", "live", "acoustic", "instrumental",
        "off vocal", "karaoke", "cover", "sped up", "slowed", "nightcore",
    ];
    for tag in TAGS {
        if has_ver_tag(&c, tag) && !has_ver_tag(&r, tag) {
            return false;
        }
    }
    true
}

fn titles_match(query_title: &str, cand_title: &str) -> bool {
    if !version_compatible(query_title, cand_title) {
        return false;
    }
    let nq = normalize_cmp(query_title);
    let nc = normalize_cmp(cand_title);
    if nq.is_empty() || nc.is_empty() {
        return false;
    }
    if nq == nc {
        return true;
    }

    let nq_compact: String = nq.chars().filter(|c| !c.is_whitespace()).collect();
    let nc_compact: String = nc.chars().filter(|c| !c.is_whitespace()).collect();
    if nc_compact.chars().count() >= 3 && nq_compact.contains(&nc_compact) {
        return true;
    }
    if nq_compact.chars().count() >= 3 && nc_compact.contains(&nq_compact) {
        let ratio = nq_compact.chars().count() as f32 / nc_compact.chars().count().max(1) as f32;
        if ratio >= 0.45 {
            return true;
        }
    }

    let q_words: Vec<&str> = nq.split_whitespace().collect();
    let c_words: Vec<&str> = nc.split_whitespace().collect();
    if c_words.is_empty() {
        return false;
    }
    let matched = c_words.iter().filter(|w| q_words.contains(w)).count();
    let cand_ratio = matched as f32 / c_words.len() as f32;
    let query_ratio = matched as f32 / q_words.len().max(1) as f32;
    cand_ratio >= 0.65 && query_ratio >= 0.50
}

fn artists_match(known_artist: &str, cand_artist: &str) -> bool {
    if known_artist.trim().is_empty() {
        return true;
    }
    if has_non_latin(known_artist) != has_non_latin(cand_artist) {
        return true;
    }
    let na = normalize_cmp(known_artist);
    let nc = normalize_cmp(cand_artist);
    if na.is_empty() || nc.is_empty() {
        return true;
    }
    if na == nc || na.contains(&nc) || nc.contains(&na) {
        return true;
    }
    let a_words: Vec<&str> = na.split_whitespace().collect();
    let c_words: Vec<&str> = nc.split_whitespace().collect();
    if a_words.len() >= 2 && c_words.len() >= 2 {
        let (shorter, longer) = if a_words.len() <= c_words.len() {
            (&a_words, &c_words)
        } else {
            (&c_words, &a_words)
        };
        if shorter.iter().all(|w| longer.contains(w)) {
            return true;
        }
    }
    false
}

fn album_score(ref_album: &str, cand_album: &str) -> i32 {
    if ref_album.trim().is_empty() || ref_album == "Single" || ref_album == "-" {
        return 0;
    }
    let nr = normalize_cmp(ref_album);
    let nc = normalize_cmp(cand_album);
    if nr.is_empty() || nc.is_empty() {
        return 0;
    }
    if nr == nc {
        100
    } else if nr.contains(&nc) || nc.contains(&nr) {
        60
    } else {
        0
    }
}

fn collection_quality_score(
    ref_album: &str,
    cand_album: &str,
    cand_artist: &str,
    coll_artist: &str,
    track_count: u64,
) -> i32 {
    let known_score = album_score(ref_album, cand_album);
    if known_score > 0 {
        return known_score;
    }

    let mut score = 0;
    let low = cand_album.to_lowercase();
    let ca_low = coll_artist.to_lowercase();
    let is_various = ca_low.contains("various")
        || low.contains("vol.")
        || low.contains("vol ")
        || low.contains("greatest hits")
        || low.contains("best of")
        || low.contains("the best")
        || low.contains("essential")
        || low.contains("anthology")
        || low.contains("compilation")
        || low.contains("collection");

    if is_various {
        score -= 80;
    } else if low.ends_with(" - ep") || low.contains(" - ep") {
        score -= 35;
    } else if low.ends_with(" - single") || (track_count > 0 && track_count <= 2) {
        score -= 25;
    } else if track_count >= 7 {
        score += 45;
    }

    if !coll_artist.is_empty() && !is_various && artists_match(cand_artist, coll_artist) {
        score += 20;
    }
    score
}

fn make_agent() -> Agent {
    let cfg = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .user_agent("PemutarMusikDesktop/1.0 (https://github.com/local/pemutar-musik)")
        .build();
    cfg.into()
}

fn get_json(agent: &Agent, url: &str) -> Option<Value> {
    let mut resp = agent.get(url).call().ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    serde_json::from_str(&body).ok()
}

fn get_json_with_headers(agent: &Agent, url: &str, headers: &[(&str, &str)]) -> Option<Value> {
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut resp = req.call().ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    serde_json::from_str(&body).ok()
}

fn search_itunes_scored(
    agent: &Agent,
    query: &str,
    ref_title: &str,
    ref_artist: &str,
    ref_album: &str,
    dur_secs: u64,
    country: &str,
) -> Option<(i32, (String, String, String, String))> {
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&country={}&limit=15",
        percent_encode(query),
        country
    );
    let json = get_json(agent, &url)?;
    let results = json.get("results")?.as_array()?;

    let mut best: Option<(i32, (String, String, String, String))> = None;
    for item in results {
        let Some(title) = item.get("trackName").and_then(|v| v.as_str()) else { continue };
        let Some(artist) = item.get("artistName").and_then(|v| v.as_str()) else { continue };
        let cand_dur = item.get("trackTimeMillis").and_then(|v| v.as_u64()).unwrap_or(0) / 1000;

        if !titles_match(ref_title, title) {
            continue;
        }
        if !artists_match(ref_artist, artist) {
            continue;
        }
        if !duration_matches(dur_secs, cand_dur) {
            continue;
        }

        let album = item
            .get("collectionName")
            .and_then(|v| v.as_str())
            .unwrap_or("Single")
            .to_string();
        let coll_artist = item
            .get("collectionArtistName")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let track_count = item.get("trackCount").and_then(|v| v.as_u64()).unwrap_or(0);
        let cover_url = item
            .get("artworkUrl100")
            .and_then(|v| v.as_str())
            .map(|u| u.replace("100x100bb", "600x600bb"))
            .unwrap_or_default();

        let mut score = collection_quality_score(ref_album, &album, artist, coll_artist, track_count);
        let clean_cand = strip_bonus_tag(title);
        if normalize_cmp(ref_title) == normalize_cmp(&clean_cand) {
            score += 30;
        }
        if !ref_artist.is_empty() && artists_match(ref_artist, artist) && !has_non_latin(artist) {
            score += 20;
        }
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, (title.to_string(), artist.to_string(), album, cover_url)));
        }
    }
    best
}

fn search_vocadb(
    agent: &Agent,
    query: &str,
    ref_title: &str,
    dur_secs: u64,
) -> Option<(String, String, String, String, Option<String>)> {
    let url = format!(
        "https://vocadb.net/api/songs?query={}&maxResults=8&fields=Artists,MainPicture,Albums,Lyrics",
        percent_encode(query)
    );
    let json = get_json(agent, &url)?;
    let items = json.get("items")?.as_array()?;

    for item in items {
        let Some(title) = item.get("name").and_then(|v| v.as_str()) else { continue };
        let cand_dur = item.get("lengthSeconds").and_then(|v| v.as_u64()).unwrap_or(0);
        if !titles_match(ref_title, title) {
            continue;
        }
        if !duration_matches(dur_secs, cand_dur) {
            continue;
        }

        let artist = item
            .get("artistString")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let album = item
            .get("albums")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|a| a.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let cover_url = item
            .get("mainPicture")
            .and_then(|m| m.get("urlOriginal").or_else(|| m.get("urlThumb")))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let lyrics = item
            .get("lyrics")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter()
                    .find(|l| l.get("translationType").and_then(|t| t.as_str()) == Some("Original"))
                    .or_else(|| arr.first())
            })
            .and_then(|l| l.get("value"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        return Some((title.to_string(), artist, album, cover_url, lyrics));
    }
    None
}

fn search_musicbrainz(
    agent: &Agent,
    ref_title: &str,
    ref_artist: &str,
    ref_album: &str,
    dur_secs: u64,
) -> Option<(String, String, String, String)> {
    thread::sleep(Duration::from_millis(1200));
    let q = if ref_artist.is_empty() {
        format!("recording:\"{}\"", ref_title)
    } else {
        format!("recording:\"{}\" AND artist:\"{}\"", ref_title, ref_artist)
    };
    let url = format!(
        "https://musicbrainz.org/ws/2/recording?query={}&fmt=json&limit=8",
        percent_encode(&q)
    );
    let json = get_json(agent, &url)?;
    let recs = json.get("recordings")?.as_array()?;

    let mut best: Option<(i32, (String, String, String, String))> = None;
    for rec in recs {
        let Some(mb_title) = rec.get("title").and_then(|v| v.as_str()) else { continue };
        let mb_artist = rec
            .get("artist-credit")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let cand_dur = rec.get("length").and_then(|v| v.as_u64()).unwrap_or(0) / 1000;

        if !titles_match(ref_title, mb_title) {
            continue;
        }
        if !artists_match(ref_artist, mb_artist) {
            continue;
        }
        if !duration_matches(dur_secs, cand_dur) {
            continue;
        }

        let release = rec.get("releases").and_then(|v| v.as_array()).and_then(|a| a.first());
        let mb_album = release
            .and_then(|r| r.get("title"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let cover_url = release
            .and_then(|r| r.get("id"))
            .and_then(|v| v.as_str())
            .map(|id| format!("https://coverartarchive.org/release/{}/front-500", id))
            .unwrap_or_default();

        let mut score = album_score(ref_album, &mb_album);
        if normalize_cmp(ref_title) == normalize_cmp(mb_title) {
            score += 30;
        }
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, (mb_title.to_string(), mb_artist.to_string(), mb_album, cover_url)));
        }
    }
    best.map(|(_, v)| v)
}

fn search_genius_metadata(
    agent: &Agent,
    query: &str,
    ref_title: &str,
    ref_artist: &str,
    need_album: bool,
) -> Option<(String, String, String, String)> {
    const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
    let url = format!(
        "https://genius.com/api/search/multi?per_page=5&q={}",
        percent_encode(query)
    );
    let json = get_json_with_headers(agent, &url, &[("User-Agent", UA)])?;
    let sections = json.get("response")?.get("sections")?.as_array()?;

    for sec in sections {
        if sec.get("type").and_then(|v| v.as_str()) != Some("song") {
            continue;
        }
        let Some(hits) = sec.get("hits").and_then(|v| v.as_array()) else { continue };
        for hit in hits {
            let Some(res) = hit.get("result") else { continue };
            let Some(title) = res.get("title").and_then(|v| v.as_str()) else { continue };
            let artist = res
                .get("primary_artist")
                .and_then(|a| a.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("");

            if !titles_match(ref_title, title) {
                continue;
            }
            if !artists_match(ref_artist, artist) {
                continue;
            }

            let cover_url = res
                .get("song_art_image_url")
                .or_else(|| res.get("header_image_url"))
                .and_then(|v| v.as_str())
                .filter(|u| !u.contains("default_cover"))
                .unwrap_or("")
                .to_string();

            let mut album = String::new();
            if need_album {
                if let Some(song_id) = res.get("id").and_then(|v| v.as_u64()) {
                    let detail_url = format!("https://genius.com/api/songs/{}", song_id);
                    if let Some(djson) = get_json_with_headers(agent, &detail_url, &[("User-Agent", UA)]) {
                        if let Some(alb_name) = djson
                            .get("response")
                            .and_then(|r| r.get("song"))
                            .and_then(|s| s.get("album"))
                            .and_then(|a| a.get("name"))
                            .and_then(|v| v.as_str())
                        {
                            album = alb_name.to_string();
                        }
                    }
                }
            }
            return Some((title.to_string(), artist.to_string(), album, cover_url));
        }
    }
    None
}

fn pick_lrclib_item(
    arr: &[Value],
    title: &str,
    artist: &str,
    ref_album: &str,
    dur_secs: u64,
) -> (Option<String>, Option<String>, Option<String>) {
    let mut best: Option<(i32, (String, String, Option<String>))> = None;
    for item in arr.iter().take(12) {
        let cand_title = item.get("trackName").and_then(|v| v.as_str()).unwrap_or("");
        let cand_art = item.get("artistName").and_then(|v| v.as_str()).unwrap_or("");
        let cand_alb = item.get("albumName").and_then(|v| v.as_str()).unwrap_or("");
        let cand_dur = item.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;

        if !titles_match(title, cand_title) {
            continue;
        }
        if !artists_match(artist, cand_art) {
            continue;
        }
        if !duration_matches(dur_secs, cand_dur) {
            continue;
        }

        let lyr = item
            .get("syncedLyrics")
            .and_then(|v| v.as_str())
            .or_else(|| item.get("plainLyrics").and_then(|v| v.as_str()))
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string());
        if let Some(l) = lyr {
            let mut score = album_score(ref_album, cand_alb);
            if normalize_cmp(title) == normalize_cmp(cand_title) {
                score += 30;
            }
            if !artist.is_empty() && artists_match(artist, cand_art) && !has_non_latin(cand_art) {
                score += 20;
            }
            if l.contains('[') {
                score += 10;
            }
            let alb_opt = if cand_alb.trim().is_empty() {
                None
            } else {
                Some(cand_alb.to_string())
            };
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, (l, cand_art.to_string(), alb_opt)));
            }
        }
    }
    if let Some((_, (l, a, al))) = best {
        (Some(l), Some(a), al)
    } else {
        (None, None, None)
    }
}

fn search_lrclib(
    agent: &Agent,
    title: &str,
    artist: &str,
    ref_album: &str,
    dur_secs: u64,
) -> (Option<String>, Option<String>, Option<String>) {
    if !artist.is_empty() && dur_secs > 0 {
        let url = format!(
            "https://lrclib.net/api/get?artist_name={}&track_name={}&duration={}",
            percent_encode(artist),
            percent_encode(title),
            dur_secs
        );
        if let Some(json) = get_json(agent, &url) {
            let cand_title = json.get("trackName").and_then(|v| v.as_str()).unwrap_or(title);
            let cand_dur = json.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
            if titles_match(title, cand_title) && duration_matches(dur_secs, cand_dur) {
                let lyr = json
                    .get("syncedLyrics")
                    .and_then(|v| v.as_str())
                    .or_else(|| json.get("plainLyrics").and_then(|v| v.as_str()))
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string());
                let alb = json.get("albumName").and_then(|v| v.as_str()).map(|s| s.to_string());
                let art = json.get("artistName").and_then(|v| v.as_str()).map(|s| s.to_string());
                if lyr.is_some() {
                    return (lyr, art, alb);
                }
            }
        }
    }

    let q = if artist.is_empty() {
        title.to_string()
    } else {
        format!("{} {}", artist, title)
    };
    let url = format!("https://lrclib.net/api/search?q={}", percent_encode(&q));
    if let Some(json) = get_json(agent, &url) {
        if let Some(arr) = json.as_array() {
            let res = pick_lrclib_item(arr, title, artist, ref_album, dur_secs);
            if res.0.is_some() {
                return res;
            }
        }
    }

    if !artist.is_empty() {
        let url_t = format!(
            "https://lrclib.net/api/search?track_name={}",
            percent_encode(title)
        );
        if let Some(json) = get_json(agent, &url_t) {
            if let Some(arr) = json.as_array() {
                let res = pick_lrclib_item(arr, title, artist, ref_album, dur_secs);
                if res.0.is_some() {
                    return res;
                }
            }
        }
    }

    (None, None, None)
}

fn clean_netease_lyric(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lines: Vec<&str> = trimmed.lines().collect();
    let meaningful = lines
        .iter()
        .filter(|l| {
            let s = l.trim();
            !s.is_empty() && !s.contains("纯音乐，请欣赏") && !s.contains("纯音乐,请欣赏")
        })
        .count();
    if meaningful == 0 {
        return None;
    }
    Some(trimmed.to_string())
}

fn search_netease_lyrics(
    agent: &Agent,
    title: &str,
    artist: &str,
    ref_album: &str,
    dur_secs: u64,
) -> (Option<String>, Option<String>, Option<String>) {
    const HDRS: [(&str, &str); 2] = [
        ("Referer", "https://music.163.com"),
        ("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"),
    ];

    let mut queries = Vec::new();
    if !artist.is_empty() {
        queries.push(format!("{} {}", artist, title));
    }
    queries.push(title.to_string());
    if let Some(tail) = non_latin_tail(title) {
        queries.push(tail.to_string());
    }

    for q in queries {
        let url = format!(
            "https://music.163.com/api/search/get/web?s={}&type=1&offset=0&total=true&limit=10",
            percent_encode(&q)
        );
        let Some(json) = get_json_with_headers(agent, &url, &HDRS) else { continue };
        let Some(songs) = json.get("result").and_then(|r| r.get("songs")).and_then(|s| s.as_array()) else {
            continue;
        };

        let mut cands: Vec<(i32, u64, String, String)> = Vec::new();
        for song in songs {
            let Some(sid) = song.get("id").and_then(|v| v.as_u64()) else { continue };
            let Some(cand_title) = song.get("name").and_then(|v| v.as_str()) else { continue };
            let cand_dur = song.get("duration").and_then(|v| v.as_u64()).unwrap_or(0) / 1000;
            let cand_art = song
                .get("artists")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|x| x.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let cand_alb = song
                .get("album")
                .and_then(|a| a.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("");

            if !titles_match(title, cand_title) {
                continue;
            }
            if !artists_match(artist, cand_art) {
                continue;
            }
            if !duration_matches(dur_secs, cand_dur) {
                continue;
            }

            let mut score = album_score(ref_album, cand_alb);
            if normalize_cmp(title) == normalize_cmp(cand_title) {
                score += 30;
            }
            if !artist.is_empty() && artists_match(artist, cand_art) && !has_non_latin(cand_art) {
                score += 20;
            }
            cands.push((score, sid, cand_art.to_string(), cand_alb.to_string()));
        }

        cands.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, sid, cand_art, cand_alb) in cands.into_iter().take(3) {
            let lrc_url = format!(
                "https://music.163.com/api/song/lyric?id={}&lv=1&kv=1&tv=-1",
                sid
            );
            let Some(ljson) = get_json_with_headers(agent, &lrc_url, &HDRS) else { continue };
            if ljson.get("nolyric").and_then(|v| v.as_bool()) == Some(true)
                || ljson.get("pureMusic").and_then(|v| v.as_bool()) == Some(true)
            {
                continue;
            }
            let raw_lrc = ljson
                .get("lrc")
                .and_then(|l| l.get("lyric"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if let Some(cleaned) = clean_netease_lyric(raw_lrc) {
                let art_opt = if cand_art.trim().is_empty() { None } else { Some(cand_art) };
                let alb_opt = if cand_alb.trim().is_empty() { None } else { Some(cand_alb) };
                return (Some(cleaned), art_opt, alb_opt);
            }
        }
    }
    (None, None, None)
}

fn search_lyrics_ovh(agent: &Agent, title: &str, artist: &str) -> Option<String> {
    if artist.trim().is_empty() || title.trim().is_empty() {
        return None;
    }
    let url = format!(
        "https://api.lyrics.ovh/v1/{}/{}",
        percent_encode_path(artist),
        percent_encode_path(title)
    );
    let json = get_json(agent, &url)?;
    json.get("lyrics")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

fn calc_found_pct(
    missing: &MissingInfo,
    found_artist: &Option<String>,
    found_album: &Option<String>,
    has_cover: bool,
    found_lyrics: &Option<String>,
) -> u8 {
    let total = (missing.need_artist as u8)
        + (missing.need_album as u8)
        + (missing.need_cover as u8)
        + (missing.need_lyrics as u8);
    if total == 0 {
        return 100;
    }
    let got = ((missing.need_artist && found_artist.is_some()) as u8)
        + ((missing.need_album && found_album.is_some()) as u8)
        + ((missing.need_cover && has_cover) as u8)
        + ((missing.need_lyrics && found_lyrics.is_some()) as u8);
    ((got as f32 / total as f32) * 100.0).round() as u8
}

pub fn fetch_for_track<F: FnMut(u8, &str)>(
    path: PathBuf,
    raw_title: String,
    raw_artist: String,
    raw_album: String,
    dur_secs: u64,
    missing: MissingInfo,
    mut on_progress: F,
) -> FetchedMetadata {
    let agent = make_agent();
    let (clean_title, clean_artist) = sanitize_title_and_artist(&raw_title, &raw_artist);
    let query = if clean_artist.is_empty() {
        clean_title.clone()
    } else {
        format!("{} {}", clean_artist, clean_title)
    };

    let title_had_junk = clean_title != raw_title;
    let mut found_title: Option<String> = None;
    let mut found_artist: Option<String> = None;
    let mut found_album: Option<String> = None;
    let mut cover_url = String::new();
    let mut cover_bytes: Option<Vec<u8>> = None;
    let mut found_lyrics: Option<String> = None;
    let mut sources: Vec<&'static str> = Vec::new();

    let need_meta_or_cover = missing.need_artist || missing.need_album || missing.need_cover;

    if need_meta_or_cover {
        on_progress(0, "Mencari di iTunes...");
        let mut itunes_queries = vec![query.clone()];
        if clean_title != query {
            itunes_queries.push(clean_title.clone());
        }
        if let Some(tail) = non_latin_tail(&clean_title) {
            itunes_queries.push(tail.to_string());
        }

        let mut best_itunes: Option<(i32, (String, String, String, String))> = None;
        for iq in itunes_queries {
            for country in ["id", "us", "jp"] {
                if let Some((sc, data)) =
                    search_itunes_scored(&agent, &iq, &clean_title, &clean_artist, &raw_album, dur_secs, country)
                {
                    if best_itunes.as_ref().map(|(bs, _)| sc > *bs).unwrap_or(true) {
                        best_itunes = Some((sc, data));
                    }
                    if sc >= 65 {
                        break;
                    }
                }
            }
            if best_itunes.as_ref().map(|(bs, _)| *bs >= 65).unwrap_or(false) {
                break;
            }
        }

        if let Some((_, (t, a, al, cov))) = best_itunes {
            if title_had_junk && !t.is_empty() { found_title = Some(t); }
            if missing.need_artist {
                if !clean_artist.is_empty() && !has_non_latin(&clean_artist) && has_non_latin(&a) {
                    found_artist = Some(clean_artist.clone());
                } else if !a.is_empty() {
                    found_artist = Some(a);
                }
            }
            if missing.need_album && !al.is_empty() { found_album = Some(al); }
            if missing.need_cover && !cov.is_empty() { cover_url = cov; }
            sources.push("iTunes");
        }
        thread::sleep(Duration::from_millis(180));
    }

    let still_missing_meta = (missing.need_artist && found_artist.is_none())
        || (missing.need_album && found_album.is_none())
        || (missing.need_cover && cover_url.is_empty());

    if still_missing_meta || missing.need_lyrics {
        on_progress(
            calc_found_pct(&missing, &found_artist, &found_album, cover_bytes.is_some(), &found_lyrics),
            "Mencari di VocaDB...",
        );
        if let Some((t, a, al, cov, v_lyr)) = search_vocadb(&agent, &query, &clean_title, dur_secs) {
            if title_had_junk && found_title.is_none() && !t.is_empty() { found_title = Some(t); }
            if missing.need_artist && found_artist.is_none() && !a.is_empty() { found_artist = Some(a); }
            if missing.need_album && found_album.is_none() && !al.is_empty() { found_album = Some(al); }
            if missing.need_cover && cover_url.is_empty() && !cov.is_empty() { cover_url = cov; }
            if missing.need_lyrics && found_lyrics.is_none() { found_lyrics = v_lyr; }
            sources.push("VocaDB");
        }
    }

    let still_need_mb = (missing.need_artist && found_artist.is_none())
        || (missing.need_album && found_album.is_none())
        || (missing.need_cover && cover_url.is_empty());

    if still_need_mb {
        on_progress(
            calc_found_pct(&missing, &found_artist, &found_album, cover_bytes.is_some(), &found_lyrics),
            "Mencari di MusicBrainz...",
        );
        let search_a = found_artist.as_deref().unwrap_or(&clean_artist);
        let search_t = found_title.as_deref().unwrap_or(&clean_title);
        if let Some((t, a, al, cov)) = search_musicbrainz(&agent, search_t, search_a, &raw_album, dur_secs) {
            if title_had_junk && found_title.is_none() && !t.is_empty() { found_title = Some(t); }
            if missing.need_artist && found_artist.is_none() {
                if !clean_artist.is_empty() && !has_non_latin(&clean_artist) && has_non_latin(&a) {
                    found_artist = Some(clean_artist.clone());
                } else if !a.is_empty() {
                    found_artist = Some(a);
                }
            }
            if missing.need_album && found_album.is_none() && !al.is_empty() { found_album = Some(al); }
            if missing.need_cover && cover_url.is_empty() && !cov.is_empty() { cover_url = cov; }
            sources.push("MusicBrainz");
        }
    }

    let still_need_genius = (missing.need_artist && found_artist.is_none())
        || (missing.need_album && found_album.is_none())
        || (missing.need_cover && cover_url.is_empty());

    if still_need_genius {
        on_progress(
            calc_found_pct(&missing, &found_artist, &found_album, cover_bytes.is_some(), &found_lyrics),
            "Mencari metadata di Genius...",
        );
        let search_a = found_artist.as_deref().unwrap_or(&clean_artist);
        let search_t = found_title.as_deref().unwrap_or(&clean_title);
        let g_query = if search_a.is_empty() {
            search_t.to_string()
        } else {
            format!("{} {}", search_a, search_t)
        };
        if let Some((t, a, al, cov)) =
            search_genius_metadata(&agent, &g_query, search_t, search_a, missing.need_album && found_album.is_none())
        {
            if title_had_junk && found_title.is_none() && !t.is_empty() { found_title = Some(t); }
            if missing.need_artist && found_artist.is_none() && !a.is_empty() {
                if !clean_artist.is_empty() && !has_non_latin(&clean_artist) && has_non_latin(&a) {
                    found_artist = Some(clean_artist.clone());
                } else {
                    found_artist = Some(a);
                }
            }
            if missing.need_album && found_album.is_none() && !al.is_empty() { found_album = Some(al); }
            if missing.need_cover && cover_url.is_empty() && !cov.is_empty() { cover_url = cov; }
            sources.push("Genius");
        }
    }

    if missing.need_cover && !cover_url.is_empty() && cover_bytes.is_none() {
        on_progress(
            calc_found_pct(&missing, &found_artist, &found_album, false, &found_lyrics),
            "Mengunduh cover...",
        );
        if let Ok(mut resp) = agent.get(&cover_url).call() {
            if let Ok(bytes) = resp.body_mut().with_config().limit(5 * 1024 * 1024).read_to_vec() {
                if !bytes.is_empty() {
                    cover_bytes = Some(bytes);
                }
            }
        }
    }

    if missing.need_lyrics && found_lyrics.is_none() {
        on_progress(
            calc_found_pct(&missing, &found_artist, &found_album, cover_bytes.is_some(), &found_lyrics),
            "Mencari lirik di LRCLIB...",
        );
        let lyr_t = found_title.as_deref().unwrap_or(&clean_title);
        let lyr_a = found_artist.as_deref().unwrap_or(&clean_artist);
        let (lrc, l_art, l_alb) = search_lrclib(&agent, lyr_t, lyr_a, &raw_album, dur_secs);
        if let Some(l) = lrc {
            found_lyrics = Some(l);
            sources.push("LRCLIB");
        }
        if missing.need_artist && found_artist.is_none() {
            if let Some(a) = l_art.filter(|s| !s.trim().is_empty()) {
                if !clean_artist.is_empty() && !has_non_latin(&clean_artist) && has_non_latin(&a) {
                    found_artist = Some(clean_artist.clone());
                } else {
                    found_artist = Some(a);
                }
            }
        }
        if missing.need_album && found_album.is_none() {
            found_album = l_alb.filter(|s| !s.trim().is_empty());
        }
    }

    if missing.need_lyrics && found_lyrics.is_none() {
        on_progress(
            calc_found_pct(&missing, &found_artist, &found_album, cover_bytes.is_some(), &found_lyrics),
            "Mencari lirik di NetEase...",
        );
        let lyr_t = found_title.as_deref().unwrap_or(&clean_title);
        let lyr_a = found_artist.as_deref().unwrap_or(&clean_artist);
        let (lrc, n_art, n_alb) = search_netease_lyrics(&agent, lyr_t, lyr_a, &raw_album, dur_secs);
        if let Some(l) = lrc {
            found_lyrics = Some(l);
            sources.push("NetEase");
        }
        if missing.need_artist && found_artist.is_none() {
            if let Some(a) = n_art.filter(|s| !s.trim().is_empty()) {
                if !clean_artist.is_empty() && !has_non_latin(&clean_artist) && has_non_latin(&a) {
                    found_artist = Some(clean_artist.clone());
                } else {
                    found_artist = Some(a);
                }
            }
        }
        if missing.need_album && found_album.is_none() {
            found_album = n_alb.filter(|s| !s.trim().is_empty());
        }
    }

    if missing.need_lyrics && found_lyrics.is_none() {
        on_progress(
            calc_found_pct(&missing, &found_artist, &found_album, cover_bytes.is_some(), &found_lyrics),
            "Mencari lirik di Lyrics.ovh...",
        );
        let lyr_t = found_title.as_deref().unwrap_or(&clean_title);
        let lyr_a = found_artist.as_deref().unwrap_or(&clean_artist);
        if let Some(plain) = search_lyrics_ovh(&agent, lyr_t, lyr_a) {
            found_lyrics = Some(plain);
            sources.push("Lyrics.ovh");
        }
    }

    if title_had_junk && found_title.is_none() && !sources.is_empty() && !clean_title.is_empty() {
        found_title = Some(clean_title);
    }

    let final_pct = calc_found_pct(&missing, &found_artist, &found_album, cover_bytes.is_some(), &found_lyrics);
    on_progress(final_pct, "Selesai");

    let source_note = if sources.is_empty() {
        "Tidak ada hasil yang cocok akurat".to_string()
    } else {
        format!("Selesai ({})", sources.join(" + "))
    };

    FetchedMetadata {
        path,
        title: found_title,
        artist: found_artist,
        album: found_album,
        cover_bytes,
        lyrics: found_lyrics,
        source_note,
    }
}

pub fn save_fetched_to_file(meta: &FetchedMetadata) {
    if meta.title.is_none()
        && meta.artist.is_none()
        && meta.album.is_none()
        && meta.lyrics.is_none()
        && meta.cover_bytes.is_none()
    {
        return;
    }

    if let Some(lyr) = &meta.lyrics {
        let dir = lyrics_cache_dir();
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(lyrics_path_for(&meta.path), lyr);
    }

    if let Ok(mut tagged) = lofty::read_from_path(&meta.path) {
        let ptype = tagged.primary_tag_type();
        if tagged.primary_tag_mut().is_none() {
            tagged.insert_tag(Tag::new(ptype));
        }
        let has_primary = tagged.primary_tag().is_some();
        let tag_opt = if has_primary {
            tagged.primary_tag_mut()
        } else {
            tagged.first_tag_mut()
        };

        if let Some(tag) = tag_opt {
            if let Some(t) = &meta.title {
                tag.set_title(t.clone());
            }
            if let Some(a) = &meta.artist {
                tag.set_artist(a.clone());
            }
            if let Some(al) = &meta.album {
                tag.set_album(al.clone());
            }
            if let Some(lyr) = &meta.lyrics {
                tag.insert_text(ItemKey::Lyrics, lyr.clone());
            }
            if let Some(bytes) = &meta.cover_bytes {
                let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
                    MimeType::Png
                } else {
                    MimeType::Jpeg
                };
                let pic = Picture::unchecked(bytes.clone())
                    .pic_type(PictureType::CoverFront)
                    .mime_type(mime)
                    .build();
                tag.push_picture(pic);
            }
        }
        let _ = tagged.save_to_path(&meta.path, WriteOptions::default());
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ArtistInfo {
    pub name: String,
    pub genre: String,
    pub country: String,
    pub formed_year: String,
    pub fans: u64,
    pub albums_count: u64,
    pub bio: String,
    pub has_avatar: bool,
}

pub fn artists_cache_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("pemutar_musik").join("artists")
}

fn artist_hash(name: &str) -> String {
    let mut hash: u64 = 14695981039346656037;
    for b in name.trim().to_lowercase().as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("{:016x}", hash)
}

pub fn artist_info_path(name: &str) -> PathBuf {
    artists_cache_dir().join(format!("{}.json", artist_hash(name)))
}

pub fn artist_avatar_path(name: &str) -> PathBuf {
    artists_cache_dir().join(format!("{}.jpg", artist_hash(name)))
}

#[allow(dead_code)]
pub fn load_cached_artist(name: &str) -> Option<ArtistInfo> {
    let raw = fs::read_to_string(artist_info_path(name)).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    Some(ArtistInfo {
        name: v.get("name").and_then(|x| x.as_str()).unwrap_or(name).to_string(),
        genre: v.get("genre").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        country: v.get("country").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        formed_year: v.get("formed_year").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        fans: v.get("fans").and_then(|x| x.as_u64()).unwrap_or(0),
        albums_count: v.get("albums_count").and_then(|x| x.as_u64()).unwrap_or(0),
        bio: v.get("bio").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        has_avatar: artist_avatar_path(name).exists(),
    })
}

#[allow(dead_code)]
pub fn fetch_and_save_artist(name: &str) -> Option<ArtistInfo> {
    let clean = name.trim();
    if clean.is_empty() || clean == "Artis Tidak Diketahui" {
        return None;
    }
    let agent = make_agent();
    let mut pic_url = String::new();
    let mut fans = 0u64;
    let mut albums_count = 0u64;
    let mut genre = String::new();
    let mut country = String::new();
    let mut formed_year = String::new();
    let mut bio = String::new();

    let dz_url = format!("https://api.deezer.com/search/artist?q={}&limit=5", percent_encode(clean));
    if let Some(dz) = get_json(&agent, &dz_url) {
        if let Some(arr) = dz.get("data").and_then(|d| d.as_array()) {
            let picked = arr
                .iter()
                .find(|it| it.get("name").and_then(|x| x.as_str()).map(|s| s.eq_ignore_ascii_case(clean)).unwrap_or(false))
                .or_else(|| arr.first());
            if let Some(it) = picked {
                pic_url = it
                    .get("picture_big")
                    .or_else(|| it.get("picture_medium"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                fans = it.get("nb_fan").and_then(|x| x.as_u64()).unwrap_or(0);
                albums_count = it.get("nb_album").and_then(|x| x.as_u64()).unwrap_or(0);
            }
        }
    }

    let adb_url = format!("https://www.theaudiodb.com/api/v1/json/2/search.php?s={}", percent_encode(clean));
    if let Some(adb) = get_json(&agent, &adb_url) {
        if let Some(it) = adb.get("artists").and_then(|a| a.as_array()).and_then(|a| a.first()) {
            if pic_url.is_empty() {
                pic_url = it.get("strArtistThumb").and_then(|x| x.as_str()).unwrap_or("").to_string();
            }
            genre = it.get("strGenre").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            country = it.get("strCountry").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            formed_year = it.get("intFormedYear").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            bio = it.get("strBiographyEN").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        }
    }

    if genre.is_empty() {
        let it_url = format!("https://itunes.apple.com/search?term={}&entity=musicArtist&limit=3", percent_encode(clean));
        if let Some(it_json) = get_json(&agent, &it_url) {
            if let Some(it) = it_json.get("results").and_then(|r| r.as_array()).and_then(|a| a.first()) {
                genre = it.get("primaryGenreName").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            }
        }
    }

    let _ = fs::create_dir_all(artists_cache_dir());
    let mut has_avatar = artist_avatar_path(clean).exists();
    if !pic_url.is_empty() && !has_avatar {
        if let Ok(mut resp) = agent.get(&pic_url).call() {
            if let Ok(bytes) = resp.body_mut().with_config().limit(4 * 1024 * 1024).read_to_vec() {
                if !bytes.is_empty() && fs::write(artist_avatar_path(clean), bytes).is_ok() {
                    has_avatar = true;
                }
            }
        }
    }

    let json_obj = serde_json::json!({
        "name": clean,
        "genre": genre,
        "country": country,
        "formed_year": formed_year,
        "fans": fans,
        "albums_count": albums_count,
        "bio": bio
    });
    let _ = fs::write(artist_info_path(clean), json_obj.to_string());

    Some(ArtistInfo {
        name: clean.to_string(),
        genre,
        country,
        formed_year,
        fans,
        albums_count,
        bio,
        has_avatar,
    })
}

#[allow(dead_code)]
pub fn cleanup_unused_artists(active_artists: &[String]) {
    let dir = artists_cache_dir();
    if !dir.exists() {
        return;
    }
    let mut keep_files = std::collections::HashSet::new();
    for a in active_artists {
        let clean = a.trim();
        if !clean.is_empty() && clean != "Artis Tidak Diketahui" {
            let h = artist_hash(clean);
            keep_files.insert(format!("{}.json", h));
            keep_files.insert(format!("{}.jpg", h));
        }
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                if !keep_files.contains(fname) {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }
}