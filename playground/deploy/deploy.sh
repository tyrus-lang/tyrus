#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$SCRIPT_DIR")"
FRONTEND_DIR="$ROOT_DIR/frontend"
BACKEND_DIR="$ROOT_DIR/backend"
REMOTE_HOST="${DEPLOY_HOST:-playground.tyruslang.org}"
REMOTE_USER="${DEPLOY_USER:-deploy}"
REMOTE_DIR="/var/www/playground"

echo "=== Tyrus Playground Deploy ==="
echo ""

# Build backend. `npm ci` installs devDependencies too, because the build *is*
# a devDependency: `npm run build` is `tsc`. Installing with --omit=dev first
# (as this once did) deletes node_modules and leaves no compiler, so the very
# next line failed with "tsc: not found" and the deploy never completed.
# Production dependencies are installed separately on the server, below.
echo "[1/5] Building backend..."
cd "$BACKEND_DIR"
npm ci
npm run build
npm test
echo "  Backend built and tested."

# Build frontend — Vite content-hashes every filename under dist/assets/ on
# its own (JS chunks, CSS, bundled fonts, the oniguruma WASM binary), so
# nginx's long-lived immutable cache for /assets/ (playground/deploy/nginx.conf)
# never serves stale code after a deploy; no manual cache-busting step needed.
echo "[2/5] Building frontend..."
cd "$FRONTEND_DIR"
npm ci
npm run check
npm run build
mkdir -p /tmp/playground-deploy/frontend
cp -r "$FRONTEND_DIR"/dist /tmp/playground-deploy/frontend/
echo "  Frontend built and staged."

# Prepare backend dist
echo "[3/5] Preparing backend dist..."
mkdir -p /tmp/playground-deploy/backend
cp -r "$BACKEND_DIR"/dist /tmp/playground-deploy/backend/
cp "$BACKEND_DIR"/package.json /tmp/playground-deploy/backend/
cp "$BACKEND_DIR"/package-lock.json /tmp/playground-deploy/backend/ 2>/dev/null || true
echo "  Backend staged."

# Deploy via rsync
echo "[4/5] Deploying to $REMOTE_HOST..."
rsync -avz --delete \
  /tmp/playground-deploy/frontend/ \
  "$REMOTE_USER@$REMOTE_HOST:$REMOTE_DIR/frontend/"

rsync -avz --delete \
  /tmp/playground-deploy/backend/ \
  "$REMOTE_USER@$REMOTE_HOST:$REMOTE_DIR/backend/"

# Ship the nginx security headers alongside the site config. nginx.conf includes
# this snippet from every location block, so a missing file stops nginx from
# starting — install it before reloading, never after.
echo "[5/5] Installing nginx header snippet and restarting..."
scp "$SCRIPT_DIR/headers.conf" \
  "$REMOTE_USER@$REMOTE_HOST:/tmp/tyrus-playground-headers.conf"

ssh "$REMOTE_USER@$REMOTE_HOST" "
  set -euo pipefail
  sudo install -D -m 0644 /tmp/tyrus-playground-headers.conf \
    /etc/nginx/snippets/tyrus-playground-headers.conf
  rm -f /tmp/tyrus-playground-headers.conf

  cd $REMOTE_DIR/backend && npm ci --omit=dev
  NODE_ENV=production pm2 restart tyrus-playground --update-env \
    || NODE_ENV=production pm2 start dist/index.js --name tyrus-playground
  sudo nginx -t
  sudo systemctl reload nginx
"

# Smoke test: a deploy that leaves the site unreachable, or strips the security
# headers, should fail loudly here rather than be discovered by a visitor.
echo "Verifying deployment..."
health=$(curl -fsS "https://$REMOTE_HOST/api/health" || true)
case "$health" in
  *'"status":"ok"'*) echo "  API healthy." ;;
  *) echo "  ERROR: /api/health did not report ok (got: ${health:-no response})" >&2; exit 1 ;;
esac

if curl -fsSI "https://$REMOTE_HOST/" | grep -qi "^content-security-policy:"; then
  echo "  Security headers present on the document."
else
  echo "  ERROR: the main document is being served without a Content-Security-Policy." >&2
  exit 1
fi

# Cleanup
rm -rf /tmp/playground-deploy

echo ""
echo "=== Deploy complete ==="
echo "Frontend: https://playground.tyruslang.org"
echo "Backend:  https://playground.tyruslang.org/api/"
