#![cfg(not(test))]

use std::process::ExitCode;
use xtask::{print_usage, run_session_model, run_switchshell_bundle};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("check-switchshell-session") if args.next().is_none() => run_session_model(),
        Some("switchshell-bundle") => {
            let args = args.collect::<Vec<_>>();
            run_switchshell_bundle(&args)
        }
        Some("help" | "--help" | "-h") | None => {
            print_usage();
            ExitCode::SUCCESS
        }
        _ => {
            print_usage();
            ExitCode::from(1)
        }
    }
}
