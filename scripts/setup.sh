#!/usr/bin/env bash
# Installs the PHP app and its database with the PHP inside bin/cairo:
# Composer packages, .env with a new APP_KEY, the SQLite file, the
# migrations (Laravel's 10 authors and 200 chirps), and Laravel's caches.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
php=("$root/bin/cairo" php)
cd "$root/app"
"${php[@]}" "$(command -v composer)" install --no-interaction --no-dev --prefer-dist
[ -f .env ] || cp .env.example .env
grep -q '^APP_KEY=base64:' .env || "${php[@]}" artisan key:generate --force
touch database/database.sqlite
"${php[@]}" artisan migrate --force
"${php[@]}" artisan config:cache
"${php[@]}" artisan route:cache
