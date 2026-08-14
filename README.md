# z85

A zero-dependency, `base64`-compatible Z85 (ZeroMQ RFC 32) CLI tool written in Rust.

## Features

- **Zero dependencies**: Pure Rust standard library implementation.
- **GNU `base64` compatible**: Familiar CLI flags (`-d`, `-i`, `-w`, `--help`, `--version`).
- **PKCS#7 Padding support (`-p / --padding`)**: Safely encode/decode binary streams of arbitrary byte lengths.
- **Shell completions**: Included completions for Bash, Zsh, and Fish.

## Installation

### Arch Linux

Install the pre-built package from [GitHub Releases](https://github.com/nirvam/z85/releases):

```bash
sudo pacman -U https://github.com/nirvam/z85/releases/download/v0.1.0/z85-0.1.0-1-x86_64.pkg.tar.zst
```

Or build from source using `PKGBUILD`:

```bash
git clone https://github.com/nirvam/z85.git
cd z85
makepkg -si
```

### From Source (Makefile / Cargo)

```bash
make
sudo make install
```

## Usage

```
z85 [OPTION]... [FILE]
```

### Examples

**Standard encoding & decoding (Strict 4-byte / 5-char alignment per RFC 32):**

```bash
# Encode
echo -n '12345678' | z85
# Output: f!$Kwh8WxM

# Decode
echo 'f!$Kwh8WxM' | z85 -d
# Output: 12345678
```

**Arbitrary byte lengths with PKCS#7 padding (`-p`):**

```bash
# Encode arbitrary string length (13 bytes -> 16 bytes padded -> 20 Z85 chars)
echo -n 'Hello, World!' | z85 -p
# Output: nm=QNz.92jz/PV8aP?/G

# Decode padded stream
echo 'nm=QNz.92jz/PV8aP?/G' | z85 -dp
# Output: Hello, World!
```

**Line wrapping (`-w` / `--wrap`):**

```bash
# Disable line wrapping
echo -n '1234567890abcdef' | z85 -w 0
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
