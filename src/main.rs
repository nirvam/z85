mod cli;
mod codec;

use std::fs::File;
use std::io::{self, Read, Write};
use std::process::exit;

use cli::{parse_args, print_help, print_version, ParseAction};

fn main() {
    let action = match parse_args(std::env::args()) {
        Ok(action) => action,
        Err(err) => {
            eprintln!("{}", err);
            exit(1);
        }
    };

    let opts = match action {
        ParseAction::PrintHelp => {
            print_help();
            return;
        }
        ParseAction::PrintVersion => {
            print_version();
            return;
        }
        ParseAction::Run(opts) => opts,
    };

    let input_bytes = match read_input(opts.file_path.as_deref()) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("z85: {}", err);
            exit(1);
        }
    };

    if opts.decode {
        match codec::decode(&input_bytes, opts.ignore_garbage, opts.padding) {
            Ok(decoded_bytes) => {
                let mut stdout = io::stdout().lock();
                if let Err(err) = stdout.write_all(&decoded_bytes) {
                    eprintln!("z85: write error: {}", err);
                    exit(1);
                }
            }
            Err(err) => {
                eprintln!("{}", err);
                exit(1);
            }
        }
    } else {
        match codec::encode(&input_bytes, opts.padding) {
            Ok(encoded_str) => {
                let stdout = io::stdout();
                let mut handle = stdout.lock();
                if opts.wrap_cols == 0 {
                    if let Err(err) = writeln!(handle, "{}", encoded_str) {
                        eprintln!("z85: write error: {}", err);
                        exit(1);
                    }
                } else {
                    let chars: Vec<char> = encoded_str.chars().collect();
                    for chunk in chars.chunks(opts.wrap_cols) {
                        let line: String = chunk.iter().collect();
                        if let Err(err) = writeln!(handle, "{}", line) {
                            eprintln!("z85: write error: {}", err);
                            exit(1);
                        }
                    }
                }
            }
            Err(err) => {
                eprintln!("{}", err);
                exit(1);
            }
        }
    }
}

fn read_input(path: Option<&str>) -> io::Result<Vec<u8>> {
    let mut buffer = Vec::new();
    match path {
        None | Some("-") => {
            let mut stdin = io::stdin().lock();
            stdin.read_to_end(&mut buffer)?;
        }
        Some(file_path) => {
            let mut file = File::open(file_path)?;
            file.read_to_end(&mut buffer)?;
        }
    }
    Ok(buffer)
}
