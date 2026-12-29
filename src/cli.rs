use std::path::PathBuf;

use clap::Parser;

/// List Tailscale devices and connection status on the local tailnet.
#[derive(Debug, Parser)]
#[command(name = "tailview", version, about, long_about = None)]
pub struct Cli {
    /// Print machine-readable JSON instead of a table
    #[arg(long)]
    pub json: bool,

    /// Show only devices that are currently online
    #[arg(long)]
    pub online: bool,

    /// Refresh the listing until interrupted
    #[arg(short, long)]
    pub watch: bool,

    /// Refresh interval in seconds when using --watch
    #[arg(long, default_value_t = 2, value_name = "SECS")]
    pub interval: u64,

    /// Disable colored output
    #[arg(long)]
    pub no_color: bool,

    /// Read Tailscale status JSON from a file instead of querying the daemon
    #[arg(long, value_name = "PATH", hide = true)]
    pub from_json: Option<PathBuf>,
}
