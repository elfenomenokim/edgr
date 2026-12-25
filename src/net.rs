use crate::*;
use chrono::{DateTime, Utc};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub fn atomic(p: &Path, bytes: &[u8]) -> Result<()> {
    let parent = p.parent().context("missing directory")?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.persist(p)?;
    Ok(())
}
fn lock(p: &Path) -> Result<File> {
    fs::create_dir_all(p.parent().context("missing parent")?)?;
    let f = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(p)?;
    f.lock()?;
    Ok(f)
}
pub struct Sec {
    pub cache: PathBuf,
    pub state: PathBuf,
    pub offline: bool,
    agent: ureq::Agent,
}
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}
fn base(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| home().unwrap_or_default().join(default))
}
fn now() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or_default()
}
fn delay(header: Option<&str>, default: u64) -> u64 {
    header
        .and_then(|h| {
            h.parse().ok().or_else(|| {
                httpdate::parse_http_date(h).ok().map(|t| {
                    t.duration_since(SystemTime::now())
                        .unwrap_or_default()
                        .as_secs()
                        + 1
                })
            })
        })
        .unwrap_or(default)
}
impl Sec {
    pub fn new(offline: bool) -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();
        Self {
            cache: base("EDGR_CACHE_DIR", ".cache/edgr"),
            state: base("EDGR_STATE_DIR", ".local/state/edgr"),
            offline,
            agent,
        }
    }
    pub fn state_lock(&self) -> Result<File> {
        lock(&self.state.join("follow.lock"))
    }
    pub fn get(&self, url: &str) -> Result<String> {
        ensure!(!self.offline, "offline: no cached response for {url}");
        let ua = std::env::var("SEC_USER_AGENT")
            .or_else(|_| std::env::var("EDGAR_IDENTITY"))
            .unwrap_or_default();
        ensure!(
            ua.contains('@') && ua.is_ascii() && !ua.chars().any(char::is_control),
            "set SEC_USER_AGENT to your name or organization and a contact email, in plain English (ASCII) letters, before connecting to the SEC"
        );
        let clock = self.state.join("next-request");
        for attempt in 0..4 {
            // Serialize dispatch through response headers, including retry and cooldown decisions.
            let guard = lock(&self.state.join("sec.lock"))?;
            let wait = fs::read_to_string(&clock)
                .unwrap_or_default()
                .trim()
                .parse::<u64>()
                .unwrap_or_default()
                .saturating_sub(now());
            ensure!(
                wait <= 60_000,
                "SEC cooldown: retry in {} seconds",
                wait.div_ceil(1000)
            );
            thread::sleep(Duration::from_millis(wait));
            atomic(&clock, (now() + 110).to_string().as_bytes())?;
            let response = self.agent.get(url).header("User-Agent", &ua).call();
            let mut resp = match response {
                Ok(r) => r,
                Err(e) => {
                    drop(guard);
                    if attempt == 3 {
                        bail!("SEC request failed: {e}")
                    }
                    thread::sleep(Duration::from_secs(1 << attempt));
                    continue;
                }
            };
            let code = resp.status().as_u16();
            if matches!(code, 403 | 429 | 500 | 502 | 503 | 504) {
                let seconds = delay(
                    resp.headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok()),
                    if code == 403 { 600 } else { 1 << attempt },
                )
                .max(1);
                atomic(
                    &clock,
                    now()
                        .saturating_add(seconds.saturating_mul(1000))
                        .to_string()
                        .as_bytes(),
                )?;
                if code == 403 || attempt == 3 || seconds > 60 {
                    bail!("SEC HTTP {code}; retry after {seconds}s")
                }
                continue;
            }
            drop(guard);
            ensure!(code == 200, "SEC HTTP {code} for {url}");
            let bytes = resp
                .body_mut()
                .with_config()
                .limit(128 * 1024 * 1024)
                .read_to_vec()?;
            let text = String::from_utf8_lossy(&bytes);
            ensure!(
                !text.trim().is_empty()
                    && !text.contains("Your Request Originates from an Undeclared Automated Tool")
                    && !text.contains("Request Rate Threshold Exceeded"),
                "SEC returned a block or empty response"
            );
            return Ok(text.into_owned());
        }
        bail!("SEC unavailable")
    }
    fn store(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        let _guard = lock(&self.cache.join("cache.lock"))?;
        let max = std::env::var("EDGR_CACHE_MB")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(1024)
            .saturating_mul(1_000_000);
        if u64::try_from(bytes.len())? > max {
            return Ok(());
        }
        atomic(path, bytes)?;
        let mut files = Vec::new();
        let mut size = 0;
        for (dir, suffix) in [
            ("company_tickers", "json"),
            ("companyfacts", "json"),
            ("submissions", "json"),
            ("html", "htm"),
            ("archive", "dat"),
            ("ixbrl", "json"),
        ] {
            let p = self.cache.join(dir);
            if !p.is_dir() || p.is_symlink() {
                continue;
            }
            for e in fs::read_dir(p)?.flatten() {
                let path = e.path();
                if path.extension().is_none_or(|x| x != suffix) || !e.file_type()?.is_file() {
                    continue;
                }
                let m = e.metadata()?;
                size += m.len();
                files.push((m.modified()?, m.len(), path));
            }
        }
        if size > max {
            files.sort_unstable();
            for (_, n, f) in files {
                if size <= max {
                    break;
                }
                fs::remove_file(f)?;
                size -= n;
            }
        }
        Ok(())
    }
    pub fn document(&self, key: &str, url: &str, refresh: bool) -> Result<String> {
        ensure!(
            key.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')),
            "invalid document key"
        );
        let path = self.cache.join(if key.contains('.') {
            format!("archive/{key}.dat")
        } else {
            format!("html/{key}.htm")
        });
        if !refresh
            && let Ok(s) = fs::read_to_string(&path)
            && !s.trim().is_empty()
        {
            return Ok(s);
        }
        let s = self.get(url)?;
        self.store(&path, s.as_bytes())?;
        Ok(s)
    }
    pub fn json(&self, kind: &str, key: &str, refresh: bool, ttl: f64) -> Result<(V, V)> {
        ensure!(
            key.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "invalid SEC key"
        );
        let path = self.cache.join(kind).join(format!("{key}.json"));
        let url = match kind {
            "company_tickers" => "https://www.sec.gov/files/company_tickers.json".to_string(),
            "submissions" => format!("https://data.sec.gov/submissions/{key}.json"),
            "companyfacts" => format!("https://data.sec.gov/api/xbrl/companyfacts/{key}.json"),
            _ => bail!("unsupported data kind"),
        };
        let cached = if refresh {
            None
        } else {
            File::open(&path).ok().and_then(|mut f| {
                let modified = f.metadata().ok()?.modified().ok()?;
                let mut bytes = vec![];
                f.read_to_end(&mut bytes).ok()?;
                let v: V = serde_json::from_slice(&bytes).ok()?;
                v.is_object().then_some((v, modified))
            })
        };
        let hit = cached.is_some();
        let (v, time) = if let Some(t) = cached {
            t
        } else {
            let s = self.get(&url)?;
            let v: V = serde_json::from_str(&s).context("invalid SEC JSON")?;
            ensure!(v.is_object(), "invalid SEC response");
            self.store(&path, s.as_bytes())?;
            (v, SystemTime::now())
        };
        let age = time.elapsed().unwrap_or_default().as_secs_f64();
        let stale = hit && age > ttl * 86400.;
        let meta = json!({"cache_path":path,"from_cache":hit,"fetched_at_utc":DateTime::<Utc>::from(time).to_rfc3339_opts(chrono::SecondsFormat::Secs,false),"ttl_days":ttl,"cache_age_seconds":hit.then_some(age),"cache_age_days":hit.then_some(age/86400.),"stale_cache":stale,"stale_reason":if stale{"older_than_ttl"}else{""}});
        Ok((v, meta))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_after() {
        assert_eq!(delay(Some("12"), 1), 12);
        assert_eq!(delay(None, 4), 4);
        assert_eq!(delay(Some("Sun, 06 Nov 1994 08:49:37 GMT"), 2), 1)
    }
}
