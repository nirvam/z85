use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn z85_bin() -> &'static str {
    env!("CARGO_BIN_EXE_z85")
}

fn run_with_stdin(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(z85_bin())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn z85");

    let mut stdin = child.stdin.take().expect("stdin pipe");
    let data = input.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });

    let output = child.wait_with_output().expect("failed to wait on z85");
    writer.join().expect("stdin writer thread panicked");
    output
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let mut path = std::env::temp_dir();
        path.push(format!("z85_test_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("failed to create temp dir");
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn cli_empty_input_without_padding_matches_gnu_base64() {
    let out_default = run_with_stdin(&[], b"");
    assert!(out_default.status.success());
    assert_eq!(out_default.stdout, b"");

    let out_nowrap = run_with_stdin(&["-w", "0"], b"");
    assert!(out_nowrap.status.success());
    assert_eq!(out_nowrap.stdout, b"");

    let out_decode = run_with_stdin(&["-d"], b"");
    assert!(out_decode.status.success());
    assert_eq!(out_decode.stdout, b"");
}

#[test]
fn cli_empty_input_with_padding_is_strict_pkcs7_bijection() {
    let enc = run_with_stdin(&["-p", "-w", "0"], b"");
    assert!(enc.status.success());
    assert_eq!(enc.stdout.len(), 5);

    let dec = run_with_stdin(&["-dp"], &enc.stdout);
    assert!(dec.status.success());
    assert_eq!(dec.stdout, b"");

    // Empty stream is invalid for strict PKCS#7 decoding.
    let bad_empty = run_with_stdin(&["-dp"], b"");
    assert!(!bad_empty.status.success());

    let bad_ws = run_with_stdin(&["-dp"], b"  \n\t ");
    assert!(!bad_ws.status.success());
}

#[test]
fn cli_wrap_zero_omits_trailing_newline_like_gnu_base64() {
    let out = run_with_stdin(&["-w", "0"], b"12345678");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"f!$Kwh8WxM");

    let out_default = run_with_stdin(&[], b"12345678");
    assert!(out_default.status.success());
    assert_eq!(out_default.stdout, b"f!$Kwh8WxM\n");

    let out_wrapped = run_with_stdin(&["-w", "5"], b"12345678");
    assert!(out_wrapped.status.success());
    assert_eq!(out_wrapped.stdout, b"f!$Kw\nh8WxM\n");

    let out_uneven = run_with_stdin(&["-w", "4"], b"12345678");
    assert!(out_uneven.status.success());
    assert_eq!(out_uneven.stdout, b"f!$K\nwh8W\nxM\n");
}

#[test]
fn cli_ignore_garbage_end_to_end() {
    let out = run_with_stdin(&["-di"], b"f!$K~wh~8W~xM\n");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"12345678");

    let err = run_with_stdin(&["-d"], b"f!$K~wh~8W~xM\n");
    assert!(!err.status.success());
}

#[test]
fn cli_double_dash_supports_dash_prefixed_filename() {
    let dir = TempDir::new("double_dash");
    let file_path = dir.path.join("-input.bin");
    fs::write(&file_path, b"12345678").expect("failed to write test file");

    let out = Command::new(z85_bin())
        .current_dir(&dir.path)
        .args(["-w", "0", "--", "-input.bin"])
        .output()
        .expect("failed to run z85");

    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"f!$Kwh8WxM");
}

#[cfg(unix)]
#[test]
fn cli_non_utf8_filename_does_not_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = TempDir::new("non_utf8");
    let raw_name = OsStr::from_bytes(b"bad_\xff_name.bin");
    let file_path = dir.path.join(raw_name);
    fs::write(&file_path, b"12345678").expect("failed to write non-utf8 file");

    let out = Command::new(z85_bin())
        .arg("-w0")
        .arg(&file_path)
        .output()
        .expect("failed to run z85");

    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"f!$Kwh8WxM");
}

#[cfg(unix)]
#[test]
fn cli_broken_pipe_exits_silently() {
    use std::io::Read;

    let payload = vec![0xABu8; 512 * 1024]; // 512 KiB
    let mut child = Command::new(z85_bin())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn z85");

    let mut stdin = child.stdin.take().expect("stdin");
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&payload);
    });

    // Read a tiny prefix, then immediately close stdout to trigger BrokenPipe.
    let mut stdout = child.stdout.take().expect("stdout");
    let mut buf = [0u8; 16];
    let _ = stdout.read(&mut buf);
    drop(stdout);

    let _ = writer.join();
    let out = child.wait_with_output().expect("wait");
    assert!(
        out.status.success(),
        "expected clean exit on BrokenPipe, got {:?}, stderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "expected empty stderr on BrokenPipe, got: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn cli_streaming_large_roundtrip() {
    // 256 KiB + 3 bytes (non-aligned, forces multi-buffer streaming & padding)
    let payload: Vec<u8> = (0..(256 * 1024 + 3))
        .map(|i| ((i * 131 + 17) & 0xFF) as u8)
        .collect();

    let enc = run_with_stdin(&["-p", "-w", "76"], &payload);
    assert!(enc.status.success());

    let dec = run_with_stdin(&["-dp"], &enc.stdout);
    assert!(dec.status.success());
    assert_eq!(dec.stdout, payload);
}

#[test]
fn cli_help_and_version_content() {
    let help = Command::new(z85_bin())
        .arg("--help")
        .output()
        .expect("failed to run --help");
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("-h, --help"));
    assert!(help_text.contains("-v, -V, --version"));
    assert!(help_text.contains("non-empty"));

    let version = Command::new(z85_bin())
        .arg("--version")
        .output()
        .expect("failed to run --version");
    assert!(version.status.success());
    let version_text = String::from_utf8_lossy(&version.stdout);
    assert!(version_text.contains(env!("CARGO_PKG_VERSION")));
}
