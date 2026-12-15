use std::process::ExitCode;

use clap::Parser;

use waymark::cli::{Cli, run};
use waymark::error::Result;
use waymark::git::CliGitStore;

fn dispatch(cli: &Cli) -> Result<String> {
    let git = match cli.repo.as_deref() {
        Some(path) => CliGitStore::discover_from(path)?,
        None => CliGitStore::discover()?,
    };
    run(cli, &git)
}

fn report(result: Result<String>) -> ExitCode {
    match result {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    report(dispatch(&Cli::parse()))
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;
    use tempfile::tempdir;
    use waymark::cli::{Cli, ColorMode, Command};

    use super::{dispatch, report};

    #[test]
    fn dispatch_and_report_handle_errors_outside_git_repo() {
        let dir = tempdir().expect("tempdir");
        let cli = Cli {
            repo: Some(dir.path().to_path_buf()),
            color: ColorMode::Never,
            command: Command::Init,
        };
        assert_eq!(report(dispatch(&cli)), ExitCode::FAILURE);
        assert_eq!(report(Ok(String::new())), ExitCode::SUCCESS);
    }
}
