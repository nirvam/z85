# z85

A zero-dependency, `base64`-compatible Z85 (ZeroMQ RFC 32) CLI tool written in Rust.

## Features

- **Zero dependencies**: Pure Rust standard library implementation with constant-memory streaming I/O.
- **GNU `base64` compatible**: Familiar CLI flags (`-d`, `-i`, `-w`, `--`, `--help`, `--version`), matching GNU `base64` empty-input and `-w 0` semantics.
- **Strict PKCS#7 Padding (`-p / --padding`)**: Bijective encoding/decoding for arbitrary byte lengths—padded streams are always non-empty.
- **Shell completions**: Included completions for Bash, Zsh, and Fish.

## Installation

### Arch Linux (AUR)

Install from AUR using your favorite AUR helper:

```bash
# Build from source
paru -S z85

# Pre-built binary
paru -S z85-bin
```

### Pre-built Binaries (Linux / macOS / Windows)

Download the pre-compiled archive for your platform and architecture from [GitHub Releases](https://github.com/nirvam/z85/releases).

### From Source (Makefile / Cargo)

```bash
make
sudo make install
```

## Usage

```
z85 [OPTION]... [FILE]
```

### Empty Input Semantics

- **Default (without `-p`)**: Matches GNU `base64`—empty input encodes and decodes to empty output (0 bytes).
- **With `-p / --padding`**: Enforces strict PKCS#7 bijectivity—every encoded stream is guaranteed to be non-empty (empty input encodes to a 5-character `[4, 4, 4, 4]` padding block), and decoding rejects empty input as invalid padding.

### Examples

**Standard encoding & decoding (strict 4-byte / 5-char alignment per RFC 32):**

```bash
# Encode
printf '12345678' | z85
# Output: f!$Kwh8WxM

# Decode
echo 'f!$Kwh8WxM' | z85 -d
# Output: 12345678
```

**Arbitrary byte lengths with strict PKCS#7 padding (`-p`):**

```bash
# Encode arbitrary string length (13 bytes -> 16 bytes padded -> 20 Z85 chars)
printf 'Hello, World!' | z85 -p
# Output: nm=QNz.92jz/PV8aP?/G

# Decode padded stream
echo 'nm=QNz.92jz/PV8aP?/G' | z85 -dp
# Output: Hello, World!
```

**Line wrapping (`-w` / `--wrap`):**

```bash
# Disable line wrapping and trailing newline (GNU base64 compatible)
printf '1234567890abcdef' | z85 -w 0
# Output: f!$Kwh8WxMiws(Jv}od.
```

**Ignoring non-Z85 garbage characters (`-i`):**

```bash
# Ignore invalid characters (e.g. '~') during decoding
echo 'f!$K~wh~8W~xM' | z85 -di
# Output: 12345678
```

## License

[MIT](LICENSE) © Marvin Zhang
