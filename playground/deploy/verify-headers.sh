#!/usr/bin/env bash
# Serve the real nginx.conf locally and assert that every route answers with the
# full set of security headers.
#
# This exists because the failure it catches is invisible in the config file.
# nginx's `add_header` does not accumulate across levels: a `location` that sets
# any header of its own discards every header inherited from the enclosing
# `server` block. With the headers declared only at server level, `GET /` — the
# one HTML document, where the policy actually matters — was answered with
# nothing but `Cache-Control`. The config looked correct; only a served response
# showed otherwise.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PORT="${PORT:-8097}"
WORK="$(mktemp -d)"
trap 'nginx -c "$WORK/nginx.conf" -s quit 2>/dev/null || true; rm -rf "$WORK"' EXIT

REQUIRED_HEADERS=(
    "content-security-policy"
    "strict-transport-security"
    "x-content-type-options"
    "x-frame-options"
    "referrer-policy"
)

mkdir -p "$WORK"/{www/assets,logs,snippets}
cp "$SCRIPT_DIR/headers.conf" "$WORK/snippets/headers.conf"
printf '<!DOCTYPE html><html><body>playground</body></html>\n' > "$WORK/www/index.html"
printf 'body{}\n' > "$WORK/www/assets/app-deadbeef.css"
printf '{}\n' > "$WORK/www/theme.json"
printf 'x\n' > "$WORK/www/logo.png"

# Take the shipped config and adapt only what cannot run locally: TLS, the
# listen port, the document root, the rate-limit zone and the upstream. The
# location blocks and their header handling — the thing under test — are used
# exactly as deployed.
python3 - "$SCRIPT_DIR/nginx.conf" "$WORK" "$PORT" <<'PY'
import re, sys
source, work, port = sys.argv[1], sys.argv[2], sys.argv[3]
config = open(source).read()
# Keep only the TLS server block; the port-80 block is just a redirect.
config = config[config.rindex("server {", 0, config.index("listen 443")) :]
config = re.sub(r'listen 443[^;]*;', f'listen {port};', config)
config = re.sub(r'\n\s*ssl_certificate\w*[^;]*;', '', config)
config = config.replace("root /var/www/playground/frontend/dist;", f"root {work}/www;")
config = config.replace(
    "/etc/nginx/snippets/tyrus-playground-headers.conf", f"{work}/snippets/headers.conf"
)
config = re.sub(r'\n\s*limit_req zone=api[^;]*;', '', config)
config = re.sub(r'\n\s*proxy_pass[^;]*;', '\n        return 204;', config)
config = re.sub(r'\n\s*proxy_set_header[^;]*;', '', config)
open(f"{work}/site.conf", "w").write(config)

open(f"{work}/nginx.conf", "w").write(f"""
worker_processes 1;
error_log {work}/logs/error.log;
pid {work}/logs/nginx.pid;
events {{ worker_connections 16; }}
http {{
  access_log off;
  client_body_temp_path {work}/tmp1;
  proxy_temp_path {work}/tmp2;
  fastcgi_temp_path {work}/tmp3;
  uwsgi_temp_path {work}/tmp4;
  scgi_temp_path {work}/tmp5;
  include {work}/site.conf;
}}
""")
PY

nginx -c "$WORK/nginx.conf" -t
nginx -c "$WORK/nginx.conf"

# Give the worker a moment to bind before the first request.
for _ in $(seq 1 20); do
    curl -sf -o /dev/null "http://127.0.0.1:$PORT/" && break
    sleep 0.2
done

FAILURES=0
for path in "/" "/index.html" "/assets/app-deadbeef.css" "/theme.json" "/logo.png" "/api/health"; do
    response="$(curl -sI "http://127.0.0.1:$PORT$path")"
    missing=()
    for header in "${REQUIRED_HEADERS[@]}"; do
        grep -qi "^$header:" <<< "$response" || missing+=("$header")
    done

    if [ ${#missing[@]} -eq 0 ]; then
        echo "  ok      $path"
    else
        echo "  MISSING $path — ${missing[*]}"
        FAILURES=$((FAILURES + 1))
    fi
done

if [ "$FAILURES" -gt 0 ]; then
    echo ""
    echo "$FAILURES route(s) answered without the full header set."
    echo "A location that sets its own header must re-include headers.conf."
    exit 1
fi

echo ""
echo "Every route carries the security headers."
