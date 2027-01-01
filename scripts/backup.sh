#!/usr/bin/env bash
# Back the database up (WPM-R89, WPM-R117): a custom-format pg_dump, ENCRYPTED, owner-only, with a
# checksum and a keyed tag, and old backups pruned.
#
#   WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE=/path/to/key DATABASE_URL=postgres://… scripts/backup.sh [OUTPUT_DIR]
#
# The database is chosen as the service chooses it: DB_URL, else DATABASE_URL. Both set to different values is refused (exit 2).
# Or DB_URL_FILE names a file holding the address, and then neither of the two is set.
#
# The key file's first line is the passphrase. Make one with
#   umask 077; openssl rand -base64 48 > backup.key
# and keep it APART from the backups (a secrets manager, a hardware module, a second person's
# safe). A backup without the key is unreadable; a key kept beside its backups protects nothing.
#
# The dump is piped straight into the encryption, so the plaintext never touches the disk.
# Output: wpm-<db>-<time>.dump.enc, its .sha256, and a .hmac (HMAC-SHA256 over the ciphertext,
# with a key derived from the same passphrase) that restore.sh checks BEFORE decrypting, so a
# wrong key or a damaged or altered file is named as such.
# The cipher is AES-256-CBC with PBKDF2 (600000 iterations) from the openssl in your PATH. It is
# a pragmatic choice that every host has; where you can, use your platform's own encrypted
# storage or a KMS as well.
#
# Without WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE the script REFUSES, unless WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT=1 says you accept
# an unencrypted backup (then it warns). Database dumps hold everyone's personal data.
#
# OUTPUT_DIR defaults to ./backups. Keep the output off the host that holds the database.
# BACKUP_RETENTION_DAYS (default 35 calendar days) is how long a backup is kept:
# older ones matching wpm-*.dump* in OUTPUT_DIR are deleted, so erased data does
# not live on in backups indefinitely (WPM-D63).
set -euo pipefail
umask 077

# The database the service would use: DB_URL, else DATABASE_URL (WPM-R335). When both are set and differ, neither is guessed at.
if [ -n "${DB_URL:-}" ] && [ -n "${DATABASE_URL:-}" ] && [ "$DB_URL" != "$DATABASE_URL" ]; then
  echo "refusing: DB_URL and DATABASE_URL differ; unset the one you do not mean, or give both the same value" >&2
  exit 2
fi
url="${DB_URL:-${DATABASE_URL:-}}"
# Or the file DB_URL_FILE names, as the service reads it: not beside an address, its line ending dropped, a blank one unset.
if [ -n "${DB_URL_FILE:-}" ]; then
  if [ -n "$url" ]; then
    echo "refusing: DB_URL_FILE is set beside DB_URL or DATABASE_URL; set one, as the service requires" >&2
    exit 2
  fi
  url="$(cat -- "$DB_URL_FILE" 2>/dev/null)" || { echo "DB_URL_FILE $DB_URL_FILE cannot be read" >&2; exit 2; }
  url="${url%$'\r'}"
  [ -n "${url//[[:space:]]/}" ] || { echo "DB_URL_FILE $DB_URL_FILE holds no address" >&2; exit 2; }
fi
: "${url:?set DATABASE_URL to the database to back up}"
out="${1:-./backups}"
keep="${BACKUP_RETENTION_DAYS:-35}"
case "$keep" in '' | *[!0-9]*) echo "BACKUP_RETENTION_DAYS must be a whole number of calendar days" >&2; exit 2 ;; esac

key="${WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE:-}"
if [ -n "$key" ]; then
  [ -r "$key" ] || { echo "WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE $key is not a readable file" >&2; exit 2; }
  pass="$(head -n1 "$key")"
  [ "${#pass}" -ge 32 ] || { echo "the first line of the key file must be at least 32 characters (use: openssl rand -base64 48)" >&2; exit 2; }
  unset pass
  if [ -n "$(find "$key" -maxdepth 0 -perm /077 2>/dev/null || find "$key" -maxdepth 0 -perm +077 2>/dev/null)" ]; then
    echo "warning: $key is readable by group or others; chmod 600 it" >&2
  fi
elif [ "${WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT:-}" = "1" ]; then
  echo "WARNING: writing an UNENCRYPTED backup (WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT=1). It holds everyone's personal data." >&2
else
  echo "refusing: no WORKFORCE_PLANNING_MANAGEMENT_BACKUP_KEY_FILE. Backups are encrypted by default; see this script's header." >&2
  echo "(To accept an unencrypted backup, set WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT=1.)" >&2
  exit 2
fi

mkdir -p "$out"
stamp="$(date -u +%Y%m%dT%H%M%SZ)"
name="$(psql "$url" -Atc 'select current_database()')"
file="$out/wpm-${name}-${stamp}.dump"

tmp_file=""
tmp_hmac=""
tmp_sha=""
cleanup() {
  rm -f ${tmp_file:+"$tmp_file"} ${tmp_hmac:+"$tmp_hmac"} ${tmp_sha:+"$tmp_sha"}
}
trap cleanup EXIT

if [ -n "$key" ]; then
  file="$file.enc"
  tmp_file="$(mktemp "$out/.wpm-backup.XXXXXX")"
  tmp_hmac="$(mktemp "$out/.wpm-hmac.XXXXXX")"
  pg_dump --format=custom --no-owner --no-privileges "$url" \
    | openssl enc -aes-256-cbc -pbkdf2 -iter 600000 -salt -pass "file:$key" -out "$tmp_file"
  python3 - "$key" "$tmp_file" <<'PY' > "$tmp_hmac"
import hashlib, hmac, sys

key_path, enc_path = sys.argv[1], sys.argv[2]
with open(key_path, "rb") as kf:
    passphrase = kf.readline().rstrip(b"\r\n")
with open(enc_path, "rb") as ef:
    header = ef.read(16)
    if len(header) < 16 or header[:8] != b"Salted__":
        sys.exit("encrypted archive is missing the OpenSSL Salted__ header")
    salt = header[8:16]
    mac_key = hashlib.pbkdf2_hmac(
        "sha256", b"wpm-backup-mac:" + passphrase, salt, 600_000, dklen=32
    )
    mac = hmac.new(mac_key, header, hashlib.sha256)
    while True:
        chunk = ef.read(65536)
        if not chunk:
            break
        mac.update(chunk)
print(mac.hexdigest())
PY
  chmod 600 "$tmp_hmac" "$tmp_file"
  mv "$tmp_hmac" "$file.hmac"
  tmp_hmac=""
  mv "$tmp_file" "$file"
  tmp_file=""
else
  tmp_file="$(mktemp "$out/.wpm-backup.XXXXXX")"
  pg_dump --format=custom --no-owner --no-privileges --file "$tmp_file" "$url"
  chmod 600 "$tmp_file"
  mv "$tmp_file" "$file"
  tmp_file=""
fi
tmp_sha="$(mktemp "$out/.wpm-sha256.XXXXXX")"
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$out" && sha256sum "$(basename "$file")") > "$tmp_sha"
else
  (cd "$out" && shasum -a 256 "$(basename "$file")") > "$tmp_sha"
fi
chmod 600 "$tmp_sha"
mv "$tmp_sha" "$file.sha256"
tmp_sha=""

# Prune: only files this script names, and only older than the retention.
find "$out" -maxdepth 1 -type f \( -name 'wpm-*.dump' -o -name 'wpm-*.dump.sha256' -o -name 'wpm-*.dump.enc' -o -name 'wpm-*.dump.enc.sha256' -o -name 'wpm-*.dump.enc.hmac' \) \
  -mtime "+$keep" -print -delete | sed 's/^/pruned: /' >&2 || true

echo "$file"
