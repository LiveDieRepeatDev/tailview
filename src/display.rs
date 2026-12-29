use std::io::{self, IsTerminal, Write};

use chrono::Utc;
use owo_colors::OwoColorize;
use serde::Serialize;

use crate::device::{Device, ExitNodeRole, PathJson};
use crate::status::Status;

#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    pub json: bool,
    pub color: bool,
}

pub fn stdout_supports_color(no_color_flag: bool) -> bool {
    if no_color_flag {
        return false;
    }
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    io::stdout().is_terminal()
}

pub fn render(status: &Status, devices: &[Device], opts: RenderOptions) -> String {
    if opts.json {
        render_json(status, devices)
    } else {
        render_table(status, devices, opts.color)
    }
}

pub fn render_json(status: &Status, devices: &[Device]) -> String {
    let payload = JsonReport {
        backend_state: status.backend_state.clone(),
        tailnet: empty_to_none(status.tailnet_name()),
        version: empty_to_none(&status.version),
        devices: devices.iter().map(JsonDevice::from).collect(),
    };
    let mut out = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into());
    out.push('\n');
    out
}

pub fn render_table(status: &Status, devices: &[Device], color: bool) -> String {
    let now = Utc::now();
    let online = devices.iter().filter(|d| d.online).count();
    let tailnet = status.tailnet_name();
    let mut out = String::new();

    let title = if tailnet.is_empty() {
        "Tailscale devices".to_string()
    } else {
        format!("Tailscale devices  ·  {tailnet}")
    };
    if color {
        out.push_str(&format!("{}\n", title.bold()));
    } else {
        out.push_str(&title);
        out.push('\n');
    }

    let summary = format!(
        "{} device{}  ·  {} online  ·  backend {}",
        devices.len(),
        if devices.len() == 1 { "" } else { "s" },
        online,
        if status.backend_state.is_empty() {
            "unknown"
        } else {
            &status.backend_state
        }
    );
    if color {
        out.push_str(&format!("{}\n\n", summary.dimmed()));
    } else {
        out.push_str(&summary);
        out.push_str("\n\n");
    }

    if devices.is_empty() {
        out.push_str("No devices to show.\n");
        return out;
    }

    let headers = [
        "HOST",
        "TAILSCALE IP",
        "OS",
        "STATUS",
        "LAST SEEN",
        "PATH",
        "EXIT NODE",
    ];
    let rows: Vec<[String; 7]> = devices
        .iter()
        .map(|device| {
            let host = if device.is_self {
                format!("{}  (this device)", device.short_name())
            } else {
                device.short_name().to_string()
            };
            [
                host,
                device
                    .ipv4()
                    .map(str::to_string)
                    .or_else(|| device.tailscale_ips.first().cloned())
                    .unwrap_or_else(|| "—".into()),
                device.os.clone(),
                if device.online {
                    "online".into()
                } else {
                    "offline".into()
                },
                device.last_seen_label(now),
                device.path.label(),
                device.exit_node.label().to_string(),
            ]
        })
        .collect();

    let mut widths = headers.map(str::len);
    for row in &rows {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.len());
        }
    }

    write_row(
        &mut out,
        &headers.map(str::to_string),
        &widths,
        color,
        true,
        None,
    );
    for (device, row) in devices.iter().zip(rows.iter()) {
        write_row(&mut out, row, &widths, color, false, Some(device));
    }

    if let Some(health) = &status.health {
        if !health.is_empty() {
            out.push('\n');
            let line = format!("Health: {}", health.join("; "));
            if color {
                out.push_str(&format!("{}\n", line.yellow()));
            } else {
                out.push_str(&line);
                out.push('\n');
            }
        }
    }

    out
}

fn write_row(
    out: &mut String,
    cells: &[String; 7],
    widths: &[usize; 7],
    color: bool,
    header: bool,
    device: Option<&Device>,
) {
    for (i, cell) in cells.iter().enumerate() {
        if i > 0 {
            out.push_str("  ");
        }
        let padded = format!("{cell:<width$}", width = widths[i]);
        if header {
            if color {
                out.push_str(&padded.bold().to_string());
            } else {
                out.push_str(&padded);
            }
            continue;
        }

        let painted = if !color {
            padded
        } else if i == 3 {
            match device {
                Some(d) if d.online => padded.green().to_string(),
                Some(_) => padded.red().to_string(),
                None => padded,
            }
        } else if i == 0 {
            match device {
                Some(d) if d.is_self => padded.cyan().to_string(),
                _ => padded,
            }
        } else if i == 6 {
            match device.map(|d| &d.exit_node) {
                Some(ExitNodeRole::Active) => padded.yellow().to_string(),
                Some(ExitNodeRole::Offered) => padded.blue().to_string(),
                _ => padded,
            }
        } else {
            padded
        };
        out.push_str(&painted);
    }
    out.push('\n');
}

fn empty_to_none(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

#[derive(Serialize)]
struct JsonReport {
    backend_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tailnet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    devices: Vec<JsonDevice>,
}

#[derive(Serialize)]
struct JsonDevice {
    hostname: String,
    dns_name: String,
    tailscale_ips: Vec<String>,
    os: String,
    online: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_seen: Option<String>,
    is_self: bool,
    exit_node: &'static str,
    path: PathJson,
    active: bool,
}

impl From<&Device> for JsonDevice {
    fn from(device: &Device) -> Self {
        Self {
            hostname: device.hostname.clone(),
            dns_name: device.dns_name.trim_end_matches('.').to_string(),
            tailscale_ips: device.tailscale_ips.clone(),
            os: device.os.clone(),
            online: device.online,
            last_seen: device.last_seen.map(|t| t.to_rfc3339()),
            is_self: device.is_self,
            exit_node: device.exit_node.as_json(),
            path: device.path.as_json(),
            active: device.active,
        }
    }
}

pub fn clear_screen() {
    print!("\x1B[2J\x1B[H");
    let _ = io::stdout().flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{devices_from_status, filter_online};
    use crate::status::parse_status;

    const FIXTURE: &str = include_str!("../tests/fixtures/status.json");

    #[test]
    fn table_includes_key_columns_and_local_marker() {
        let status = parse_status(FIXTURE).unwrap();
        let devices = devices_from_status(&status);
        let table = render_table(&status, &devices, false);
        assert!(table.contains("Tailscale devices"));
        assert!(table.contains("example-test.ts.net"));
        assert!(table.contains("cachy-laptop  (this device)"));
        assert!(table.contains("100.64.0.10"));
        assert!(table.contains("direct 192.168.1.20:41641"));
        assert!(table.contains("relay fra"));
        assert!(table.contains("offline"));
        assert!(table.contains("offers"));
        assert!(table.contains("in use"));
        assert!(!table.contains('\u{1b}'));
    }

    #[test]
    fn json_output_is_stable_and_filtered() {
        let status = parse_status(FIXTURE).unwrap();
        let devices = filter_online(devices_from_status(&status), true);
        let json = render_json(&status, &devices);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["backend_state"], "Running");
        assert_eq!(value["devices"].as_array().unwrap().len(), 4);
        assert_eq!(value["devices"][0]["is_self"], true);
        assert_eq!(value["devices"][0]["path"]["kind"], "local");
    }
}
