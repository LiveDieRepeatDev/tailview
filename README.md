# tailview

`tailview` is a small terminal app for CachyOS and Arch Linux. It lists every Tailscale device on your tailnet with hostname, Tailscale IPs, OS, online/offline status, last seen, whether the row is this machine, exit-node role, and whether the path is direct or relayed (DERP) when that information is available.

It reads the local Tailscale daemon. No API key is required.

## Requirements

- CachyOS, Arch Linux, or another Linux system with Tailscale
- `tailscaled` running and logged in (`sudo tailscale up`)
- Permission to talk to the local daemon (the Tailscale operator user, or root)

Install and start Tailscale if needed:

```bash
sudo pacman -S tailscale
sudo systemctl enable --now tailscaled
sudo tailscale up
```

Optional: allow your user to query Tailscale without `sudo`:

```bash
sudo tailscale set --operator=$USER
```

## Install

### From a clone with Cargo

```bash
git clone https://github.com/calebwarta-dev/tailview.git
cd tailview
cargo install --path . --locked
```

This puts `tailview` in `~/.cargo/bin`. Make sure that directory is on your `PATH`.

### Arch / CachyOS package (`makepkg`)

`makepkg` unpacks sources into `./src` by default, which collides with this crate's Rust sources. Point `BUILDDIR` at a separate directory:

```bash
git clone https://github.com/calebwarta-dev/tailview.git
cd tailview
BUILDDIR="$PWD/.makepkg" makepkg -si
```

That builds a package with Cargo and installs `/usr/bin/tailview`. Runtime dependency: `tailscale`.

## Usage

```bash
tailview                 # colored table of every device
tailview --online        # hide offline devices
tailview --json          # machine-readable JSON
tailview --watch         # refresh every 2 seconds
tailview --watch --interval 5
tailview --no-color
tailview --help
```

### Example output

```
Tailscale devices  ·  example-test.ts.net
5 devices  ·  4 online  ·  backend Running

HOST                         TAILSCALE IP  OS       STATUS   LAST SEEN  PATH                            EXIT NODE
cachy-laptop  (this device)  100.64.0.10   linux    online   —          local                           —
exit-vps                     100.64.0.40   linux    online   —          relay fra                       in use
home-nas                     100.64.0.20   linux    online   —          direct 192.168.1.20:41641       offers
office-pc                    100.64.0.50   windows  online   —          peer-relay 100.64.0.20:41641:1  —
pixel-phone                  100.64.0.30   android  offline  3h ago     —                               —
```

`LAST SEEN` is relative to the current time, so the offline row will differ when you run it.

`--json` prints a cleaned-up report:

```json
{
  "backend_state": "Running",
  "tailnet": "example-test.ts.net",
  "devices": [
    {
      "hostname": "cachy-laptop",
      "dns_name": "cachy-laptop.example-test.ts.net",
      "tailscale_ips": ["100.64.0.10", "fd7a:115c:a1e0::10"],
      "os": "linux",
      "online": true,
      "is_self": true,
      "exit_node": "none",
      "path": { "kind": "local" },
      "active": false
    }
  ]
}
```

## How it gets status

1. Prefer `tailscale status --json`, which already knows the daemon socket and operator permissions.
2. If the CLI is missing, query the LocalAPI on the tailscaled Unix socket (`/var/run/tailscale/tailscaled.sock`, `/run/tailscale/tailscaled.sock`, `$TS_SOCKET`, or `/tmp/tailscaled.sock`).

Errors are explicit when Tailscale is not installed, the daemon is not running, the node is logged out, the machine still needs admin approval, or Tailscale is stopped.

## Development

```bash
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Unit tests parse `tests/fixtures/status.json`, a sample of `tailscale status --json`.

## License

MIT
