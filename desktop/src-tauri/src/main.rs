use std::{path::Path, process::Stdio};

use serde::{Deserialize, Serialize};
use tauri::{Manager, RunEvent, State};
use tokio::{
    io::AsyncReadExt,
    process::{Child, Command},
    sync::{Mutex, watch},
};

struct Backend {
    active_read: Mutex<()>,
    closing: watch::Sender<bool>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
struct Candle {
    window_start_ms: i64,
    open: String,
    high: String,
    low: String,
    close: String,
}

#[tauri::command]
async fn read_candles(backend: State<'_, Backend>) -> Result<Vec<Candle>, String> {
    let _active = backend
        .active_read
        .try_lock()
        .map_err(|_| "A candle read is already running.")?;
    let closing = backend.closing.subscribe();
    if *closing.borrow() {
        return Err("The application is closing.".into());
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut command = Command::new(root.join("target/debug/anomaly-trader"));
    command
        .current_dir(&root)
        .env("APP_ENV", "local")
        .env("DB_CONNECTION", "sqlite")
        .env("DATABASE_URL", "sqlite://storage/app/desktop.sqlite?mode=ro")
        .args([
            "research:read-candles",
            "19",
            "2026-12-09T14:00:00Z",
            "2026-12-09T15:00:00Z",
        ]);

    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| format!("Could not start the backend. Build it first: {error}"))?;
    collect_candles(child, closing).await
}

async fn collect_candles(mut child: Child, mut closing: watch::Receiver<bool>) -> Result<Vec<Candle>, String> {
    let mut stdout = child.stdout.take().expect("backend stdout is piped");
    let mut output = String::new();
    let result = tokio::select! {
        biased;
        _ = async { let _ = closing.wait_for(|closing| *closing).await; } => {
            child.kill().await.map_err(|error| format!("Could not stop the backend: {error}"))?;
            return Err("The application is closing.".into());
        }
        result = async {
            stdout.read_to_string(&mut output).await?;
            child.wait().await
        } => result,
    };
    let status = result.map_err(|error| format!("Could not read backend output: {error}"))?;
    if !status.success() {
        return Err(format!(
            "Backend read failed ({status}). Check the desktop database setup and terminal output."
        ));
    }
    parse_candles(&output)
}

fn parse_candles(output: &str) -> Result<Vec<Candle>, String> {
    output
        .lines()
        .map(|line| serde_json::from_str(line).map_err(|_| "Invalid candle data from backend.".into()))
        .collect()
}

fn main() {
    tauri::Builder::default()
        .manage(Backend {
            active_read: Mutex::new(()),
            closing: watch::channel(false).0,
        })
        .invoke_handler(tauri::generate_handler![read_candles])
        .build(tauri::generate_context!())
        .expect("could not start AnomalyTrader Desktop")
        .run(|app, event| {
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
                let app = app.clone();
                app.state::<Backend>().closing.send_replace(true);
                tauri::async_runtime::spawn(async move {
                    let backend = app.state::<Backend>();
                    let _active = backend.active_read.lock().await;
                    app.exit(0);
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ndjson_and_rejects_invalid_rows() {
        let candle = r#"{"window_start_ms":0,"open":"1.10","high":"2","low":"1","close":"2","volume":"5"}"#;
        let rows = parse_candles(&format!("{candle}\n{candle}\n")).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].open, "1.10");
        assert_eq!(rows[0], rows[1]);
        assert!(parse_candles("").unwrap().is_empty());
        assert!(parse_candles(&format!("{candle}\ninvalid")).is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn closing_cancels_a_running_backend() {
        let child = Command::new("sleep")
            .arg("60")
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let pid = child.id().unwrap();
        let (closing, receiver) = watch::channel(false);
        let read = tokio::spawn(collect_candles(child, receiver));
        closing.send_replace(true);
        assert_eq!(read.await.unwrap().unwrap_err(), "The application is closing.");
        assert!(
            !Command::new("kill")
                .args(["-0", &pid.to_string()])
                .stderr(Stdio::null())
                .status()
                .await
                .unwrap()
                .success()
        );
    }
}
