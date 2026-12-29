use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::error::TailviewError;
use crate::status::{Status, parse_status};

const SOCKET_CANDIDATES: &[&str] = &[
    "/var/run/tailscale/tailscaled.sock",
    "/run/tailscale/tailscaled.sock",
    "/tmp/tailscaled.sock",
];

/// Load current Tailscale status from a JSON file, the CLI, or the local API socket.
pub fn load_status(from_json: Option<&Path>) -> Result<Status, TailviewError> {
    let json = if let Some(path) = from_json {
        fs::read_to_string(path).map_err(|source| TailviewError::ReadFile {
            path: path.to_path_buf(),
            source,
        })?
    } else {
        fetch_status_json()?
    };
    Ok(parse_status(&json)?)
}

fn fetch_status_json() -> Result<String, TailviewError> {
    match fetch_via_cli() {
        Ok(json) => Ok(json),
        Err(CliError::NotFound) => fetch_via_socket().map_err(|socket_err| match socket_err {
            SocketError::NotFound => TailviewError::NotInstalled,
            SocketError::NotRunning(details) => TailviewError::NotRunning { details },
        }),
        Err(CliError::NotRunning(details)) => {
            // The CLI is present, so Tailscale is installed. Still try the socket
            // in case the CLI cannot reach a non-default daemon path.
            match fetch_via_socket() {
                Ok(json) => Ok(json),
                Err(_) => Err(TailviewError::NotRunning { details }),
            }
        }
        Err(CliError::Failed(details)) => Err(TailviewError::Query(details)),
    }
}

enum CliError {
    NotFound,
    NotRunning(String),
    Failed(String),
}

fn fetch_via_cli() -> Result<String, CliError> {
    let output = Command::new("tailscale")
        .args(["status", "--json"])
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                CliError::NotFound
            } else {
                CliError::Failed(err.to_string())
            }
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if looks_like_json(&stdout) {
        return Ok(stdout);
    }

    let combined = if stderr.is_empty() {
        stdout.clone()
    } else {
        stderr.clone()
    };

    if looks_not_running(&combined) {
        return Err(CliError::NotRunning(combined));
    }

    if output.status.success() && stdout.is_empty() {
        return Err(CliError::Failed(
            "tailscale status --json returned no output".into(),
        ));
    }

    Err(CliError::Failed(if combined.is_empty() {
        format!("tailscale status --json exited with {}", output.status)
    } else {
        combined
    }))
}

enum SocketError {
    NotFound,
    NotRunning(String),
}

fn fetch_via_socket() -> Result<String, SocketError> {
    let paths = socket_paths();
    let mut saw_socket = false;
    let mut last_err = None;

    for path in paths {
        if !path.exists() {
            continue;
        }
        saw_socket = true;
        match query_local_api(&path) {
            Ok(json) => return Ok(json),
            Err(err) => last_err = Some(format!("{}: {err}", path.display())),
        }
    }

    if !saw_socket {
        return Err(SocketError::NotFound);
    }

    Err(SocketError::NotRunning(last_err.unwrap_or_else(|| {
        "could not connect to tailscaled socket".into()
    })))
}

fn socket_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(custom) = env::var("TS_SOCKET") {
        if !custom.is_empty() {
            paths.push(PathBuf::from(custom));
        }
    }
    for candidate in SOCKET_CANDIDATES {
        let path = PathBuf::from(candidate);
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

fn query_local_api(socket: &Path) -> Result<String, String> {
    let mut stream = UnixStream::connect(socket).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;

    let request = "GET /localapi/v0/status HTTP/1.1\r\n\
                   Host: local-tailscaled.sock\r\n\
                   Connection: close\r\n\
                   \r\n";
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let response = String::from_utf8_lossy(&buf);
    split_http_body(&response).map(str::to_string)
}

fn split_http_body(response: &str) -> Result<&str, String> {
    let (headers, body) = response
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response from tailscaled".to_string())?;

    let status_line = headers.lines().next().unwrap_or_default();
    if !status_line.contains("200") {
        return Err(format!("tailscaled LocalAPI returned {status_line}"));
    }

    let body = body.trim();
    if looks_like_json(body) {
        Ok(body)
    } else {
        Err("tailscaled LocalAPI returned a non-JSON body".into())
    }
}

fn looks_like_json(text: &str) -> bool {
    let trimmed = text.trim_start();
    trimmed.starts_with('{') || trimmed.starts_with('[')
}

fn looks_not_running(message: &str) -> bool {
    let lower = message.to_lowercase();
    lower.contains("failed to connect to local tailscaled")
        || lower.contains("doesn't appear to be running")
        || lower.contains("does not appear to be running")
        || lower.contains("is tailscaled running")
        || (lower.contains("no such file or directory") && lower.contains("tailscaled.sock"))
}

/// Map daemon backend state onto a clear error, or Ok if the node can list peers.
pub fn ensure_ready(status: &Status) -> Result<(), TailviewError> {
    match status.backend_state.as_str() {
        "Running" => Ok(()),
        "Starting" => {
            if status.self_node.is_some() {
                Ok(())
            } else {
                Err(TailviewError::Starting)
            }
        }
        "NeedsLogin" => Err(TailviewError::logged_out(&status.auth_url)),
        "NeedsMachineAuth" => Err(TailviewError::NeedsMachineAuth),
        "Stopped" => Err(TailviewError::Stopped),
        "NoState" | "" => {
            if status.self_node.is_some() {
                Ok(())
            } else {
                Err(TailviewError::UnexpectedState(
                    if status.backend_state.is_empty() {
                        "(empty)".into()
                    } else {
                        status.backend_state.clone()
                    },
                ))
            }
        }
        other => Err(TailviewError::UnexpectedState(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::parse_status;

    #[test]
    fn detects_json_payloads() {
        assert!(looks_like_json("  {\"BackendState\":\"Running\"}"));
        assert!(!looks_like_json("Logged out."));
    }

    #[test]
    fn detects_daemon_down_messages() {
        assert!(looks_not_running(
            "failed to connect to local tailscaled; it doesn't appear to be running"
        ));
        assert!(!looks_not_running("Logged out."));
    }

    #[test]
    fn splits_http_body_from_local_api() {
        let response = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"BackendState\":\"Running\"}";
        assert_eq!(
            split_http_body(response).unwrap(),
            "{\"BackendState\":\"Running\"}"
        );
    }

    #[test]
    fn maps_backend_states_to_errors() {
        let logged_out = parse_status(
            r#"{"BackendState":"NeedsLogin","AuthURL":"https://login.tailscale.com/a/xyz"}"#,
        )
        .unwrap();
        let err = ensure_ready(&logged_out).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("logged out"));
        assert!(msg.contains("https://login.tailscale.com/a/xyz"));

        let stopped = parse_status(r#"{"BackendState":"Stopped"}"#).unwrap();
        assert!(matches!(
            ensure_ready(&stopped),
            Err(TailviewError::Stopped)
        ));

        let running = parse_status(include_str!("../tests/fixtures/status.json")).unwrap();
        assert!(ensure_ready(&running).is_ok());
    }
}
