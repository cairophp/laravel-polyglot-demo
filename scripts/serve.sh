#!/usr/bin/env bash
# Serves the demo on http://127.0.0.1:8000 (config/cairo.php, cached by
# scripts/setup.sh: run it again after a change to .env). The three apps
# read one SQLite file and share APP_KEY, which Go and Rust read from the
# process environment: they do not read Laravel PHP's .env.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/app"
db="$PWD/database/database.sqlite"
APP_KEY="$(grep '^APP_KEY=' .env | cut -d= -f2-)"
export APP_KEY
export LARAVEL_GO_DATABASE_URL="sqlite://$db"
export LARAVEL_RUST_DATABASE_URL="sqlite://$db?mode=rw"
exec "$root/bin/cairo" serve server.php
