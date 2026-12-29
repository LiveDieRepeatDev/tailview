use std::path::PathBuf;

/// User-facing failures while talking to Tailscale or rendering status.
#[derive(Debug, thiserror::Error)]
pub enum TailviewError {
    #[error(
        "Tailscale does not appear to be installed.\n\
         The `tailscale` command was not found, and no tailscaled socket was available.\n\
         On CachyOS / Arch Linux, install it with:\n\
         \n\
           sudo pacman -S tailscale\n\
         \n\
         Then start the daemon and log in:\n\
         \n\
           sudo systemctl enable --now tailscaled\n\
           sudo tailscale up"
    )]
    NotInstalled,

    #[error(
        "Tailscale is installed but the daemon is not running.\n\
         Start it with:\n\
         \n\
           sudo systemctl enable --now tailscaled\n\
         \n\
         Details: {details}"
    )]
    NotRunning { details: String },

    #[error(
        "Tailscale is logged out.\n\
         Log in with:\n\
         \n\
           sudo tailscale up{auth_hint}"
    )]
    LoggedOut { auth_hint: String },

    #[error(
        "This machine is not yet approved by a tailnet admin.\n\
         Ask an admin to authorize the device, then run `tailview` again."
    )]
    NeedsMachineAuth,

    #[error(
        "Tailscale is stopped.\n\
         Bring it up with:\n\
         \n\
           sudo tailscale up"
    )]
    Stopped,

    #[error("Tailscale is still starting. Try again in a moment.")]
    Starting,

    #[error("Tailscale reported an unexpected backend state: {0}")]
    UnexpectedState(String),

    #[error("failed to parse Tailscale status JSON: {0}")]
    Parse(#[from] serde_json::Error),

    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to query Tailscale: {0}")]
    Query(String),

    #[error("{0}")]
    Io(#[from] std::io::Error),
}

impl TailviewError {
    pub fn logged_out(auth_url: &str) -> Self {
        let auth_hint = if auth_url.is_empty() {
            String::new()
        } else {
            format!("\n\nOr open this login URL:\n\n  {auth_url}")
        };
        Self::LoggedOut { auth_hint }
    }
}
