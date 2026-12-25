//! Zero-dependency command-line argument parser for z85 CLI.

use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub struct CliOptions {
    pub decode: bool,
    pub ignore_garbage: bool,
    pub padding: bool,
    pub wrap_cols: usize,
    pub file_path: Option<PathBuf>,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            decode: false,
            ignore_garbage: false,
            padding: false,
            wrap_cols: 76,
            file_path: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseAction {
    Run(CliOptions),
    PrintHelp,
    PrintVersion,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CliError {
    ExtraOperand(String),
    UnrecognizedOption(String),
    InvalidShortOption(char),
    MissingOptionArg(&'static str),
    InvalidWrapSize(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExtraOperand(op) => write!(f, "extra operand '{op}'"),
            Self::UnrecognizedOption(opt) => write!(f, "unrecognized option '{opt}'"),
            Self::InvalidShortOption(ch) => write!(f, "invalid option -- '{ch}'"),
            Self::MissingOptionArg(msg) => write!(f, "{msg}"),
            Self::InvalidWrapSize(val) => write!(f, "invalid wrap size: '{val}'"),
        }
    }
}

impl Error for CliError {}

pub fn print_help() {
    print!(
        "Usage: z85 [OPTION]... [FILE]
Z85 encode or decode FILE, or standard input, to standard output.

With no FILE, or when FILE is -, read standard input.

Mandatory arguments to long options are mandatory for short options too.
  -d, --decode          decode data
  -i, --ignore-garbage  when decoding, ignore non-alphabet characters
  -p, --padding         enable strict PKCS#7 padding (encode) and unpadding (decode)
  -w, --wrap=COLS       wrap encoded lines after COLS characters (default 76).
                        Use 0 to disable line wrapping and trailing newline
  -h, --help            display this help and exit
  -v, -V, --version     output version information and exit

The data are encoded as described for the Z85 alphabet in ZeroMQ RFC 32.
By default (without --padding), raw binary input for encoding must be a multiple
of 4 bytes, decoding input must be a multiple of 5 Z85 characters (whitespace
ignored), and empty input produces empty output (matching GNU base64).
When --padding is specified, strict PKCS#7 padding (1-4 bytes) is applied to
guarantee bijectivity: encoded output is always non-empty (even for empty input),
and empty input is rejected when decoding.
"
    );
}

pub fn print_version() {
    println!(
        "z85 {} (GNU coreutils compatible CLI)",
        env!("CARGO_PKG_VERSION")
    );
}

pub fn parse_args<I, T>(args: I) -> Result<ParseAction, CliError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let mut options = CliOptions::default();
    let mut iter = args.into_iter().map(Into::into);
    let mut end_of_options = false;

    // Skip program name
    iter.next();

    while let Some(arg) = iter.next() {
        if end_of_options {
            assign_file_path(&mut options, arg)?;
            continue;
        }

        let Some(arg_str) = arg.to_str() else {
            // Non-UTF-8 arguments cannot be valid ASCII flags; treat as positional file path.
            assign_file_path(&mut options, arg)?;
            continue;
        };

        if arg_str == "--" {
            end_of_options = true;
        } else if arg_str == "-" {
            assign_file_path(&mut options, arg)?;
        } else if arg_str == "--help" {
            return Ok(ParseAction::PrintHelp);
        } else if arg_str == "--version" {
            return Ok(ParseAction::PrintVersion);
        } else if arg_str.starts_with("--") {
            if arg_str == "--decode" {
                options.decode = true;
            } else if arg_str == "--ignore-garbage" {
                options.ignore_garbage = true;
            } else if arg_str == "--padding" {
                options.padding = true;
            } else if let Some(val_str) = arg_str.strip_prefix("--wrap=") {
                options.wrap_cols = parse_wrap_val(val_str)?;
            } else if arg_str == "--wrap" {
                let next_val = iter.next().ok_or(CliError::MissingOptionArg(
                    "option '--wrap' requires an argument",
                ))?;
                options.wrap_cols = parse_wrap_val(&next_val.to_string_lossy())?;
            } else {
                return Err(CliError::UnrecognizedOption(arg_str.to_string()));
            }
        } else if let Some(short_flags) = arg_str.strip_prefix('-') {
            if short_flags.is_empty() {
                assign_file_path(&mut options, arg)?;
                continue;
            }
            let mut chars = short_flags.chars();
            while let Some(ch) = chars.next() {
                match ch {
                    'h' => return Ok(ParseAction::PrintHelp),
                    'v' | 'V' => return Ok(ParseAction::PrintVersion),
                    'd' => options.decode = true,
                    'i' => options.ignore_garbage = true,
                    'p' => options.padding = true,
                    'w' => {
                        let remainder = chars.as_str();
                        if !remainder.is_empty() {
                            options.wrap_cols = parse_wrap_val(remainder)?;
                        } else {
                            let next_val = iter.next().ok_or(CliError::MissingOptionArg(
                                "option requires an argument -- 'w'",
                            ))?;
                            options.wrap_cols = parse_wrap_val(&next_val.to_string_lossy())?;
                        }
                        break;
                    }
                    opt => return Err(CliError::InvalidShortOption(opt)),
                }
            }
        } else {
            assign_file_path(&mut options, arg)?;
        }
    }

    Ok(ParseAction::Run(options))
}

fn assign_file_path(options: &mut CliOptions, arg: OsString) -> Result<(), CliError> {
    if options.file_path.is_some() {
        return Err(CliError::ExtraOperand(arg.to_string_lossy().into_owned()));
    }
    options.file_path = Some(PathBuf::from(arg));
    Ok(())
}

fn parse_wrap_val(s: &str) -> Result<usize, CliError> {
    s.parse::<usize>()
        .map_err(|_| CliError::InvalidWrapSize(s.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_parse_defaults() {
        let args = vec!["z85"];
        match parse_args(args).unwrap() {
            ParseAction::Run(opts) => {
                assert_eq!(opts, CliOptions::default());
            }
            _ => panic!("expected Run"),
        }
    }

    #[test]
    fn test_parse_flags() {
        let args = vec!["z85", "-dipw20", "input.bin"];
        match parse_args(args).unwrap() {
            ParseAction::Run(opts) => {
                assert!(opts.decode);
                assert!(opts.ignore_garbage);
                assert!(opts.padding);
                assert_eq!(opts.wrap_cols, 20);
                assert_eq!(opts.file_path.as_deref(), Some(Path::new("input.bin")));
            }
            _ => panic!("expected Run"),
        }
    }

    #[test]
    fn test_parse_long_opts() {
        let args = vec![
            "z85",
            "--decode",
            "--ignore-garbage",
            "--padding",
            "--wrap=0",
        ];
        match parse_args(args).unwrap() {
            ParseAction::Run(opts) => {
                assert!(opts.decode);
                assert!(opts.ignore_garbage);
                assert!(opts.padding);
                assert_eq!(opts.wrap_cols, 0);
                assert_eq!(opts.file_path, None);
            }
            _ => panic!("expected Run"),
        }
    }

    #[test]
    fn test_parse_wrap_separate_args() {
        match parse_args(["z85", "-w", "40"]).unwrap() {
            ParseAction::Run(opts) => assert_eq!(opts.wrap_cols, 40),
            _ => panic!("expected Run"),
        }
        match parse_args(["z85", "--wrap", "0"]).unwrap() {
            ParseAction::Run(opts) => assert_eq!(opts.wrap_cols, 0),
            _ => panic!("expected Run"),
        }
    }

    #[test]
    fn test_parse_stdin_dash() {
        match parse_args(["z85", "-"]).unwrap() {
            ParseAction::Run(opts) => {
                assert_eq!(opts.file_path.as_deref(), Some(Path::new("-")));
            }
            _ => panic!("expected Run"),
        }
    }

    #[test]
    fn test_parse_help_and_version_variants() {
        for flag in ["--help", "-h"] {
            assert_eq!(parse_args(["z85", flag]).unwrap(), ParseAction::PrintHelp);
        }
        for flag in ["--version", "-v", "-V"] {
            assert_eq!(
                parse_args(["z85", flag]).unwrap(),
                ParseAction::PrintVersion
            );
        }
    }

    #[test]
    fn test_parse_double_dash_terminator() {
        match parse_args(["z85", "--", "-d"]).unwrap() {
            ParseAction::Run(opts) => {
                assert!(!opts.decode);
                assert_eq!(opts.file_path.as_deref(), Some(Path::new("-d")));
            }
            _ => panic!("expected Run"),
        }

        match parse_args(["z85", "-p", "--", "--help"]).unwrap() {
            ParseAction::Run(opts) => {
                assert!(opts.padding);
                assert_eq!(opts.file_path.as_deref(), Some(Path::new("--help")));
            }
            _ => panic!("expected Run"),
        }
    }

    #[test]
    fn test_parse_errors() {
        let invalid_cases: &[&[&str]] = &[
            &["z85", "a.bin", "b.bin"],
            &["z85", "-", "b.bin"],
            &["z85", "--", "-a", "-b"],
            &["z85", "--unknown"],
            &["z85", "-x"],
            &["z85", "-w"],
            &["z85", "--wrap"],
            &["z85", "-w", "abc"],
            &["z85", "--wrap=-1"],
        ];

        for args in invalid_cases {
            assert!(
                parse_args(args.iter().copied()).is_err(),
                "expected error for {args:?}"
            );
        }
    }
}
