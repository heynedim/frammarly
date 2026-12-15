//! Resumable HTTP download with optional SHA-256 check.
//! Data is written to `<dest>.partial` and renamed when complete, so an
//! interrupted or cancelled download continues where it stopped.

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::AsyncWriteExt;

pub const CANCELLED: &str = "cancelled";

pub fn partial_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".partial");
    PathBuf::from(s)
}

pub async fn download(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha256: Option<&str>,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| e.to_string())?;
    }
    let partial = partial_path(dest);
    let mut have = tokio::fs::metadata(&partial).await.map(|m| m.len()).unwrap_or(0);

    let mut req = client.get(url);
    if have > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
    }
    let resp = req.send().await.map_err(|e| format!("network: {e}"))?;
    let status = resp.status();

    if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        // The partial file already holds every byte.
    } else {
        if !status.is_success() {
            return Err(format!("HTTP {status} for {url}"));
        }
        let resumed = status == reqwest::StatusCode::PARTIAL_CONTENT;
        if !resumed {
            have = 0;
        }
        let total = resp.content_length().map(|n| n + have);
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&partial)
            .await
            .map_err(|e| e.to_string())?;

        progress(have, total);
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                file.flush().await.ok();
                return Err(CANCELLED.into());
            }
            let chunk = chunk.map_err(|e| format!("network: {e}"))?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            have += chunk.len() as u64;
            progress(have, total);
        }
        file.flush().await.map_err(|e| e.to_string())?;
        drop(file);
        if let Some(t) = total {
            if have < t {
                return Err("network: connection closed early".into());
            }
        }
    }

    if let Some(expected) = sha256 {
        let p = partial.clone();
        let got = tokio::task::spawn_blocking(move || sha256_file(&p))
            .await
            .map_err(|e| e.to_string())??;
        if !got.eq_ignore_ascii_case(expected) {
            tokio::fs::remove_file(&partial).await.ok();
            return Err("checksum mismatch, the file was removed; try again".into());
        }
    }
    tokio::fs::rename(&partial, dest).await.map_err(|e| e.to_string())?;
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
