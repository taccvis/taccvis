//! Update checker: asks GitHub for the latest release of taccvis/taccvis using the curl.exe that ships with
//! Windows 10/11, and compares its tag with the running version. No extra dependencies.
pub const API: &str = "https://api.github.com/repos/taccvis/taccvis/releases/latest";
pub const RELEASES: &str = "https://github.com/taccvis/taccvis/releases/latest";

/// `"key": "value"` lookup in a JSON text (enough for GitHub's release object; not a general parser).
fn str_field(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let mut from = 0;
    while let Some(i) = json[from..].find(&pat) {
        let rest = json[from + i + pat.len()..].trim_start();
        if let Some(r) = rest.strip_prefix(':') {
            let r = r.trim_start();
            if let Some(r) = r.strip_prefix('"') {
                let mut out = String::new();
                let mut esc = false;
                for c in r.chars() {
                    if esc { out.push(c); esc = false; }
                    else if c == '\\' { esc = true; }
                    else if c == '"' { return Some(out); }
                    else { out.push(c); }
                }
            }
        }
        from += i + pat.len();
    }
    None
}

/// (tag, page url) of the release described by `json`.
pub fn parse_latest(json: &str) -> Option<(String, String)> {
    let tag = str_field(json, "tag_name")?;
    let url = str_field(json, "html_url").unwrap_or_else(|| RELEASES.to_string());
    Some((tag, url))
}

fn parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse::<u64>().ok()).collect()
}

/// True if `latest` is a higher version than `current` ("v0.4.0" vs "0.3.0").
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (mut a, mut b) = (parts(latest), parts(current));
    let n = a.len().max(b.len());
    a.resize(n, 0); b.resize(n, 0);
    a > b
}

#[derive(Debug, PartialEq)]
pub enum Outcome { UpToDate, Available { tag: String, url: String }, Failed }

pub fn check(current: &str) -> Outcome {
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sL", "--max-time", "10", "-H", "User-Agent: Taccvis", "-H", "Accept: application/vnd.github+json", API]);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let Ok(out) = cmd.output() else { return Outcome::Failed };
    if !out.status.success() { return Outcome::Failed; }
    match parse_latest(&String::from_utf8_lossy(&out.stdout)) {
        Some((tag, url)) if is_newer(&tag, current) => Outcome::Available { tag, url },
        Some(_) => Outcome::UpToDate,
        None => Outcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v0.4.0", "0.3.0"));
        assert!(is_newer("v0.3.10", "0.3.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("v0.3.0", "0.3.0"));
        assert!(!is_newer("v0.2.9", "0.3.0"));
        assert!(!is_newer("garbage", "0.3.0"));
    }

    #[test]
    fn parses_release_json() {
        let j = r#"{"url":"x","html_url":"https://github.com/taccvis/taccvis/releases/tag/v0.4.0","tag_name": "v0.4.0","name":"v0.4.0"}"#;
        assert_eq!(parse_latest(j), Some(("v0.4.0".into(), "https://github.com/taccvis/taccvis/releases/tag/v0.4.0".into())));
        assert_eq!(parse_latest(r#"{"message":"Not Found"}"#), None);
    }
}
