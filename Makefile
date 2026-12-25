CARGO ?= cargo
PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
MANDIR ?= $(PREFIX)/share/man/man1
SHAREDIR ?= $(PREFIX)/share

.PHONY: all build check test clean install

all: build

build:
	$(CARGO) build --release

check:
	$(CARGO) fmt --check
	$(CARGO) clippy --all-targets -- -D warnings

test:
	$(CARGO) test

clean:
	$(CARGO) clean

install: build
	install -Dm755 target/release/z85 $(DESTDIR)$(BINDIR)/z85
	install -Dm644 z85.1 $(DESTDIR)$(MANDIR)/z85.1
	install -Dm644 completions/bash/z85 $(DESTDIR)$(SHAREDIR)/bash-completion/completions/z85
	install -Dm644 completions/zsh/_z85 $(DESTDIR)$(SHAREDIR)/zsh/site-functions/_z85
	install -Dm644 completions/fish/z85.fish $(DESTDIR)$(SHAREDIR)/fish/vendor_completions.d/z85.fish
