#!/usr/bin/env bash
# Builds bin/cairo: Cairo with the Go module (go/) and the Rust library
# (rust/) linked in, from Cairo's source at CAIRO_REF.
#
# Needs: Go 1.27 or newer (GOTOOLCHAIN=auto fetches it), rustup (rust/
# pins Rust 1.99.1), git, a C compiler, the headers of libcurl and libpq,
# and a thread-safe PHP with the embed SAPI at PHP_ZTS (Cairo's
# `make php` builds one into /opt/php-zts).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
ref="${CAIRO_REF:-v0.15.2}"
php_zts="${PHP_ZTS:-/opt/php-zts}"
src="$root/.build/cairo"

if [ ! -x "$php_zts/bin/php-config" ]; then
  echo "build: no thread-safe PHP at $php_zts (set PHP_ZTS, or run 'make php' in a Cairo checkout)" >&2
  exit 1
fi
if [ ! -d "$src/.git" ]; then
  git clone --quiet --depth 1 --branch "$ref" https://github.com/cairophp/cairo "$src"
fi
# go-modules edits Cairo's go.mod: start from the release's each time.
git -C "$src" checkout --quiet -- go.mod go.sum

echo "build: the Rust library (Laravel Rust's chirps app)"
(cd "$root/rust" && "$src/scripts/rust-lib.sh" "$root/rust" "$root/.build/rust")

echo "build: the Go module (Laravel Go's chirps app)"
cd "$src"
export GOTOOLCHAIN="${GOTOOLCHAIN:-auto}" CGO_ENABLED=1
go run ./scripts/go-modules "$root/go"

echo "build: cairo"
CGO_CFLAGS="$("$php_zts/bin/php-config" --includes)"
CGO_LDFLAGS="-L$php_zts/lib -Wl,-rpath,$php_zts/lib -L$root/.build/rust"
export CGO_CFLAGS CGO_LDFLAGS
mkdir -p "$root/bin"
# Go links again only for what it compiled itself: write a new file.
go build -tags rust,nomercure -o "$root/bin/cairo.new" ./cmd/cairo
mv "$root/bin/cairo.new" "$root/bin/cairo"
"$root/bin/cairo" funcs
