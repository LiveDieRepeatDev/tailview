use chrono::{DateTime, Utc};

use crate::status::{PeerStatus, Status};

/// How this node is currently reached from the local machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathKind {
    Local,
    Direct { addr: String },
    Relayed { region: String },
    PeerRelay { addr: String },
    Idle,
}

impl PathKind {
    pub fn label(&self) -> String {
        match self {
            Self::Local => "local".to_string(),
            Self::Direct { addr } => format!("direct {addr}"),
            Self::Relayed { region } => format!("relay {region}"),
            Self::PeerRelay { addr } => format!("peer-relay {addr}"),
            Self::Idle => "—".to_string(),
        }
    }

    pub fn as_json(&self) -> PathJson {
        match self {
            Self::Local => PathJson {
                kind: "local",
                detail: None,
            },
            Self::Direct { addr } => PathJson {
                kind: "direct",
                detail: Some(addr.clone()),
            },
            Self::Relayed { region } => PathJson {
                kind: "relay",
                detail: Some(region.clone()),
            },
            Self::PeerRelay { addr } => PathJson {
                kind: "peer-relay",
                detail: Some(addr.clone()),
            },
            Self::Idle => PathJson {
                kind: "idle",
                detail: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PathJson {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitNodeRole {
    None,
    Offered,
    Active,
}

impl ExitNodeRole {
    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "—",
            Self::Offered => "offers",
            Self::Active => "in use",
        }
    }

    pub fn as_json(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Offered => "offers",
            Self::Active => "in_use",
        }
    }
}

/// Flattened device row used by both table and JSON output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub hostname: String,
    pub dns_name: String,
    pub tailscale_ips: Vec<String>,
    pub os: String,
    pub online: bool,
    pub last_seen: Option<DateTime<Utc>>,
    pub is_self: bool,
    pub exit_node: ExitNodeRole,
    pub path: PathKind,
    pub active: bool,
}

impl Device {
    pub fn display_name(&self) -> &str {
        if !self.dns_name.is_empty() {
            self.dns_name.trim_end_matches('.')
        } else if !self.hostname.is_empty() {
            &self.hostname
        } else {
            "(unknown)"
        }
    }

    pub fn short_name(&self) -> &str {
        if !self.hostname.is_empty() {
            &self.hostname
        } else {
            self.display_name()
        }
    }

    pub fn ipv4(&self) -> Option<&str> {
        self.tailscale_ips
            .iter()
            .find(|ip| ip.contains('.'))
            .map(String::as_str)
    }

    pub fn last_seen_label(&self, now: DateTime<Utc>) -> String {
        if self.online {
            return "—".to_string();
        }
        match self.last_seen {
            Some(seen) => format_relative(seen, now),
            None => "unknown".to_string(),
        }
    }
}

pub fn devices_from_status(status: &Status) -> Vec<Device> {
    let mut devices = Vec::new();

    if let Some(self_node) = &status.self_node {
        devices.push(device_from_peer(self_node, true));
    }

    if let Some(peers) = &status.peer {
        for peer in peers.values() {
            if peer.sharee_node {
                continue;
            }
            devices.push(device_from_peer(peer, false));
        }
    }

    devices.sort_by(|a, b| {
        b.is_self
            .cmp(&a.is_self)
            .then(b.online.cmp(&a.online))
            .then_with(|| {
                a.short_name()
                    .to_lowercase()
                    .cmp(&b.short_name().to_lowercase())
            })
    });
    devices
}

pub fn filter_online(devices: Vec<Device>, online_only: bool) -> Vec<Device> {
    if online_only {
        devices.into_iter().filter(|d| d.online).collect()
    } else {
        devices
    }
}

fn device_from_peer(peer: &PeerStatus, is_self: bool) -> Device {
    Device {
        hostname: peer.host_name.clone(),
        dns_name: peer.dns_name.clone(),
        tailscale_ips: peer.tailscale_ips.clone(),
        os: if peer.os.is_empty() {
            "—".to_string()
        } else {
            peer.os.clone()
        },
        online: peer.online,
        last_seen: parse_last_seen(peer.last_seen.as_deref()),
        is_self,
        exit_node: exit_role(peer),
        path: path_kind(peer, is_self),
        active: peer.active,
    }
}

fn exit_role(peer: &PeerStatus) -> ExitNodeRole {
    if peer.exit_node {
        ExitNodeRole::Active
    } else if peer.exit_node_option {
        ExitNodeRole::Offered
    } else {
        ExitNodeRole::None
    }
}

fn path_kind(peer: &PeerStatus, is_self: bool) -> PathKind {
    if is_self {
        return PathKind::Local;
    }
    if !peer.cur_addr.is_empty() {
        return PathKind::Direct {
            addr: peer.cur_addr.clone(),
        };
    }
    if !peer.peer_relay.is_empty() {
        return PathKind::PeerRelay {
            addr: peer.peer_relay.clone(),
        };
    }
    if !peer.relay.is_empty() && (peer.active || peer.online) {
        // Home DERP is reported even when idle; show it for online peers so
        // the table still answers "direct or relayed?" when CurAddr is empty.
        return PathKind::Relayed {
            region: peer.relay.clone(),
        };
    }
    PathKind::Idle
}

fn parse_last_seen(raw: Option<&str>) -> Option<DateTime<Utc>> {
    let raw = raw?.trim();
    if raw.is_empty() || raw.starts_with("0001-01-01") {
        return None;
    }
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

pub fn format_relative(seen: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let delta = now.signed_duration_since(seen);
    let secs = delta.num_seconds();
    if secs < 0 {
        return "just now".to_string();
    }
    if secs < 60 {
        return format!("{secs}s ago");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m ago");
    }
    let hours = mins / 60;
    if hours < 48 {
        return format!("{hours}h ago");
    }
    let days = hours / 24;
    format!("{days}d ago")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::parse_status;
    use chrono::TimeZone;

    const FIXTURE: &str = include_str!("../tests/fixtures/status.json");

    fn fixture_devices() -> Vec<Device> {
        let status = parse_status(FIXTURE).unwrap();
        devices_from_status(&status)
    }

    #[test]
    fn lists_self_first_then_online_peers() {
        let devices = fixture_devices();
        assert_eq!(devices.len(), 5);
        assert!(devices[0].is_self);
        assert_eq!(devices[0].hostname, "cachy-laptop");
        assert_eq!(devices[0].path, PathKind::Local);

        let names: Vec<_> = devices.iter().map(|d| d.hostname.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "cachy-laptop",
                "exit-vps",
                "home-nas",
                "office-pc",
                "pixel-phone"
            ]
        );
    }

    #[test]
    fn classifies_direct_and_relayed_paths() {
        let devices = fixture_devices();
        let nas = devices.iter().find(|d| d.hostname == "home-nas").unwrap();
        assert_eq!(
            nas.path,
            PathKind::Direct {
                addr: "192.168.1.20:41641".into()
            }
        );
        assert_eq!(nas.exit_node, ExitNodeRole::Offered);

        let exit = devices.iter().find(|d| d.hostname == "exit-vps").unwrap();
        assert_eq!(
            exit.path,
            PathKind::Relayed {
                region: "fra".into()
            }
        );
        assert_eq!(exit.exit_node, ExitNodeRole::Active);

        let phone = devices
            .iter()
            .find(|d| d.hostname == "pixel-phone")
            .unwrap();
        assert!(!phone.online);
        assert_eq!(phone.path, PathKind::Idle);
        assert_eq!(
            phone.last_seen_label(Utc.with_ymd_and_hms(2026, 12, 29, 1, 20, 0).unwrap()),
            "3h ago"
        );
    }

    #[test]
    fn online_filter_drops_offline_devices() {
        let devices = filter_online(fixture_devices(), true);
        assert!(devices.iter().all(|d| d.online));
        assert_eq!(devices.len(), 4);
        assert!(devices.iter().all(|d| d.hostname != "pixel-phone"));
    }

    #[test]
    fn relative_time_buckets() {
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 12, 0, 0).unwrap();
        assert_eq!(
            format_relative(Utc.with_ymd_and_hms(2026, 12, 29, 11, 59, 20).unwrap(), now),
            "40s ago"
        );
        assert_eq!(
            format_relative(Utc.with_ymd_and_hms(2026, 12, 29, 11, 15, 0).unwrap(), now),
            "45m ago"
        );
        assert_eq!(
            format_relative(Utc.with_ymd_and_hms(2026, 12, 28, 12, 0, 0).unwrap(), now),
            "24h ago"
        );
        assert_eq!(
            format_relative(Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap(), now),
            "9d ago"
        );
    }
}
