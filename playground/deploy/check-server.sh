#!/usr/bin/env bash
# Check a server can host the playground, before the first deploy.
#
# Run this on the target machine. Every check either passes or prints what to
# do about it. The sandbox requirements are the ones worth checking in advance:
# the backend refuses to start without a working jail, so an unprepared server
# fails the deploy rather than serving without isolation — this turns that into
# a clear answer beforehand instead of a failed deploy.

set -uo pipefail

PASS=0
FAIL=0
GREEN='\033[0;32m'; RED='\033[0;31m'; YELLOW='\033[0;33m'; NC='\033[0m'

ok()   { echo -e "  ${GREEN}ok${NC}      $1"; PASS=$((PASS + 1)); }
bad()  { echo -e "  ${RED}MISSING${NC} $1"; [ -n "${2:-}" ] && echo -e "          ${YELLOW}$2${NC}"; FAIL=$((FAIL + 1)); }
note() { echo -e "          ${YELLOW}$1${NC}"; }

echo "=== Kernel: unprivileged user namespaces ==="
# nsjail builds its jail out of user namespaces. Without them it cannot start,
# however correctly it is installed.

virt="$(systemd-detect-virt 2>/dev/null || echo unknown)"
case "$virt" in
  openvz|lxc|lxc-libvirt|docker|podman)
    bad "virtualisation is '$virt'" \
        "Container-based VPS usually cannot create user namespaces. A KVM instance can."
    ;;
  *) ok "virtualisation is '$virt'" ;;
esac

max_userns="$(cat /proc/sys/user/max_user_namespaces 2>/dev/null || echo 0)"
if [ "${max_userns:-0}" -gt 0 ]; then
  ok "user.max_user_namespaces = $max_userns"
else
  bad "user namespaces are disabled (user.max_user_namespaces = ${max_userns:-unset})" \
      "sudo sysctl -w user.max_user_namespaces=15000  (persist in /etc/sysctl.d/)"
fi

if clone="$(sysctl -n kernel.unprivileged_userns_clone 2>/dev/null)"; then
  if [ "$clone" = "1" ]; then
    ok "kernel.unprivileged_userns_clone = 1"
  else
    bad "kernel.unprivileged_userns_clone = $clone" \
        "sudo sysctl -w kernel.unprivileged_userns_clone=1  (persist in /etc/sysctl.d/)"
  fi
else
  ok "kernel.unprivileged_userns_clone not present (allowed by default)"
fi

# Ubuntu 23.10+ ships this at 1, which blocks unprivileged user namespaces via
# AppArmor even when the sysctls above look permissive. Ubuntu 24.04 LTS — the
# usual VPS image — is affected.
if aa="$(sysctl -n kernel.apparmor_restrict_unprivileged_userns 2>/dev/null)"; then
  if [ "$aa" = "0" ]; then
    ok "kernel.apparmor_restrict_unprivileged_userns = 0"
  else
    bad "AppArmor is restricting unprivileged user namespaces (= $aa)" \
        "sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
          persist with:
            echo 'kernel.apparmor_restrict_unprivileged_userns=0' | sudo tee /etc/sysctl.d/60-nsjail.conf
          This is the default on Ubuntu 23.10+ and nsjail cannot start with it on."
  fi
else
  ok "no AppArmor userns restriction on this kernel"
fi

echo
echo "=== cgroup v2 ==="
if [ "$(stat -fc %T /sys/fs/cgroup 2>/dev/null)" = "cgroup2fs" ]; then
  ok "unified cgroup v2 at /sys/fs/cgroup"
else
  bad "/sys/fs/cgroup is not cgroup2fs" \
      "nsjail is configured with --detect_cgroupv2; a v1-only host needs the v1 flags instead."
fi

echo
echo "=== Binaries ==="
for entry in "nsjail:https://github.com/google/nsjail — see playground/README.md" \
             "node:apt install nodejs (or NodeSource); the unit expects /usr/bin/node" \
             "nginx:apt install nginx" \
             "mongod:apt install mongodb-org (or point MONGO_URI elsewhere)"; do
  bin="${entry%%:*}"; hint="${entry#*:}"
  if path="$(command -v "$bin" 2>/dev/null)"; then ok "$bin at $path"; else bad "$bin not found" "$hint"; fi
done

if [ -x /usr/bin/node ]; then
  ok "/usr/bin/node exists (matches ExecStart in the unit)"
elif command -v node >/dev/null 2>&1; then
  bad "node is not at /usr/bin/node" \
      "It is at $(command -v node). Either symlink it or change ExecStart in tyrus-playground.service."
fi

echo
echo "=== The Tyrus compiler ==="
tyrus_bin="${TYRUS_BIN:-tyrus}"
if path="$(command -v "$tyrus_bin" 2>/dev/null)"; then
  ok "compiler at $path"
  for tool in llc-17 wasm-ld-17; do
    if command -v "$tool" >/dev/null 2>&1; then ok "$tool"; else bad "$tool not found" "sudo apt install llvm-17 lld-17"; fi
  done
else
  bad "compiler '$tyrus_bin' not found" "Install it and set TYRUS_BIN in the backend .env."
fi

echo
echo "=== nginx prerequisites ==="
if grep -rqs "limit_req_zone.*zone=api" /etc/nginx/nginx.conf /etc/nginx/conf.d/ 2>/dev/null; then
  ok "limit_req_zone 'api' is defined"
else
  bad "limit_req_zone 'api' is not defined" \
      "Add to the http {} block of /etc/nginx/nginx.conf:
            limit_req_zone \$binary_remote_addr zone=api:10m rate=10r/m;
          nginx will not start without it."
fi

echo
echo "=== Does a jail actually start? ==="
# The decisive check: everything above can look right and the jail still fail.
if command -v nsjail >/dev/null 2>&1; then
  probe_dir="$(mktemp -d)"
  cgroup_mount="${NSJAIL_CGROUP_MOUNT:-}"
  args=(-Mo --chroot / --user 65534 --group 65534 --detect_cgroupv2 --time_limit 10
        -B "$probe_dir" --cwd "$probe_dir")
  [ -n "$cgroup_mount" ] && args+=(--cgroupv2_mount "$cgroup_mount")

  out="$(nsjail "${args[@]}" -- /bin/sh -c \
        'id -u; touch /etc/probe 2>/dev/null && echo ESCAPED || echo CONTAINED' 2>&1)"
  rm -rf "$probe_dir"

  if grep -q CONTAINED <<< "$out" && grep -qx '\s*65534\s*' <<< "$out"; then
    ok "a jail starts, drops to uid 65534 and contains writes"
  else
    detail="$(grep -E '\[E\]|\[F\]' <<< "$out" | head -1)"
    bad "the jail did not start or did not contain" \
        "${detail:-$out}
          If this mentions cgroups, the service needs Delegate=yes and
          NSJAIL_CGROUP_MOUNT — see 'Cgroup delegation' in playground/README.md.
          Note this check runs as $(id -un); the service runs as 'deploy'."
  fi
else
  note "skipped — nsjail is not installed yet"
fi

echo
echo "=== Result ==="
echo -e "  ${GREEN}ok${NC}: $PASS   ${RED}missing${NC}: $FAIL"
[ "$FAIL" -eq 0 ] && echo -e "\n${GREEN}Server is ready for deploy.${NC}" && exit 0
echo -e "\n${RED}Fix the items above before deploying.${NC}"
exit 1
