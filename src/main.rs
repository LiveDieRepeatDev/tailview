mod cli;
mod device;
mod display;
mod error;
mod fetch;
mod status;

use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use clap::Parser;

use crate::cli::Cli;
use crate::device::{devices_from_status, filter_online};
use crate::display::{RenderOptions, clear_screen, render, stdout_supports_color};
use crate::error::TailviewError;
use crate::fetch::{ensure_ready, load_status};

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: &Cli) -> Result<(), TailviewError> {
    if cli.interval == 0 {
        return Err(TailviewError::Query(
            "--interval must be at least 1 second".into(),
        ));
    }

    let color = !cli.json && stdout_supports_color(cli.no_color);
    let opts = RenderOptions {
        json: cli.json,
        color,
    };

    if cli.watch {
        loop {
            match snapshot(cli, opts) {
                Ok(output) => {
                    if !cli.json {
                        clear_screen();
                    }
                    print!("{output}");
                }
                Err(err) => {
                    if !cli.json {
                        clear_screen();
                    }
                    eprintln!("error: {err}");
                }
            }
            thread::sleep(Duration::from_secs(cli.interval));
        }
    }

    let output = snapshot(cli, opts)?;
    print!("{output}");
    Ok(())
}

fn snapshot(cli: &Cli, opts: RenderOptions) -> Result<String, TailviewError> {
    let status = load_status(cli.from_json.as_deref())?;
    ensure_ready(&status)?;
    let devices = filter_online(devices_from_status(&status), cli.online);
    Ok(render(&status, &devices, opts))
}
