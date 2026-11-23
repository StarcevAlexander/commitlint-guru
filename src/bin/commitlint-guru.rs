use std::io::Read;
use std::path::PathBuf;
use std::process::Command;

use commitlint_guru::{Config, FormatOptions, Linter, format};

const HELP_URL: &str = "https://github.com/StarcevAlexander/commitlint-guru";

const USAGE: &str = "commitlint-guru - lint commit messages against conventional commits

Usage:
  commitlint-guru                        read the message from stdin
  commitlint-guru --edit <file>          lint a commit message file (commit-msg hook)
  commitlint-guru --last                 lint the HEAD commit

Options:
  --edit, -E <file>   read the message from <file> (relative to the git root)
  --last              lint the message of the last commit
  --config, -c <file> load rules from a JSON config (requires the json feature)
  --help-url <url>    help link printed under the problems
  --verbose           print the input line and the summary for clean messages
  --color             color the report with ANSI escapes
  --no-color          never color the report
  --version, -v       print the version
  --help, -h          print this help

Exit codes: 0 when the message is valid, 1 when it has errors, 2 for usage errors.";

struct Options {
    edit: Option<String>,
    last: bool,
    config: Option<String>,
    help_url: Option<String>,
    color: bool,
    verbose: bool,
}

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_arguments(&arguments) {
        Ok(Some(options)) => options,
        Ok(None) => return 0,
        Err(error) => {
            eprintln!("commitlint-guru: {error}\n\n{USAGE}");
            return 2;
        }
    };
    let message = match read_message(&options) {
        Ok(message) => message,
        Err(error) => {
            eprintln!("commitlint-guru: {error}");
            return 2;
        }
    };
    let config = match load_config(options.config.as_deref()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("commitlint-guru: {error}");
            return 1;
        }
    };
    let linter = match Linter::new(config) {
        Ok(linter) => linter,
        Err(error) => {
            eprintln!("commitlint-guru: {error}");
            return 1;
        }
    };
    let report = linter.lint(&message);
    let text = format(
        &report,
        &FormatOptions {
            color: options.color,
            verbose: options.verbose,
            help_url: Some(options.help_url.unwrap_or_else(|| HELP_URL.to_string())),
            ..FormatOptions::default()
        },
    );
    println!("{text}");
    i32::from(!report.valid())
}

fn parse_arguments(arguments: &[String]) -> Result<Option<Options>, String> {
    let mut options = Options {
        edit: None,
        last: false,
        config: None,
        help_url: None,
        color: false,
        verbose: false,
    };
    let mut index = 0;
    while let Some(argument) = arguments.get(index) {
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (argument.as_str(), None),
        };
        index += 1;
        let mut take = |slot: &mut Option<String>| -> Result<(), String> {
            match inline.clone().or_else(|| arguments.get(index).cloned()) {
                Some(value) => {
                    *slot = Some(value);
                    index += usize::from(inline.is_none());
                    Ok(())
                }
                None => Err(format!("{flag} expects a value")),
            }
        };
        match flag {
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(None);
            }
            "--version" | "-v" => {
                println!("commitlint-guru {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--edit" | "-E" => take(&mut options.edit)?,
            "--config" | "-c" => take(&mut options.config)?,
            "--help-url" => take(&mut options.help_url)?,
            "--last" => options.last = true,
            "--verbose" => options.verbose = true,
            "--color" => options.color = true,
            "--no-color" => options.color = false,
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    if options.last && options.edit.is_some() {
        return Err("--edit and --last are mutually exclusive".to_string());
    }
    Ok(Some(options))
}

fn read_message(options: &Options) -> Result<String, String> {
    if let Some(path) = &options.edit {
        let path = PathBuf::from(path);
        return match std::fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(error) if path.is_absolute() => Err(format!("{}: {error}", path.display())),
            Err(_) => {
                let resolved = git_root()?.join(&path);
                std::fs::read_to_string(&resolved)
                    .map_err(|error| format!("{}: {error}", resolved.display()))
            }
        };
    }
    if options.last {
        let output = Command::new("git")
            .args(["log", "-1", "--pretty=format:%B"])
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    let mut message = String::new();
    std::io::stdin()
        .read_to_string(&mut message)
        .map_err(|error| error.to_string())?;
    Ok(message)
}

fn git_root() -> Result<PathBuf, String> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("could not find the git root of the current directory".to_string());
    }
    Ok(PathBuf::from(
        String::from_utf8_lossy(&output.stdout).trim(),
    ))
}

fn load_config(path: Option<&str>) -> Result<Config, String> {
    let mut config = match path {
        Some(path) => {
            #[cfg(feature = "json")]
            {
                let json =
                    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
                Config::from_json(&json).map_err(|error| format!("{path}: {error}"))?
            }
            #[cfg(not(feature = "json"))]
            {
                return Err(format!(
                    "{path}: JSON configs need the json feature of commitlint-guru"
                ));
            }
        }
        None => Config::default(),
    };
    if config.parser.comment_char.is_none() {
        config.parser.comment_char = Some('#');
    }
    Ok(config)
}
