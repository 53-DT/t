#!/usr/bin/env bash
# Installs an IPK on a TV in Developer Mode with LG's CLI and (optionally) runs the probe.
# Needs: npm install -g @webos-tools/cli, and the TV registered with `ares-setup-device`.
# Usage: scripts/install-tv.sh <device-name> <file.ipk> [--probe]
set -euo pipefail
device="${1:?usage: install-tv.sh <device-name> <file.ipk> [--probe]}"
ipk="${2:?usage: install-tv.sh <device-name> <file.ipk> [--probe]}"
id="com.netfiles.native"

ares-install -d "$device" "$ipk"
if [ "${3:-}" = "--probe" ]; then
  # Path of dev-mode apps on the TV; confirm with `ares-install -d <device> --list` if it differs.
  bin="/media/developer/apps/usr/palm/applications/$id/netfiles-native"
  ares-shell -d "$device" --run "NETFILES_PROBE_OUT=/tmp/netfiles-probe.txt $bin --probe > /dev/null 2>&1; cat /tmp/netfiles-probe.txt" | tee netfiles-probe-from-tv.txt
  echo "saved ./netfiles-probe-from-tv.txt"
else
  ares-launch -d "$device" "$id"
fi
