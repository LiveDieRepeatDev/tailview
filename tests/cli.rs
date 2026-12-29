use std::process::Command;

fn tailview() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tailview"))
}

#[test]
fn renders_fixture_as_table() {
    let output = tailview()
        .args(["--from-json", "tests/fixtures/status.json", "--no-color"])
        .output()
        .expect("run tailview");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cachy-laptop"));
    assert!(stdout.contains("home-nas"));
    assert!(stdout.contains("pixel-phone"));
    assert!(stdout.contains("this device"));
    assert!(stdout.contains("direct 192.168.1.20:41641"));
}

#[test]
fn json_and_online_flags() {
    let output = tailview()
        .args([
            "--from-json",
            "tests/fixtures/status.json",
            "--json",
            "--online",
        ])
        .output()
        .expect("run tailview");

    assert!(output.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout should be JSON");
    let devices = value["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 4);
    assert!(devices.iter().all(|d| d["online"] == true));
}

#[test]
fn logged_out_fixture_is_a_clear_error() {
    let dir = std::env::temp_dir();
    let path = dir.join("tailview-needs-login.json");
    std::fs::write(
        &path,
        r#"{"BackendState":"NeedsLogin","AuthURL":"https://login.tailscale.com/a/demo"}"#,
    )
    .unwrap();

    let output = tailview()
        .args(["--from-json", path.to_str().unwrap()])
        .output()
        .expect("run tailview");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("logged out"));
    assert!(stderr.contains("https://login.tailscale.com/a/demo"));
}
