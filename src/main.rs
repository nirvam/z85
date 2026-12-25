mod cli;
mod codec;

use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use cli::{parse_args, print_help, print_version, CliError, CliOptions, ParseAction};
use codec::CodecError;

enum AppError {
    Cli(CliError),
    Codec(CodecError),
    Io(io::Error),
}

impl AppError {
    fn is_broken_pipe(&self) -> bool {
        match self {
            Self::Codec(err) => err.is_broken_pipe(),
            Self::Io(err) => err.kind() == io::ErrorKind::BrokenPipe,
            Self::Cli(_) => false,
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cli(err) => write!(f, "{err}"),
            Self::Codec(err) => write!(f, "{err}"),
            Self::Io(err) => write!(f, "{err}"),
        }
    }
}

impl From<CliError> for AppError {
    fn from(err: CliError) -> Self {
        Self::Cli(err)
    }
}

impl From<CodecError> for AppError {
    fn from(err: CodecError) -> Self {
        Self::Codec(err)
    }
}

impl From<io::Error> for AppError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if err.is_broken_pipe() => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("z85: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), AppError> {
    let opts = match parse_args(std::env::args_os())? {
        ParseAction::PrintHelp => {
            print_help();
            return Ok(());
        }
        ParseAction::PrintVersion => {
            print_version();
            return Ok(());
        }
        ParseAction::Run(opts) => opts,
    };

    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());

    match opts.file_path.as_deref().filter(|p| *p != Path::new("-")) {
        None => {
            let stdin = io::stdin();
            let mut reader = BufReader::new(stdin.lock());
            process_stream(&mut reader, &mut writer, &opts)?;
        }
        Some(file_path) => {
            let file = File::open(file_path)?;
            let mut reader = BufReader::new(file);
            process_stream(&mut reader, &mut writer, &opts)?;
        }
    }

    writer.flush()?;
    Ok(())
}

fn process_stream<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    opts: &CliOptions,
) -> Result<(), CodecError> {
    if opts.decode {
        codec::decode_stream(reader, writer, opts.ignore_garbage, opts.padding)
    } else {
        codec::encode_stream(reader, writer, opts.padding, opts.wrap_cols)
    }
}
