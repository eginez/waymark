use std::process::ExitCode;

use clap::Parser;

use waymark::cli::{Cli, dispatch, report_exit};

fn main() -> ExitCode {
    report_exit(dispatch(&Cli::parse()))
}
