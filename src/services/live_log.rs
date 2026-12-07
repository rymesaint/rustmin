use std::path::{Path, PathBuf};
use std::time::Duration;

use laravel::http::sse::EventStream;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

pub fn read_pid(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Streams a growing log file as SSE `update` events. Sends the last lines
/// already in the file first, then follows appends. When `pid` is given, the
/// stream ends shortly after that process exits (one final drain pass).
pub fn tail_stream(
    path: PathBuf,
    pid: Option<u32>,
    on_finish: impl FnOnce() + Send + 'static,
) -> EventStream {
    EventStream::channel(async move |sender| {
        let mut finish = Some(on_finish);

        let mut file = match tokio::fs::File::open(&path).await {
            Ok(file) => file,
            Err(_) => {
                // File may be created a moment after the stream connects.
                let mut opened = None;
                for _ in 0..12 {
                    if pid.is_some_and(|p| !pid_alive(p)) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    if let Ok(file) = tokio::fs::File::open(&path).await {
                        opened = Some(file);
                        break;
                    }
                }
                match opened {
                    Some(file) => file,
                    None => {
                        if let Some(f) = finish.take() {
                            f();
                        }
                        return Ok(());
                    }
                }
            }
        };

        let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
        let mut pos = len.saturating_sub(65_536);
        let mut pending = String::new();

        // Emit the tail of whatever is already in the file (last 50 lines).
        if len > pos {
            if file.seek(std::io::SeekFrom::Start(pos)).await.is_ok() {
                let mut buf = vec![0u8; (len - pos) as usize];
                if file.read_exact(&mut buf).await.is_ok() {
                    let text = String::from_utf8_lossy(&buf).to_string();
                    let text = text.strip_prefix("").unwrap_or(&text);
                    let mut lines: Vec<&str> = text.lines().collect();
                    if let Some(last) = lines.pop() {
                        if !text.ends_with('\n') {
                            pending = last.to_string();
                        }
                    }
                    for line in lines.iter().rev().take(50).rev() {
                        if sender.send((*line).to_string()).await.is_err() {
                            if let Some(f) = finish.take() {
                                f();
                            }
                            return Ok(());
                        }
                    }
                    pos = len;
                }
            }
        }

        let mut finished = false;

        loop {
            let len = file.metadata().await.map(|m| m.len()).unwrap_or(pos);

            if len < pos {
                pos = 0;
                pending.clear();
            }

            if len > pos {
                let want = ((len - pos).min(262_144)) as usize;
                let mut buf = vec![0u8; want];

                if file.seek(std::io::SeekFrom::Start(pos)).await.is_ok() {
                    if let Ok(n) = file.read(&mut buf).await {
                        if n > 0 {
                            pos += n as u64;
                            buf.truncate(n);
                            pending.push_str(&String::from_utf8_lossy(&buf));
                        }
                    }
                }

                while let Some(idx) = pending.find('\n') {
                    let line = pending[..idx].trim_end_matches('\r').to_string();
                    pending.drain(..=idx);

                    if sender.send(line).await.is_err() {
                        if let Some(f) = finish.take() {
                            f();
                        }
                        return Ok(());
                    }
                }
            }

            if finished {
                break;
            }

            if pid.is_some_and(|p| !pid_alive(p)) {
                finished = true;
                continue;
            }

            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        if let Some(f) = finish.take() {
            f();
        }

        Ok(())
    })
}
