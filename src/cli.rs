//! Zero-dependency command-line argument parser for z85 CLI.

#[derive(Debug, PartialEq, Eq)]
pub struct CliOptions {
    pub decode: bool,
    pub ignore_garbage: bool,
    pub padding: bool,
    pub wrap_cols: usize,
    pub file_path: Option<String>,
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

pub enum ParseAction {
    Run(CliOptions),
    PrintHelp,
    PrintVersion,
}

pub fn print_help() {
    print!(
        "Usage: z85 [OPTION]... [FILE]
Z85 encode or decode FILE, or standard input, to standard output.

With no FILE, or when FILE is -, read standard input.

Mandatory arguments to long options are mandatory for short options too.
  -d, --decode          decode data
  -i, --ignore-garbage  when decoding, ignore non-alphabet characters
  -p, --padding         enable PKCS#7 padding (encode) and unpadding (decode)
  -w, --wrap=COLS       wrap encoded lines after COLS character (default 76).
                        Use 0 to disable line wrapping
      --help            display this help and exit
      --version         output version information and exit

The data are encoded as described for the Z85 alphabet in ZeroMQ RFC 32.
By default, raw binary input for encoding must be a multiple of 4 bytes,
and decoding input must be a multiple of 5 printable Z85 characters.
When --padding is specified, PKCS#7 padding is applied.
"
    );
}

pub fn print_version() {
    println!("z85 0.1.0 (GNU coreutils compatible CLI)");
}

pub fn parse_args<I, T>(args: I) -> Result<ParseAction, String>
where
    I: IntoIterator<Item = T>,
    T: Into<String>,
{
    let mut options = CliOptions::default();
    let mut iter = args.into_iter().map(Into::into).peekable();

    // Skip program name
    iter.next();

    while let Some(arg) = iter.next() {
        if arg == "--help" {
            return Ok(ParseAction::PrintHelp);
        } else if arg == "--version" {
            return Ok(ParseAction::PrintVersion);
        } else if arg == "-" {
            if options.file_path.is_some() {
                return Err("z85: extra operand '-'".to_string());
            }
            options.file_path = Some("-".to_string());
        } else if arg.starts_with("--") {
            if arg == "--decode" {
                options.decode = true;
            } else if arg == "--ignore-garbage" {
                options.ignore_garbage = true;
            } else if arg == "--padding" {
                options.padding = true;
            } else if let Some(val_str) = arg.strip_prefix("--wrap=") {
                options.wrap_cols = parse_wrap_val(val_str)?;
            } else if arg == "--wrap" {
                let next_val = iter
                    .next()
                    .ok_option("z85: option '--wrap' requires an argument")?;
                options.wrap_cols = parse_wrap_val(&next_val)?;
            } else {
                return Err(format!("z85: unrecognized option '{}'", arg));
            }
        } else if arg.starts_with('-') && arg.len() > 1 {
            let chars: Vec<char> = arg.chars().collect();
            let mut idx = 1;
            while idx < chars.len() {
                match chars[idx] {
                    'h' => return Ok(ParseAction::PrintHelp),
                    'v' | 'V' => return Ok(ParseAction::PrintVersion),
                    'd' => options.decode = true,
                    'i' => options.ignore_garbage = true,
                    'p' => options.padding = true,
                    'w' => {
                        let remainder: String = chars[idx + 1..].iter().collect();
                        if !remainder.is_empty() {
                            options.wrap_cols = parse_wrap_val(&remainder)?;
                        } else {
                            let next_val = iter
                                .next()
                                .ok_option("z85: option requires an argument -- 'w'")?;
                            options.wrap_cols = parse_wrap_val(&next_val)?;
                        }
                        break;
                    }
                    opt => return Err(format!("z85: invalid option -- '{}'", opt)),
                }
                idx += 1;
            }
        } else {
            if options.file_path.is_some() {
                return Err(format!("z85: extra operand '{}'", arg));
            }
            options.file_path = Some(arg);
        }
    }

    Ok(ParseAction::Run(options))
}

fn parse_wrap_val(s: &str) -> Result<usize, String> {
    s.parse::<usize>()
        .map_err(|_| format!("z85: invalid wrap size: '{}'", s))
}

trait OptionExt<T> {
    fn ok_option(self, err: &'static str) -> Result<T, String>;
}

impl<T> OptionExt<T> for Option<T> {
    fn ok_option(self, err: &'static str) -> Result<T, String> {
        self.ok_or_else(|| err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
                assert_eq!(opts.file_path, Some("input.bin".to_string()));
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
}
