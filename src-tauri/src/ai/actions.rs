use crate::win32::awareness::read_desktop_context;
use serde::Deserialize;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Deserialize)]
struct PsStartApp {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "AppID")]
    app_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InstalledStartApp {
    pub name: String,
    pub norm_name: String,
    pub app_id: String,
}

static INSTALLED_APPS_CACHE: OnceLock<Mutex<Vec<InstalledStartApp>>> = OnceLock::new();

fn load_windows_start_apps() -> Vec<InstalledStartApp> {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-StartApps | Select-Object Name,AppID | ConvertTo-Json -Compress",
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(output) = cmd.output() {
            if output.status.success() {
                let raw = String::from_utf8_lossy(&output.stdout);
                let mut list: Vec<InstalledStartApp> = Vec::new();
                if let Ok(items) = serde_json::from_str::<Vec<PsStartApp>>(raw.trim()) {
                    for it in items {
                        if let (Some(n), Some(id)) = (it.name, it.app_id) {
                            let clean_n = n.trim().to_string();
                            let clean_id = id.trim().to_string();
                            if !clean_n.is_empty() && !clean_id.is_empty() {
                                list.push(InstalledStartApp {
                                    norm_name: clean_n.to_ascii_lowercase(),
                                    name: clean_n,
                                    app_id: clean_id,
                                });
                            }
                        }
                    }
                    return list;
                }
            }
        }
        Vec::new()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn get_installed_apps(force_refresh: bool) -> Vec<InstalledStartApp> {
    let lock = INSTALLED_APPS_CACHE.get_or_init(|| Mutex::new(load_windows_start_apps()));
    let mut guard = lock.lock().unwrap();
    if force_refresh || guard.is_empty() {
        let fresh = load_windows_start_apps();
        if !fresh.is_empty() {
            *guard = fresh;
        }
    }
    guard.clone()
}

pub fn clean_app_query(raw: &str) -> String {
    let cleaned = raw
        .trim()
        .to_ascii_lowercase()
        .replace("desktop app", " ")
        .replace("application", " ");
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|w| !matches!(*w, "open" | "launch" | "start" | "run" | "the" | "app" | "program" | "please" | "for" | "me"))
        .collect();
    words.join(" ")
}

pub fn score_installed_app(app_norm: &str, query: &str) -> u32 {
    if query.is_empty() || query.len() < 2 {
        return 0;
    }
    if app_norm == query {
        return 100;
    }
    if app_norm.starts_with(&format!("{query} ")) || app_norm.starts_with(query) {
        // Penalize long auxiliary entries ("VLC media player - reset preferences")
        let penalty = (app_norm.len().saturating_sub(query.len()) / 4).min(20) as u32;
        return 90u32.saturating_sub(penalty);
    }
    let q_words: Vec<&str> = query.split_whitespace().collect();
    if !q_words.is_empty() && q_words.iter().all(|w| w.len() >= 2 && app_norm.contains(w)) {
        let penalty = (app_norm.len() / 5).min(25) as u32;
        return 75u32.saturating_sub(penalty);
    }
    0
}

fn find_and_launch_installed_app(raw_query: &str) -> Option<Result<(&'static str, String), String>> {
    let clean_q = clean_app_query(raw_query);
    if clean_q.is_empty()
        || matches!(
            clean_q.as_str(),
            "browser" | "chrome" | "google" | "edge" | "d drive" | "d:" | "drive d" | "downloads" | "documents"
        )
    {
        return None;
    }

    let mut apps = get_installed_apps(false);
    let mut best: Option<(u32, InstalledStartApp)> = None;
    for app in &apps {
        let sc = score_installed_app(&app.norm_name, &clean_q);
        if sc >= 60 {
            if best.as_ref().map(|(bs, _)| sc > *bs).unwrap_or(true) {
                best = Some((sc, app.clone()));
            }
        }
    }

    // Retry once with refreshed StartApps list in case user newly installed an app
    if best.is_none() {
        apps = get_installed_apps(true);
        for app in &apps {
            let sc = score_installed_app(&app.norm_name, &clean_q);
            if sc >= 60 {
                if best.as_ref().map(|(bs, _)| sc > *bs).unwrap_or(true) {
                    best = Some((sc, app.clone()));
                }
            }
        }
    }

    let (_, chosen) = best?;
    #[cfg(windows)]
    {
        let shell_arg = format!("shell:AppsFolder\\{}", chosen.app_id);
        match spawn_detached("explorer.exe", &[&shell_arg]) {
            Ok(()) => Some(Ok((
                "open:installed_app",
                format!("Opened {} (installed app)", chosen.name),
            ))),
            Err(e) => Some(Err(format!("Found {} but couldn't launch it: {e}", chosen.name))),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = chosen;
        None
    }
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserTarget {
    Default,
    Chrome,
    Edge,
}

impl BrowserTarget {
    pub fn label(self) -> &'static str {
        match self {
            BrowserTarget::Chrome => "Google Chrome",
            BrowserTarget::Edge => "Microsoft Edge",
            BrowserTarget::Default => "your default browser",
        }
    }
}

pub fn detect_requested_browser(lower: &str) -> BrowserTarget {
    if lower.contains("chrome") {
        BrowserTarget::Chrome
    } else if lower.contains("edge") || lower.contains("msedge") {
        BrowserTarget::Edge
    } else {
        BrowserTarget::Default
    }
}

fn find_chrome_exe() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(pf) = std::env::var("PROGRAMFILES") {
        candidates.push(PathBuf::from(pf).join("Google\\Chrome\\Application\\chrome.exe"));
    }
    if let Ok(pf86) = std::env::var("PROGRAMFILES(X86)") {
        candidates.push(PathBuf::from(pf86).join("Google\\Chrome\\Application\\chrome.exe"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("Google\\Chrome\\Application\\chrome.exe"));
    }
    candidates.into_iter().find(|p| p.exists())
}

pub fn open_url_in_browser(url: &str, browser: BrowserTarget) -> Result<(), String> {
    #[cfg(windows)]
    {
        match browser {
            BrowserTarget::Chrome => {
                if let Some(chrome) = find_chrome_exe() {
                    if spawn_detached(&chrome.to_string_lossy(), &[url]).is_ok() {
                        return Ok(());
                    }
                }
                if Command::new("cmd")
                    .args(["/C", "start", "", "chrome", url])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
                open_via_shell(url)
            }
            BrowserTarget::Edge => {
                if Command::new("cmd")
                    .args(["/C", "start", "", "msedge", url])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
                open_via_shell(url)
            }
            BrowserTarget::Default => open_via_shell(url),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (url, browser);
        Err("Browser launching is supported on Windows".to_string())
    }
}

/// Extracts a clean YouTube query from natural language like:
/// "open youtube in google chrome and play a video of animator vs animations video"
pub fn extract_youtube_query(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    for noise in [
        "in google chrome",
        "on google chrome",
        "using google chrome",
        "using chrome",
        "in chrome",
        "in microsoft edge",
        "in edge",
        "open youtube and",
        "open youtube,",
        "open youtube",
        "launch youtube",
        "go to youtube and",
        "go to youtube",
        "on youtube",
        "in youtube",
        "and play a video of",
        "and play video of",
        "play a video of",
        "play video of",
        "play a video",
        "play video",
        "watch a video of",
        "watch video of",
        "search youtube for",
        "search on youtube",
        "and play",
        "and watch",
        "please",
    ] {
        s = s.replace(noise, " ");
    }
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| !matches!(*w, "play" | "watch" | "open" | "video" | "videos" | "the" | "a"))
        .collect();
    words.join(" ")
}

/// Resolves the top playable YouTube watch URL (`watch?v=<id>&autoplay=1`) via public YouTube search HTML,
/// falling back cleanly to YouTube search results if offline.
pub fn resolve_youtube_watch_url(query: &str) -> (String, bool) {
    let search_url = format!(
        "https://www.youtube.com/results?search_query={}",
        percent_encode_query(query)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(Duration::from_secs(6))
        .build();

    if let Ok(resp) = agent
        .get(&search_url)
        .set(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .call()
    {
        if let Ok(html) = resp.into_string() {
            // Find first real 11-char `"videoId":"XXXXXXXXXXX"` in ytInitialData JSON
            let marker = "\"videoId\":\"";
            let mut offset = 0;
            while let Some(pos) = html[offset..].find(marker) {
                let id_start = offset + pos + marker.len();
                if id_start + 11 <= html.len() {
                    let candidate = &html[id_start..id_start + 11];
                    let valid = candidate
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                    let ends_quote = html.as_bytes().get(id_start + 11) == Some(&b'"');
                    if valid && ends_quote {
                        return (
                            format!("https://www.youtube.com/watch?v={candidate}&autoplay=1"),
                            true,
                        );
                    }
                }
                offset = id_start;
            }
        }
    }

    (search_url, false)
}

pub fn extract_spotify_query(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    for noise in [
        "in google chrome",
        "in chrome",
        "on spotify web",
        "in spotify web",
        "open spotify app",
        "open spotify and",
        "open spotify,",
        "open spotify",
        "launch spotify",
        "on spotify",
        "in spotify",
        "and play the song",
        "and play song",
        "and play a song",
        "and play music",
        "and play",
        "play a song",
        "play song",
        "please",
    ] {
        s = s.replace(noise, " ");
    }
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| !matches!(*w, "play" | "song" | "music" | "track" | "open" | "the" | "a"))
        .collect();
    words.join(" ")
}

pub fn resolve_spotify_track_id(query: &str) -> Option<String> {
    let ddg_url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        percent_encode_query(&format!("site:open.spotify.com/track {query}"))
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(Duration::from_secs(6))
        .build();
    let resp = agent
        .get(&ddg_url)
        .set(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .call()
        .ok()?;
    let html = resp.into_string().ok()?;
    let marker = "open.spotify.com/track/";
    let mut offset = 0;
    while let Some(pos) = html[offset..].find(marker) {
        let id_start = offset + pos + marker.len();
        if id_start + 22 <= html.len() {
            let cand = &html[id_start..id_start + 22];
            if cand.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Some(cand.to_string());
            }
        }
        offset = id_start;
    }
    None
}

pub fn play_spotify_request(raw: &str) -> Result<(&'static str, String), String> {
    let lower = raw.to_ascii_lowercase();
    let browser = detect_requested_browser(&lower);
    let want_web = lower.contains("chrome") || lower.contains("edge") || lower.contains("web") || lower.contains("browser");
    let query = extract_spotify_query(raw);

    if query.is_empty() {
        if want_web {
            open_url_in_browser("https://open.spotify.com", browser)?;
            return Ok(("open:spotify_web", format!("Opened Spotify Web in {}", browser.label())));
        }
        if let Some(res) = find_and_launch_installed_app("spotify") {
            return res;
        }
        open_via_shell("spotify:")?;
        return Ok(("open:spotify", "Launched Spotify Desktop".to_string()));
    }

    if let Some(track_id) = resolve_spotify_track_id(&query) {
        if want_web {
            let web_url = format!("https://open.spotify.com/track/{track_id}");
            open_url_in_browser(&web_url, browser)?;
            return Ok((
                "play:spotify",
                format!("Opened \"{query}\" on Spotify Web in {}", browser.label()),
            ));
        }
        let uri = format!("spotify:track:{track_id}");
        if open_via_shell(&uri).is_ok() {
            return Ok((
                "play:spotify",
                format!("Opened track \"{query}\" inside Spotify Desktop"),
            ));
        }
    }

    if want_web {
        let search_web = format!("https://open.spotify.com/search/{}", percent_encode_query(&query).replace('+', "%20"));
        open_url_in_browser(&search_web, browser)?;
        return Ok((
            "search:spotify",
            format!("Searched \"{query}\" on Spotify Web in {}", browser.label()),
        ));
    }

    let search_uri = format!(
        "spotify:search:{}",
        percent_encode_query(&query).replace('+', "%20")
    );
    open_via_shell(&search_uri)?;
    Ok((
        "play:spotify",
        format!("Searched \"{query}\" directly inside Spotify Desktop"),
    ))
}

pub fn play_youtube_request(raw: &str) -> Result<(&'static str, String), String> {
    let lower = raw.to_ascii_lowercase();
    let browser = detect_requested_browser(&lower);
    let query = extract_youtube_query(raw);

    if query.is_empty() {
        open_url_in_browser("https://www.youtube.com", browser)?;
        return Ok(("open:youtube", format!("Opened YouTube in {}", browser.label())));
    }

    let (url, direct_video) = resolve_youtube_watch_url(&query);
    open_url_in_browser(&url, browser)?;
    if direct_video {
        Ok((
            "play:youtube",
            format!("Playing \"{query}\" on YouTube in {}", browser.label()),
        ))
    } else {
        Ok((
            "search:youtube",
            format!("Searched YouTube for \"{query}\" in {}", browser.label()),
        ))
    }
}

fn spawn_detached(program: &str, args: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn open_via_shell(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        // `cmd /C start "" "<target>"` opens URLs, shell URIs (ms-settings:), folders, and registered apps safely.
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", target]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        Err("App launching is supported on Windows".to_string())
    }
}

pub fn percent_encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

pub fn open_web_search(query: &str, browser: BrowserTarget) -> Result<String, String> {
    let clean = query.trim();
    if clean.is_empty() {
        return Err("Empty search query".to_string());
    }
    let url = format!("https://www.google.com/search?q={}", percent_encode_query(clean));
    open_url_in_browser(&url, browser)?;
    Ok(format!("Opened search for \"{clean}\" in {}", browser.label()))
}

fn resolve_known_website(t: &str) -> Option<(&'static str, &'static str, &'static str)> {
    if t.contains("youtube") || t.contains("youtu.be") {
        return Some(("open:youtube", "https://www.youtube.com", "YouTube"));
    }
    if t.contains("gmail") {
        return Some(("open:gmail", "https://mail.google.com", "Gmail"));
    }
    if t.contains("github") {
        return Some(("open:github", "https://github.com", "GitHub"));
    }
    if t.contains("chatgpt") {
        return Some(("open:chatgpt", "https://chatgpt.com", "ChatGPT"));
    }
    if t.contains("claude") {
        return Some(("open:claude", "https://claude.ai", "Claude"));
    }
    if t.contains("reddit") {
        return Some(("open:reddit", "https://www.reddit.com", "Reddit"));
    }
    if t.contains("netflix") {
        return Some(("open:netflix", "https://www.netflix.com", "Netflix"));
    }
    if t.contains("wikipedia") || t.contains("wiki") {
        return Some(("open:wikipedia", "https://www.wikipedia.org", "Wikipedia"));
    }
    if t.contains("maps") {
        return Some(("open:maps", "https://maps.google.com", "Google Maps"));
    }
    if t.contains("whatsapp") {
        return Some(("open:whatsapp", "https://web.whatsapp.com", "WhatsApp Web"));
    }
    if t.contains("instagram") {
        return Some(("open:instagram", "https://www.instagram.com", "Instagram"));
    }
    if t.contains("spotify") && (t.contains("chrome") || t.contains("edge") || t.contains("web") || t.contains("browser")) {
        return Some(("open:spotify_web", "https://open.spotify.com", "Spotify Web"));
    }
    None
}

pub fn launch_known_app(raw_target: &str) -> Result<(&'static str, String), String> {
    let t = raw_target.trim().to_ascii_lowercase();
    let browser = detect_requested_browser(&t);
    let explicitly_web = t.contains("web")
        || t.contains("chrome")
        || t.contains("edge")
        || t.contains("browser")
        || t.contains("online")
        || t.contains(".com")
        || t.contains(".org")
        || t.contains(".io")
        || t.contains("http");

    // 1. Check explicit web URLs / domains anywhere in phrase (e.g. "open github.com in chrome")
    for token in raw_target.split_whitespace() {
        let tok_clean = token.trim_matches(&[',', ';', '"', '\''][..]);
        let tok_l = tok_clean.to_ascii_lowercase();
        if tok_l.starts_with("http://") || tok_l.starts_with("https://") {
            open_url_in_browser(tok_clean, browser)?;
            return Ok(("open:url", format!("Opened {tok_clean} in {}", browser.label())));
        }
        if tok_l.starts_with("www.")
            || (tok_l.contains('.')
                && (tok_l.ends_with(".com")
                    || tok_l.ends_with(".org")
                    || tok_l.ends_with(".io")
                    || tok_l.ends_with(".net")
                    || tok_l.ends_with(".dev")
                    || tok_l.ends_with(".ai"))
                && !tok_l.ends_with(".exe"))
        {
            let url = format!("https://{tok_clean}");
            open_url_in_browser(&url, browser)?;
            return Ok(("open:url", format!("Opened {url} in {}", browser.label())));
        }
    }

    // 2. If user explicitly requested a web site or browser ("whatsapp web", "youtube", "gmail in chrome"), open in browser
    if explicitly_web || t.contains("youtube") || t.contains("gmail") || t.contains("github") || t.contains("chatgpt") || t.contains("claude") || t.contains("reddit") || t.contains("wikipedia") || t.contains("maps") {
        if let Some((action_id, site_url, label)) = resolve_known_website(&t) {
            open_url_in_browser(site_url, browser)?;
            return Ok((action_id, format!("Opened {label} in {}", browser.label())));
        }
    }

    // 3. Dynamically discover & launch ANY installed Windows desktop or Store app (e.g., WhatsApp Desktop, VLC, Discord, Word, Spotify, Steam)
    if let Some(res) = find_and_launch_installed_app(raw_target) {
        return res;
    }

    // 4. Fallback popular web services if app is not installed locally
    if let Some((action_id, site_url, label)) = resolve_known_website(&t) {
        open_url_in_browser(site_url, browser)?;
        return Ok((action_id, format!("Opened {label} in {}", browser.label())));
    }

    if t.contains("calc") {
        spawn_detached("calc.exe", &[])?;
        return Ok(("open:calculator", "Opened Windows Calculator".to_string()));
    }
    if t.contains("notepad") || t == "notes" {
        spawn_detached("notepad.exe", &[])?;
        return Ok(("open:notepad", "Opened Notepad".to_string()));
    }
    if t.contains("vscode") || t.contains("vs code") || t == "code" {
        if spawn_detached("cmd", &["/C", "code"]).is_err() {
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                let p = PathBuf::from(local).join("Programs\\Microsoft VS Code\\Code.exe");
                if p.exists() {
                    spawn_detached(&p.to_string_lossy(), &[])?;
                    return Ok(("open:vscode", "Opened Visual Studio Code".to_string()));
                }
            }
            return Err("Could not locate Visual Studio Code on PATH or LocalAppData".to_string());
        }
        return Ok(("open:vscode", "Opened Visual Studio Code".to_string()));
    }
    if t.contains("terminal") || t == "wt" || t.contains("powershell") || t == "cmd" {
        if spawn_detached("wt.exe", &[]).is_err() {
            spawn_detached("powershell.exe", &[])?;
        }
        return Ok(("open:terminal", "Opened Terminal".to_string()));
    }
    if t.contains("d:") || t.contains("d drive") || t.contains("drive d") {
        open_via_shell("D:\\")?;
        return Ok(("open:d_drive", "Opened D:\\ Drive in File Explorer".to_string()));
    }
    if t.contains("download") {
        if let Ok(up) = std::env::var("USERPROFILE") {
            let dl = PathBuf::from(up).join("Downloads");
            open_via_shell(&dl.to_string_lossy())?;
            return Ok(("open:downloads", "Opened Downloads folder".to_string()));
        }
    }
    if t.contains("document") {
        if let Ok(up) = std::env::var("USERPROFILE") {
            let docs = PathBuf::from(up).join("Documents");
            open_via_shell(&docs.to_string_lossy())?;
            return Ok(("open:documents", "Opened Documents folder".to_string()));
        }
    }
    if t.contains("explorer") || t.contains("files") || t.contains("file manager") {
        spawn_detached("explorer.exe", &[])?;
        return Ok(("open:explorer", "Opened File Explorer".to_string()));
    }
    if t.contains("paint") {
        spawn_detached("mspaint.exe", &[])?;
        return Ok(("open:paint", "Opened Paint".to_string()));
    }
    if t.contains("task manager") || t.contains("taskmgr") {
        spawn_detached("taskmgr.exe", &[])?;
        return Ok(("open:taskmgr", "Opened Task Manager".to_string()));
    }
    if t.contains("settings") {
        open_via_shell("ms-settings:")?;
        return Ok(("open:settings", "Opened Windows Settings".to_string()));
    }
    if t.contains("clock") || t.contains("alarm") {
        open_via_shell("ms-clock:")?;
        return Ok(("open:clock", "Opened Windows Clock".to_string()));
    }
    if t.contains("snip") || t.contains("screenshot") {
        let _ = open_via_shell("ms-screenclip:");
        return Ok(("open:snip", "Opened Snipping Tool".to_string()));
    }
    if t.contains("spotify") {
        open_via_shell("spotify:")?;
        return Ok(("open:spotify", "Launched Spotify".to_string()));
    }
    if t.contains("chrome") || t.contains("edge") || t.contains("browser") || t.contains("google") {
        // Handle compound "open google chrome and search/type <query>" naturally
        for sep in [" and search for ", " and search ", " and type ", " and look up ", " search for ", " search "] {
            if let Some(idx) = t.find(sep) {
                let raw_q = t[idx + sep.len()..]
                    .replace("in the search bar", "")
                    .replace("in search bar", "")
                    .replace("on google", "")
                    .trim()
                    .to_string();
                if !raw_q.is_empty() {
                    if let Some((action_id, site_url, label)) = resolve_known_website(&raw_q) {
                        open_url_in_browser(site_url, browser)?;
                        return Ok((action_id, format!("Opened {label} in {}", browser.label())));
                    }
                    let url = format!("https://www.google.com/search?q={}", percent_encode_query(&raw_q));
                    open_url_in_browser(&url, browser)?;
                    return Ok(("action:web_search", format!("Searched \"{raw_q}\" in {}", browser.label())));
                }
            }
        }
        open_url_in_browser("https://www.google.com", browser)?;
        return Ok(("open:browser", format!("Opened {}", browser.label())));
    }

    // Fallback: allow explicit local path if it exists on disk
    let trimmed = raw_target.trim().trim_matches('"');
    let p = PathBuf::from(trimmed);
    if p.exists() {
        open_via_shell(trimmed)?;
        return Ok(("open:custom", format!("Launched {trimmed}")));
    }

    Err(format!(
        "I don't recognize \"{trimmed}\" yet. Try 'open calculator', 'open youtube in chrome', 'play <song/video> on youtube', or teach me a shortcut!"
    ))
}

pub fn format_local_datetime() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SystemTime);
        }
        let mut st = SystemTime {
            w_year: 0,
            w_month: 0,
            w_day_of_week: 0,
            w_day: 0,
            w_hour: 0,
            w_minute: 0,
            w_second: 0,
            w_milliseconds: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        let weekday = match st.w_day_of_week {
            0 => "Sunday",
            1 => "Monday",
            2 => "Tuesday",
            3 => "Wednesday",
            4 => "Thursday",
            5 => "Friday",
            _ => "Saturday",
        };
        let ampm = if st.w_hour >= 12 { "PM" } else { "AM" };
        let h12 = match st.w_hour % 12 {
            0 => 12,
            other => other,
        };
        format!(
            "{weekday}, {:04}-{:02}-{:02} at {:02}:{:02} {ampm}",
            st.w_year, st.w_month, st.w_day, h12, st.w_minute
        )
    }
    #[cfg(not(windows))]
    {
        "Local desktop time unavailable".to_string()
    }
}

pub fn system_status_reply(awareness_enabled: bool) -> String {
    let ctx = read_desktop_context(awareness_enabled);
    let bat = match (ctx.battery_pct, ctx.charging) {
        (Some(pct), Some(true)) => format!("{pct}% (charging)"),
        (Some(pct), _) => format!("{pct}% (on battery)"),
        _ => "AC / Desktop Power".to_string(),
    };
    let app_str = if ctx.awareness_enabled {
        format!("{} ({})", ctx.app_process, ctx.app_category)
    } else {
        "Paused (privacy mode)".to_string()
    };
    format!(
        "System Status ({}):\n• Local Time: {}\n• RAM Used: {}% of {:.1} GB\n• Power: {}\n• Active App: {}",
        ctx.time_label,
        format_local_datetime(),
        ctx.system_ram_used_pct,
        ctx.system_ram_total_gb,
        bat,
        app_str
    )
}

/// Rich offline knowledge Q&A helper (coding basics, Windows shortcuts, time, identity) when no LLM is active.
pub fn offline_qa_lookup(query: &str, learned_fact: Option<String>, awareness_enabled: bool) -> String {
    let q = query.trim().to_ascii_lowercase();

    if let Some(fact) = learned_fact {
        return format!("From what you taught me earlier: \"{fact}\"");
    }

    if q.contains("time") || q.contains("date") || q.contains("day is it") || q.contains("today") {
        return format!("It's currently {}.", format_local_datetime());
    }

    if q.contains("ram") || q.contains("memory") || q.contains("battery") || q.contains("what am i using") || q.contains("what app") {
        return system_status_reply(awareness_enabled);
    }

    if q.contains("rust") && (q.contains("ownership") || q.contains("borrow")) {
        return "Rust ownership quick note: every value has one owner; borrowing via `&T` lets many readers access it, while `&mut T` grants exclusive mutable access so data races cannot compile.".to_string();
    }
    if q.contains("tauri") {
        return "Tauri 2 uses a Rust backend for native Windows APIs (transparent click-through overlays, tray, Win32 awareness) paired with a lightweight WebView2 TypeScript UI.".to_string();
    }
    if q.contains("windows shortcut") || q.contains("shortcuts") {
        return "Handy Windows 11 shortcuts: Win+D (Desktop), Win+V (Clipboard history), Alt+Tab (Switch app), Win+Shift+S (Screenshot), Ctrl+Shift+Esc (Task Manager).".to_string();
    }
    if q.contains("who are you") || q.contains("what can you do") || q == "help" {
        return "I'm Mika, your adaptive desktop companion! Offline I can:\n• Open apps (`open calculator`, `open vscode`, `open notepad`, `open d drive`)\n• Calculate math & units (`15% of 2400`, `sqrt(144)*5`, `10 km to miles`)\n• Manage focus timers (`timer 25m`), tasks (`add task ...`), and reminders (`remind me in 10m to ...`)\n• Learn your routines via on-device Machine Learning & teachable macros (`when I say ..., ...`)!\nYou can also link local Ollama or an OpenAI-compatible key in AI Settings for full LLM chat.".to_string();
    }
    if q.contains("hi") || q.contains("hello") || q.contains("hey") {
        let ctx = read_desktop_context(awareness_enabled);
        return format!(
            "Hey! Good {}! Ready whenever you need math, app launches, timers, or help around your desktop.",
            ctx.time_label.to_ascii_lowercase()
        );
    }
    if q.contains("joke") {
        return "Why do programmers prefer dark mode? Because light attracts bugs!".to_string();
    }
    if q.contains("machine learning") || q.contains("how do you learn") {
        return "I run an on-device Multinomial Naive Bayes intent classifier plus a contextual habit bandit locally in Rust! Every time you run tasks, teach macros (`when I say X, do Y`), or accept/dismiss my suggestions, I update my local weights in `ml_brain.json` with zero cloud tracking.".to_string();
    }

    if let Some(ans) = try_duckduckgo_instant_answer(query) {
        return ans;
    }

    "I'm currently in Offline Built-in Mode, so I excel at opening apps, math/unit calculations, Pomodoro timers, tasks, reminders, system checks, and facts/macros you teach me! To enable open-ended general Q&A, connect local Ollama or an OpenAI-compatible API endpoint right inside the AI Settings panel.".to_string()
}

pub fn try_duckduckgo_instant_answer(query: &str) -> Option<String> {
    let clean = query.trim();
    if clean.len() < 3 {
        return None;
    }
    let url = format!(
        "https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1",
        percent_encode_query(clean)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout_read(Duration::from_secs(4))
        .build();
    let resp = agent
        .get(&url)
        .set("User-Agent", "ProjectPet/0.1 (Windows Desktop Companion)")
        .call()
        .ok()?;
    let body: serde_json::Value = resp.into_json().ok()?;

    for key in ["Answer", "AbstractText", "Definition"] {
        if let Some(val) = body.get(key).and_then(|v| v.as_str()) {
            let txt = val.trim();
            if !txt.is_empty() {
                return Some(txt.to_string());
            }
        }
    }
    if let Some(first_rel) = body.pointer("/RelatedTopics/0/Text").and_then(|v| v.as_str()) {
        let txt = first_rel.trim();
        if !txt.is_empty() {
            return Some(txt.to_string());
        }
    }
    None
}

/// Extracts requested topic/content from prompts such as:
/// "open notepad and write a paragraph about you and what you can do"
pub fn extract_notepad_write_topic(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    for sep in [
        " and write ",
        " and type ",
        " and draft ",
        " and compose ",
        " write ",
        " type ",
        " draft ",
    ] {
        if let Some(idx) = lower.find(sep) {
            let tail = raw[idx + sep.len()..].trim();
            let cleaned = tail
                .trim_end_matches(" in notepad")
                .trim_end_matches(" on notepad")
                .trim_end_matches(" in a notepad")
                .trim()
                .to_string();
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }
    None
}

pub fn compose_offline_notepad_text(topic: &str, companion_name: &str) -> String {
    let trimmed = topic.trim();
    // Explicit verbatim quoted string (`write "..."`) writes exact literal text
    if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
        || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
    {
        return trimmed[1..trimmed.len() - 1].to_string();
    }

    let t = trimmed.to_ascii_lowercase();
    let is_self_topic = t.contains("about you")
        || t.contains("yourself")
        || t.contains("what you can do")
        || t.contains("who are you")
        || t.contains("introduce")
        || t.contains("feature")
        || t.contains("featuer")
        || t.contains("capabilit")
        || t.contains("all your")
        || t.contains("your skill")
        || t.contains("your function");

    if is_self_topic {
        let wants_detail = t.contains("detail")
            || t.contains("feature")
            || t.contains("featuer")
            || t.contains("capabilit")
            || t.contains("all your")
            || t.contains("list");

        if wants_detail {
            return format!(
                "{companion_name} — Full Capabilities & Features Guide\n\
                ====================================================\n\n\
                1. Living Windows 11 Desktop Companion\n\
                - Transparent, frameless desktop overlay with smart click-through so normal mouse clicks pass cleanly around my character.\n\
                - Multi-monitor support, DPI scaling, right-side/bottom taskbar clamping, and automatic position persistence.\n\
                - Interactive physics: drag and toss with momentum, wall/floor bouncing, and sitting/walking along visible application window titlebars.\n\n\
                2. Expressive Multi-Frame Animations & Customization\n\
                - Seamless 4-frame Walk, Run, and Dance cycles alongside Idle, Sit, Sleep, Wave, Cheer, Jump, Land, Surprised, and Sad states.\n\
                - Activity props (Coffee, Laptop, Book, Camera), unlockable XP accessories (Headphones, Halo, Crown, Glasses, Bowtie), 10 moods, and custom personalities.\n\
                - Pure OLED Black floating quick popup and Control Studio UI with light/dark theme switching.\n\n\
                3. AI Awareness & Desktop Task Execution\n\
                - Dynamic Installed App Launcher: indexes all installed Windows desktop and Microsoft Store apps (like WhatsApp Desktop, Spotify, VS Code, VLC, Calculator, Word) via shell:AppsFolder.\n\
                - Google Chrome & Media Playback: opens requested sites in Google Chrome, searches and autoplays top YouTube videos directly, and resolves songs straight into Spotify Desktop.\n\
                - Notepad Writer: drafts paragraphs, feature guides, and topic summaries cleanly into saved UTF-8 notes and opens them immediately in Notepad.\n\
                - Built-in Math & Unit Engine: evaluates arithmetic, percentages, trig/log functions, and unit conversions offline.\n\n\
                4. Productivity & On-Device Machine Learning Brain\n\
                - Live Pomodoro focus timer, daily to-do list (+15 XP per task), and timed desktop reminders.\n\
                - Opt-in Win32 Desktop Awareness (active app category, system RAM/battery, and idle time — zero keystroke logging or screen recording).\n\
                - Local Machine Learning (ml_brain.json): Online Multinomial Naive Bayes intent classifier, contextual habit prediction with optional Auto-Run toggles, and teachable custom shortcuts (\"when I say X, do Y\").\n\n\
                5. Flexible Hybrid AI Providers\n\
                - Works completely offline out of the box, with optional local Ollama or OpenAI-compatible API endpoint support.\n\n\
                Generated by {companion_name} on {}",
                format_local_datetime()
            );
        }

        return format!(
            "Hi! I'm {companion_name}, your living AI desktop companion built natively for Windows 11. \
            I live transparently right on your desktop, walk, run, jump, dance, sip coffee, and perch along open application window edges while keeping out of the way of your clicks. \
            As your personal assistant, I can discover and launch your installed Windows apps (like WhatsApp, VS Code, Calculator, and Spotify), open websites in Google Chrome, find and play YouTube videos or Spotify songs directly, evaluate math expressions and unit conversions, run Pomodoro focus timers, manage daily tasks and reminders, and draft notes straight into Notepad. \
            Under the hood, I also run an on-device Machine Learning brain that learns your recurring context habits and custom voice/text shortcuts locally with zero keylogging or cloud tracking."
        );
    }

    let subject = t
        .trim_start_matches("a detailed paragraph about ")
        .trim_start_matches("a paragraph about ")
        .trim_start_matches("an essay about ")
        .trim_start_matches("a note about ")
        .trim_start_matches("paragraph about ")
        .trim_start_matches("notes about ")
        .trim_start_matches("notes on ")
        .trim_start_matches("explain ")
        .trim_start_matches("describe ")
        .trim_start_matches("about ")
        .trim();

    let looks_generative = t.contains("paragraph")
        || t.contains("essay")
        || t.contains("about ")
        || t.contains("detail")
        || t.contains("explain")
        || t.contains("describe")
        || t.contains("summary")
        || t.contains("summarize")
        || t.contains("list")
        || t.contains("guide")
        || t.contains("tips")
        || t.contains("story")
        || t.contains("poem");

    if looks_generative {
        if let Some(ans) = try_duckduckgo_instant_answer(subject) {
            return format!(
                "{}\n\n(Drafted by {companion_name} on {})",
                ans,
                format_local_datetime()
            );
        }
        return format!(
            "Notes on {subject}\n\n{subject} is an interesting topic you asked me to write about. \
            For rich long-form creative writing or essays on any arbitrary subject directly in Notepad, you can also enable Ollama (local LLM) or an OpenAI-compatible model under AI & ML Brain settings.\n\nDrafted by {companion_name} on {}",
            format_local_datetime()
        );
    }

    // Fallback literal note content when user explicitly typed literal lines
    trimmed.to_string()
}

pub fn write_and_open_in_notepad(topic_hint: &str, text: &str) -> Result<String, String> {
    let base_dir = std::env::var("USERPROFILE")
        .map(|up| PathBuf::from(up).join("Documents").join("Mika Notes"))
        .unwrap_or_else(|_| std::env::temp_dir().join("Mika Notes"));
    let _ = std::fs::create_dir_all(&base_dir);

    let slug: String = topic_hint
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(28)
        .collect::<String>()
        .trim_matches('_')
        .to_string();
    let safe_slug = if slug.is_empty() { "note" } else { &slug };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file_path = base_dir.join(format!("mika_{safe_slug}_{ts}.txt"));
    std::fs::write(&file_path, text).map_err(|e| format!("Failed writing note file: {e}"))?;

    let path_str = file_path.to_string_lossy().to_string();
    spawn_detached("notepad.exe", &[&path_str])?;
    Ok(path_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_chrome_and_youtube_video_query() {
        let q = "open youtube in google chrome and play a video of animator vs animations video";
        assert_eq!(detect_requested_browser(&q.to_ascii_lowercase()), BrowserTarget::Chrome);
        assert_eq!(extract_youtube_query(q), "animator vs animations");
    }

    #[test]
    fn resolves_youtube_site_before_chrome_catchall() {
        let res = resolve_known_website("youtube in google chrome");
        assert!(res.is_some());
        assert_eq!(res.unwrap().1, "https://www.youtube.com");
    }

    #[test]
    fn scores_whatsapp_startapp_and_extracts_notepad_write_topic() {
        assert_eq!(clean_app_query("open WhatsApp"), "whatsapp");
        assert_eq!(score_installed_app("whatsapp", "whatsapp"), 100);
        assert!(score_installed_app("vlc media player", "vlc") > score_installed_app("vlc media player - reset preferences and cache files", "vlc"));
        assert_eq!(
            extract_notepad_write_topic("open notepad and write a paragraph about you and what you can do").as_deref(),
            Some("a paragraph about you and what you can do")
        );
    }

    #[test]
    fn generates_detailed_features_and_extracts_spotify_query() {
        let out = compose_offline_notepad_text("all your featuers in detail", "Mika");
        assert!(out.contains("Full Capabilities & Features Guide"));
        assert!(out.contains("Living Windows 11 Desktop Companion"));
        assert_eq!(extract_spotify_query("open spotify and play veezha veera"), "veezha veera");
        assert_eq!(extract_spotify_query("play veera veera in spotify"), "veera veera");
    }
}
