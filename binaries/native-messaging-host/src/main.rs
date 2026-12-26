use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

const MAX_MESSAGE_BYTES: usize = 64 * 1024;
#[cfg(target_os = "windows")]
const WINDOWS_PIPE_NAME: &str = r"\\.\pipe\tabbit-ipc";

fn current_utc_iso_fallback() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("unix:{secs}")
}

/// Reads a single Native Messaging frame (4-byte LE length + UTF-8 JSON payload).
pub async fn read_native_message<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Option<String>> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(err),
    }

    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid native message length: {len}"),
        ));
    }

    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    let text = String::from_utf8(payload)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    Ok(Some(text))
}

/// Writes a single Native Messaging frame (4-byte LE length + UTF-8 JSON payload).
pub async fn write_native_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    json_text: &str,
) -> io::Result<()> {
    let bytes = json_text.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Native message exceeds size bounds",
        ));
    }
    let len_bytes = (bytes.len() as u32).to_le_bytes();
    writer.write_all(&len_bytes).await?;
    writer.write_all(bytes).await?;
    writer.flush().await?;
    Ok(())
}

fn build_offline_error_json(request_id: Option<&str>) -> String {
    json!({
        "version": 1,
        "id": request_id.unwrap_or("offline"),
        "timestamp": current_utc_iso_fallback(),
        "type": "ERROR",
        "payload": {
            "requestId": request_id,
            "ok": false,
            "code": "DESKTOP_OFFLINE",
            "message": "Tabbit desktop application is not running."
        }
    })
    .to_string()
}

#[cfg(target_os = "windows")]
async fn connect_local_ipc() -> io::Result<impl AsyncRead + AsyncWrite + Unpin> {
    use tokio::net::windows::named_pipe::ClientOptions;
    ClientOptions::new().open(WINDOWS_PIPE_NAME)
}

#[cfg(not(target_os = "windows"))]
async fn connect_local_ipc() -> io::Result<impl AsyncRead + AsyncWrite + Unpin> {
    use std::path::PathBuf;
    use tokio::net::UnixStream;

    let socket_path = std::env::var_os("HOME")
        .map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Tabbit")
                .join("tabbit.sock")
        })
        .unwrap_or_else(|| PathBuf::from("/tmp/tabbit.sock"));

    UnixStream::connect(socket_path).await
}

async fn run_bridge() -> io::Result<()> {
    let mut stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();

    let stream = match connect_local_ipc().await {
        Ok(s) => s,
        Err(_) => {
            // Drain incoming messages gracefully and report DESKTOP_OFFLINE until stdin closes.
            while let Some(msg) = read_native_message(&mut stdin).await? {
                let req_id = serde_json::from_str::<Value>(&msg)
                    .ok()
                    .and_then(|v| v.get("id").and_then(|id| id.as_str()).map(str::to_string));
                let err_json = build_offline_error_json(req_id.as_deref());
                write_native_message(&mut stdout, &err_json).await?;
            }
            return Ok(());
        }
    };

    let (ipc_read, mut ipc_write) = tokio::io::split(stream);
    let (out_tx, mut out_rx) = mpsc::channel::<String>(64);

    let stdout_task = tokio::spawn(async move {
        let mut out = tokio::io::stdout();
        while let Some(line) = out_rx.recv().await {
            if write_native_message(&mut out, &line).await.is_err() {
                break;
            }
        }
    });

    let out_tx_ipc = out_tx.clone();
    let ipc_to_stdout = tokio::spawn(async move {
        let mut lines = BufReader::new(ipc_read).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if out_tx_ipc.send(trimmed.to_string()).await.is_err() {
                break;
            }
        }
    });

    while let Some(msg) = read_native_message(&mut stdin).await? {
        let clean = msg.replace(['\r', '\n'], " ");
        if ipc_write.write_all(clean.as_bytes()).await.is_err()
            || ipc_write.write_all(b"\n").await.is_err()
            || ipc_write.flush().await.is_err()
        {
            let _ = out_tx.send(build_offline_error_json(None)).await;
            break;
        }
    }

    drop(ipc_write);
    ipc_to_stdout.abort();
    drop(out_tx);
    let _ = stdout_task.await;
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(err) = run_bridge().await {
        eprintln!("tabbit-nm-host error: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn round_trips_length_prefixed_native_messages() {
        let sample = r#"{"version":1,"id":"1","timestamp":"2026-12-24T00:00:00Z","type":"HELLO","payload":{"browser":"chrome"}}"#;
        let mut buffer = Vec::new();
        write_native_message(&mut buffer, sample)
            .await
            .expect("write native frame");

        assert_eq!(
            u32::from_le_bytes(buffer[..4].try_into().unwrap()) as usize,
            sample.len()
        );

        let mut cursor = std::io::Cursor::new(buffer);
        let decoded = read_native_message(&mut cursor)
            .await
            .expect("read native frame")
            .expect("some frame");
        assert_eq!(decoded, sample);
    }
}
