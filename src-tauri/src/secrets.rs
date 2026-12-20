//! Credentials in the OS keyring (Windows Credential Manager). Values are
//! never logged or returned to the UI.
//!
//! Windows Credential Manager refuses secrets over 2560 bytes (UTF-16), so
//! larger values go through `set_large`/`get_large`: the value is split into
//! chunks stored as `{key}.0 .. {key}.{n-1}`, and `{key}.n` holds the count.

use crate::error::{AppError, AppResult};

const SERVICE: &str = "com.zelyvox.nakil";
/// UTF-16 code units per chunk (so also ≤ 1000 chars): 2000 bytes, under the 2560-byte limit.
const CHUNK_UNITS: usize = 1000;
/// Upper bound on chunks we ever look at (a 1 MB secret); guards against a damaged count.
const MAX_CHUNKS: usize = 1000;

fn entry(key: &str) -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, key).map_err(|_| AppError::Storage("keyring unavailable".into()))
}

pub fn get(key: &str) -> AppResult<Option<String>> {
    match entry(key)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(AppError::Storage(format!(
            "could not read stored credential '{key}'"
        ))),
    }
}

pub fn set(key: &str, value: &str) -> AppResult<()> {
    entry(key)?
        .set_password(value)
        .map_err(|_| AppError::Storage(format!("could not store credential '{key}'")))
}

pub fn delete(key: &str) -> AppResult<()> {
    delete_existing(key).map(|_| ())
}

/// Delete one entry; Ok(true) if it existed.
fn delete_existing(key: &str) -> AppResult<bool> {
    match entry(key)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(_) => Err(AppError::Storage(format!(
            "could not delete credential '{key}'"
        ))),
    }
}

// ---------- chunked values ----------

fn chunk_key(key: &str, i: usize) -> String {
    format!("{key}.{i}")
}

fn count_key(key: &str) -> String {
    format!("{key}.n")
}

/// Split into chunks of at most `CHUNK_UNITS` UTF-16 code units, on char boundaries.
fn split_chunks(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut units = 0;
    for c in value.chars() {
        let n = c.len_utf16();
        if units + n > CHUNK_UNITS {
            out.push(std::mem::take(&mut cur));
            units = 0;
        }
        cur.push(c);
        units += n;
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

/// Reassemble; None if any chunk is missing.
fn join_chunks(parts: &[Option<String>]) -> Option<String> {
    let mut out = String::new();
    for p in parts {
        out.push_str(p.as_deref()?);
    }
    Some(out)
}

fn stored_count(key: &str) -> AppResult<Option<usize>> {
    Ok(get(&count_key(key))?
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|n| *n <= MAX_CHUNKS))
}

/// Read a chunked value. None if it was never stored or any chunk is missing.
pub fn get_large(key: &str) -> AppResult<Option<String>> {
    let Some(n) = stored_count(key)? else {
        return Ok(None);
    };
    let mut parts = Vec::with_capacity(n);
    for i in 0..n {
        parts.push(get(&chunk_key(key, i))?);
    }
    Ok(join_chunks(&parts))
}

/// Store a value of any size. Old chunks go first, the count is written last,
/// so a half-written value reads back as missing, never as a wrong value.
pub fn set_large(key: &str, value: &str) -> AppResult<()> {
    delete_large(key)?;
    let chunks = split_chunks(value);
    for (i, c) in chunks.iter().enumerate() {
        set(&chunk_key(key, i), c)?;
    }
    set(&count_key(key), &chunks.len().to_string())
}

/// Remove a chunked value (count and every chunk, also leftovers of a half write).
pub fn delete_large(key: &str) -> AppResult<()> {
    let n = stored_count(key)?.unwrap_or(0);
    delete(&count_key(key))?;
    for i in 0..MAX_CHUNKS {
        let existed = delete_existing(&chunk_key(key, i))?;
        if !existed && i >= n {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cookie header + UA as large as a real signed-in session (~3 KB).
    fn realistic() -> String {
        let mut cookie = String::new();
        for i in 0..40 {
            cookie.push_str(&format!(
                "__Secure-COOKIE{i:02}=AKEyXzW{}; ",
                "x9Q-_".repeat(12)
            ));
        }
        let v = serde_json::json!({ "cookie": cookie, "authuser": "0", "user_agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/131.0" });
        v.to_string()
    }

    #[test]
    fn chunk_split_join_roundtrip() {
        let v = realistic();
        assert!(
            v.len() > 2800,
            "test value should be ~3 KB, got {}",
            v.len()
        );
        let parts = split_chunks(&v);
        assert_eq!(parts.len(), v.len().div_ceil(CHUNK_UNITS));
        assert!(
            parts
                .iter()
                .all(|p| p.encode_utf16().count() <= CHUNK_UNITS && p.chars().count() <= 1000)
        );
        assert!(parts.iter().all(|p| p.encode_utf16().count() * 2 <= 2560));
        let opt: Vec<Option<String>> = parts.iter().cloned().map(Some).collect();
        assert_eq!(join_chunks(&opt).as_deref(), Some(v.as_str()));
        // any missing chunk -> None
        let mut holed = opt.clone();
        holed[1] = None;
        assert_eq!(join_chunks(&holed), None);
    }

    #[test]
    fn chunk_edges() {
        assert_eq!(split_chunks(""), vec![String::new()]);
        assert_eq!(split_chunks(&"a".repeat(1000)).len(), 1);
        assert_eq!(split_chunks(&"a".repeat(1001)).len(), 2);
        // Non-ASCII and surrogate pairs stay whole and within the unit budget.
        let s = "şğü🎵".repeat(400);
        let parts = split_chunks(&s);
        assert!(
            parts
                .iter()
                .all(|p| p.encode_utf16().count() <= CHUNK_UNITS)
        );
        assert_eq!(parts.concat(), s);
    }

    /// Real keyring round trip: `cargo test --lib -- --ignored keyring_large_roundtrip`.
    #[test]
    #[ignore]
    fn keyring_large_roundtrip() {
        let key = "test.large-roundtrip";
        let v = realistic();
        set_large(key, &v).unwrap();
        assert_eq!(get_large(key).unwrap().as_deref(), Some(v.as_str()));
        // A shorter value replaces it without leftovers.
        set_large(key, "short").unwrap();
        assert_eq!(get_large(key).unwrap().as_deref(), Some("short"));
        assert_eq!(get(&chunk_key(key, 1)).unwrap(), None);
        delete_large(key).unwrap();
        assert_eq!(get_large(key).unwrap(), None);
        assert_eq!(get(&chunk_key(key, 0)).unwrap(), None);
        assert_eq!(get(&count_key(key)).unwrap(), None);
    }
}
