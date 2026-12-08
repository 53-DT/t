#!/usr/bin/env bash
# Installs an IPK on a TV in Developer Mode with LG's CLI.
# Needs: npm install -g @webos-tools/cli, and the TV registered with `ares-setup-device`.
# Usage: scripts/install-tv.sh <device-name> <file.ipk> [--probe | --run]
#   (none)   install and launch the app (ares-launch)
#   --run    install, launch, wait 15 s, then fetch the Stage 2 log to ./netfiles-stage2-from-tv.log
#   --probe  install and run the Stage 1 probe (--probe) through ares-shell
# Use the SOFT-FLOAT ipk (…_softfp.ipk) on the LG 43UM7600PTA.
set -euo pipefail
device="${1:?usage: install-tv.sh <device-name> <file.ipk> [--probe|--run]}"
ipk="${2:?usage: install-tv.sh <device-name> <file.ipk> [--probe|--run]}"
id="com.netfiles.native"
bin="/media/developer/apps/usr/palm/applications/$id/netfiles-native"

ares-install -d "$device" "$ipk"
case "${3:-}" in
  --probe)
    ares-shell -d "$device" --run "NETFILES_PROBE_OUT=/tmp/netfiles-probe.txt $bin --probe > /dev/null 2>&1; cat /tmp/netfiles-probe.txt" | tee netfiles-probe-from-tv.txt
    echo "saved ./netfiles-probe-from-tv.txt"
    ;;
  --run)
    ares-launch -d "$device" "$id"
    sleep 15
    ares-shell -d "$device" --run "cat /media/developer/netfiles-stage2.log" | tee netfiles-stage2-from-tv.log
    echo "saved ./netfiles-stage2-from-tv.log (look for: window + GLES2 context created, entering render loop)"
    ;;
  *)
    ares-launch -d "$device" "$id"
    ;;
esac
