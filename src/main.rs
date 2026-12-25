mod audit;
mod cli;
mod discover;
mod report;
mod tokens;

use std::env;
use std::process::ExitCode;

use cli::{CliAction, OutputFormat, parse_args, usage_text, version_text};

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
            let summary = match tokens::measure_discovered(&discovery) {
                Ok(result) => result,
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::from(2);
                }
            };
            let mut report = audit::audit_budget(&summary, &options);
            match audit::audit_references(&discovery, &options.path) {
                Ok(mut ref_findings) => report.findings.append(&mut ref_findings),
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::from(2);
                }
            }
            match audit::audit_hygiene(&discovery, &options.path) {
                Ok(mut hygiene_findings) => report.findings.append(&mut hygiene_findings),
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::from(2);
                }
            }
            match options.format {
                OutputFormat::Text => print!("{}", report::render_text(&report)),
                OutputFormat::Json => {
                    eprintln!("error: JSON output is not implemented yet");
                    return ExitCode::from(2);
                }
            }
            if report.should_fail(options.strict) {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(err) => {
            eprintln!("error: {err}");
            eprintln!("Run with --help for usage information.");
            ExitCode::from(2)
        }
    }
}
