use std::collections::HashMap;

use serde::Deserialize;

/// Subset of `tailscale status --json` / LocalAPI `/localapi/v0/status`.
///
/// Unknown fields are ignored so newer Tailscale releases keep working.
#[derive(Debug, Clone, Deserialize)]
pub struct Status {
    #[serde(default, rename = "Version")]
    pub version: String,
    #[serde(default, rename = "BackendState")]
    pub backend_state: String,
    #[serde(default, rename = "AuthURL")]
    pub auth_url: String,
    #[serde(default, rename = "Health")]
    pub health: Option<Vec<String>>,
    #[serde(default, rename = "MagicDNSSuffix")]
    pub magic_dns_suffix: String,
    #[serde(default, rename = "CurrentTailnet")]
    pub current_tailnet: Option<TailnetStatus>,
    #[serde(default, rename = "Self")]
    pub self_node: Option<PeerStatus>,
    #[serde(default, rename = "Peer")]
    pub peer: Option<HashMap<String, PeerStatus>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TailnetStatus {
    #[serde(default, rename = "Name")]
    pub name: String,
    #[serde(default, rename = "MagicDNSSuffix")]
    pub magic_dns_suffix: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PeerStatus {
    #[serde(default, rename = "HostName")]
    pub host_name: String,
    #[serde(default, rename = "DNSName")]
    pub dns_name: String,
    #[serde(default, rename = "OS")]
    pub os: String,
    #[serde(default, rename = "TailscaleIPs")]
    pub tailscale_ips: Vec<String>,
    #[serde(default, rename = "Online")]
    pub online: bool,
    #[serde(default, rename = "LastSeen")]
    pub last_seen: Option<String>,
    #[serde(default, rename = "ExitNode")]
    pub exit_node: bool,
    #[serde(default, rename = "ExitNodeOption")]
    pub exit_node_option: bool,
    #[serde(default, rename = "CurAddr")]
    pub cur_addr: String,
    #[serde(default, rename = "Relay")]
    pub relay: String,
    #[serde(default, rename = "PeerRelay")]
    pub peer_relay: String,
    #[serde(default, rename = "Active")]
    pub active: bool,
    #[serde(default, rename = "ShareeNode")]
    pub sharee_node: bool,
}

impl Status {
    pub fn tailnet_name(&self) -> &str {
        self.current_tailnet
            .as_ref()
            .map(|t| {
                if t.magic_dns_suffix.is_empty() {
                    t.name.as_str()
                } else {
                    t.magic_dns_suffix.as_str()
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or(self.magic_dns_suffix.as_str())
    }
}

pub fn parse_status(json: &str) -> Result<Status, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/status.json");

    #[test]
    fn parses_sample_status_fixture() {
        let status = parse_status(FIXTURE).expect("fixture should parse");
        assert_eq!(status.backend_state, "Running");
        assert_eq!(status.tailnet_name(), "example-test.ts.net");

        let self_node = status.self_node.expect("Self should be present");
        assert_eq!(self_node.host_name, "cachy-laptop");
        assert_eq!(self_node.dns_name, "cachy-laptop.example-test.ts.net.");
        assert_eq!(self_node.os, "linux");
        assert!(self_node.online);
        assert_eq!(
            self_node.tailscale_ips,
            vec!["100.64.0.10", "fd7a:115c:a1e0::10"]
        );

        let peers = status.peer.expect("Peer map should be present");
        assert_eq!(peers.len(), 4);

        let nas = peers
            .values()
            .find(|p| p.host_name == "home-nas")
            .expect("home-nas peer");
        assert!(nas.online);
        assert_eq!(nas.cur_addr, "192.168.1.20:41641");
        assert!(nas.exit_node_option);

        let phone = peers
            .values()
            .find(|p| p.host_name == "pixel-phone")
            .expect("pixel-phone peer");
        assert!(!phone.online);
        assert_eq!(
            phone.last_seen.as_deref(),
            Some("2026-12-28T22:14:03.123456789Z")
        );

        let exit = peers
            .values()
            .find(|p| p.host_name == "exit-vps")
            .expect("exit-vps peer");
        assert!(exit.exit_node);
        assert_eq!(exit.cur_addr, "");
        assert_eq!(exit.relay, "fra");
        assert!(exit.active);
    }

    #[test]
    fn parses_logged_out_status() {
        let json = r#"{
            "BackendState": "NeedsLogin",
            "AuthURL": "https://login.tailscale.com/a/abc123",
            "Self": null,
            "Peer": null,
            "Health": ["state=NeedsLogin, wantRunning=false"]
        }"#;
        let status = parse_status(json).unwrap();
        assert_eq!(status.backend_state, "NeedsLogin");
        assert_eq!(status.auth_url, "https://login.tailscale.com/a/abc123");
        assert!(status.self_node.is_none());
    }

    #[test]
    fn ignores_unknown_fields() {
        let json = r#"{
            "BackendState": "Running",
            "BrandNewField": true,
            "Self": {
                "HostName": "box",
                "DNSName": "box.tail.ts.net.",
                "OS": "linux",
                "TailscaleIPs": ["100.64.0.1"],
                "Online": true,
                "FuturePeerField": 12
            }
        }"#;
        let status = parse_status(json).unwrap();
        assert_eq!(status.self_node.unwrap().host_name, "box");
    }
}
