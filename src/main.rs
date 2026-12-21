mod cli;
mod discover;
mod tokens;

use std::env;
use std::process::ExitCode;

use cli::{CliAction, parse_args, usage_text, version_text};

fn main() -> ExitCode {
    match parse_args(env::args().skip(1)) {
        Ok(CliAction::Help) => {
            print!("{}", usage_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::Version) => {
            println!("{}", version_text());
            ExitCode::SUCCESS
        }
        Ok(CliAction::Run(options)) => {
            let discovery = match discover::discover(&options.path) {
                Ok(result) => result,
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::from(2);
                }
            };
            if let Err(err) = tokens::measure_discovered(&discovery) {
                eprintln!("error: {err}");
                return ExitCode::from(2);
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            eprintln!("Run with --help for usage information.");
            ExitCode::from(2)
        }
    }
}
