#!/bin/sh
# Run this ON THE TV (e.g. `ares-shell -d <device>` or SSH in Developer Mode):
#   sh probe-tv.sh > /tmp/tv-probe.txt 2>&1
# It needs nothing but the TV's own busybox-style tools and tells us what stage 2 may rely on.
# It only reads system files (and briefly touches+removes a temp file to test writability). Attach the output to the next stage.

echo "== identity =="; id 2>&1; uname -a 2>&1
echo; echo "== release files =="
for f in /etc/os-release /etc/starfish-release /etc/lsb-release /var/run/nyx/os_info.json /var/run/nyx/device_info.json; do
  if [ -r "$f" ]; then echo "--- $f ---"; cat "$f"; echo; fi
done
echo "== cpu / memory =="
grep -E '^(Processor|model name|CPU architecture|CPU implementer|CPU part|Features|Hardware|Revision)' /proc/cpuinfo 2>/dev/null | sort -u
grep -c '^processor' /proc/cpuinfo 2>/dev/null
grep -E '^(MemTotal|MemFree|MemAvailable)' /proc/meminfo 2>/dev/null
echo; echo "== dynamic loader (hard-float TVs have ld-linux-armhf.so.3, soft/softfp have ld-linux.so.3) =="
ls -l /lib/ld-linux* /lib/ld-* /lib/libc.so.6 /lib/libc-* /usr/lib/libc.so.6 2>&1
echo; echo "== ELF machine + flags of /bin/busybox and libc (od needed) =="
for f in /bin/busybox /lib/libc.so.6; do
  if [ -r "$f" ] && command -v od >/dev/null 2>&1; then
    echo "$f e_machine(le16 @18): $(od -An -tx1 -j18 -N2 "$f")   e_flags(le32 @36): $(od -An -tx1 -j36 -N4 "$f")"
  fi
done
echo "(e_machine 28 00 = ARM; flags byte 3 = 05 means EABI5; flags 0x400 bit = hard-float, 0x200 = soft-float)"
echo; echo "== libraries of interest =="
for d in /lib /usr/lib /usr/local/lib /usr/lib/gstreamer-1.0 /usr/lib/gstreamer-0.10; do
  [ -d "$d" ] && ls "$d" 2>/dev/null | grep -i -E 'sdl|egl|gles|wayland|luna|ndl|starfish|gst|media|hal|freetype|harfbuzz|fontconfig|ssl|crypto|pbnjson|nyx|vdec|adec' | sed "s|^|$d/|"
done
echo; echo "== fonts =="
for d in /usr/share/fonts /usr/lib/fonts /usr/palm/fonts /mnt/lg/res/lglib/fonts; do
  [ -d "$d" ] && find "$d" \( -name '*.ttf' -o -name '*.otf' -o -name '*.ttc' -o -name '*.woff*' \) 2>/dev/null
done | head -200
echo; echo "== webOS paths =="
for p in /usr/palm/applications /media/developer /media/developer/apps /var/luna /mnt/lg /dev/dri /dev/fb0 /run/user /usr/share/fonts; do
  if [ -e "$p" ]; then echo "exists  $p"; else echo "absent  $p"; fi
done
echo; echo "== writable? =="
for d in /media/developer /var/palm /tmp /var/tmp; do
  if touch "$d/.nf-probe.$$" 2>/dev/null; then echo "WRITABLE     $d"; rm -f "$d/.nf-probe.$$"; else echo "not writable $d"; fi
done
df -h /media/developer /tmp 2>&1
echo; echo "== device nodes =="
ls /dev 2>/dev/null | grep -i -E 'dri|fb|video|vdec|vpu|gpu|mali|kgsl|galcore|ion|tee|snd|input'
echo; echo "== luna tools =="
command -v luna-send luna-send-pub 2>&1
echo; echo "== environment =="
env | grep -E '^(HOME|PATH|LD_LIBRARY_PATH|XDG_RUNTIME_DIR|WAYLAND_DISPLAY|SDL_|EGL_)' 2>/dev/null
echo; echo "== end =="
