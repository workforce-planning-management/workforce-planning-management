#!/usr/bin/env bash
# WPM-T852. One loopback-only TLS server, a private CA and a password for this run.
set -euo pipefail
cd "$(dirname "$0")/../workforce-planning-management-service-with-rust"
umask 077
dir=$(mktemp -d)
server=
cleanup() {
  if [[ -n $server ]]; then
    kill "$server" 2>/dev/null || true
    wait "$server" || true
  fi
  rm -rf -- "$dir"
}
trap cleanup EXIT
trap 'exit 1' INT TERM

# Build before starting the server or overriding the trust store.
cargo test --locked --test redis_transport --no-run
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 \
  -subj /CN=WPM-test-CA -addext basicConstraints=critical,CA:TRUE \
  -keyout "$dir/ca.key" -out "$dir/ca.pem"
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj /CN=localhost \
  -keyout "$dir/server.key" -out "$dir/request"
printf '%s\n' 'subjectAltName=IP:127.0.0.1' 'extendedKeyUsage=serverAuth' > "$dir/extensions"
openssl x509 -req -days 1 -in "$dir/request" -CA "$dir/ca.pem" -CAkey "$dir/ca.key" \
  -CAcreateserial -extfile "$dir/extensions" -out "$dir/server.pem"

port=$(python3 -c 'import socket
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    print(s.getsockname()[1])')
password=$(openssl rand -hex 24)
cat > "$dir/redis.conf" <<CONF
bind 127.0.0.1
port 0
tls-port $port
tls-cert-file "$dir/server.pem"
tls-key-file "$dir/server.key"
tls-ca-cert-file "$dir/ca.pem"
tls-auth-clients no
requirepass $password
save ""
appendonly no
dir "$dir"
CONF
redis-server "$dir/redis.conf" &
server=$!
ping_fixture() {
  kill -0 "$server" && [[ $(REDISCLI_AUTH="$password" redis-cli --tls --cacert "$dir/ca.pem" -h 127.0.0.1 -p "$port" PING) == PONG ]]
}
for _ in {1..100}; do
  ping_fixture 2>/dev/null && break
  sleep 0.1
done
ping_fixture

export WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_TLS_URL="rediss://:$password@127.0.0.1:$port"
export WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_AUTH_URL="$WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_TLS_URL"
export WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_WRONG_PASSWORD_URL="rediss://:wrong@127.0.0.1:$port"
export WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_NO_PASSWORD_URL="rediss://127.0.0.1:$port"
unset SSL_CERT_DIR
# A fresh process per trust store. Refuse an empty selection if a test is renamed.
run_case() {
  SSL_CERT_FILE="$1" cargo test --locked --test redis_transport -- --ignored --exact "$2" | tee "$dir/result"
  grep -q 'test result: ok. 1 passed' "$dir/result"
}
run_case "$dir/ca.pem" redis_transport_accepts_trusted_and_requires_password
: > "$dir/empty.pem"
run_case "$dir/empty.pem" redis_transport_refuses_untrusted
ping_fixture
