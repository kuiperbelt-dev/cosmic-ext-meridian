#!/bin/bash
# Takes the pictures in docs/screenshots: the debug build on its simulated displays and meter
# (--demo), in a headless vdesk desktop of its own. It never reaches a monitor, a gamma table or a
# colorimeter, and uses its own home, runtime and temporary folders.
#
#   cargo build -p meridian
#   tools/screenshots.sh [OUT_DIR [BINARY]]
#
# Needs vdesk, grim, swaymsg, ImageMagick and ArgyllCMS.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:-$here/../docs/screenshots}")
bin=$(realpath -m "${2:-$here/../target/debug/meridian}")
for tool in vdesk grim swaymsg magick colprof; do
  command -v "$tool" > /dev/null || { echo "screenshots: $tool is not installed" >&2; exit 2; }
done
[ -x "$bin" ] || { echo "screenshots: no $bin" >&2; exit 2; }
mkdir -p "$out"

export VDESK_NAME=${VDESK_NAME:-meridian-shots-$$}
work=$(mktemp -d "${TMPDIR:-/tmp}/meridian-shots.XXXXXX")
app=
stop_app() {
  [ -z "$app" ] || { kill "$app" 2> /dev/null || true; wait "$app" 2> /dev/null || true; }
  app=
}
cleanup() {
  stop_app
  vdesk stop > /dev/null 2>&1 || true
  rm -rf "${work:?}"
}
trap cleanup EXIT
mkdir -p "$work"/{home,run,config,data,state,cache,tmp}
chmod 700 "$work/run"

vdesk start 700x1240 > /dev/null
wayland=$(vdesk sh sh -c 'echo $XDG_RUNTIME_DIR/$WAYLAND_DISPLAY')
bus=$(vdesk sh sh -c 'echo $DBUS_SESSION_BUS_ADDRESS')

# start SCRIPT [VAR=VALUE]...: the app, pressing the buttons SCRIPT names.
start() {
  local script=$1
  shift
  env -i HOME="$work/home" PATH=/usr/bin:/bin LANG=en_US.UTF-8 TMPDIR="$work/tmp" \
    XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_STATE_HOME="$work/state" \
    XDG_CACHE_HOME="$work/cache" XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$wayland" \
    DBUS_SESSION_BUS_ADDRESS="$bus" DBUS_SYSTEM_BUS_ADDRESS="unix:path=$work/none" \
    MERIDIAN_DEMO_METER="Datacolor Spyder5" MERIDIAN_SCRIPT="$script" "$@" \
    "$bin" --demo >> "$work/app.log" 2>&1 < /dev/null &
  app=$!
}

# Waits until the window is drawn and has stayed the same for a few seconds.
settle() {
  local last= now same=0
  sleep 3
  for _ in $(seq 90); do
    vdesk sh grim -t ppm - > "$work/frame.ppm"
    now=$(sha256sum < "$work/frame.ppm")
    # A screen of one color is the bare desktop, before the window is drawn.
    if [ "$(magick "$work/frame.ppm" -format %k info:)" -gt 1 ] && [ "$now" = "$last" ]; then same=$((same + 1)); else same=0; fi
    [ "$same" -lt 2 ] || return 0
    kill -0 "$app" 2> /dev/null || break
    last=$now
    sleep 2
  done
  echo "screenshots: the window did not settle" >&2
  cat "$work/app.log" >&2
  exit 1
}

size() { vdesk sh swaymsg output HEADLESS-1 resolution "$1" > /dev/null; }

# shot FILE SIZE SCRIPT
shot() {
  size "$2"
  start "$3"
  settle
  vdesk shot "$out/$1"
  stop_app
}

run="calibrate start place place"
shot home.png 700x1262 "$run keep name:Day save"
shot meter.png 700x540 "calibrate start"
shot review.png 700x1342 "$run"

# The expert details are below the main page: a tall window, cut to that part.
size 700x2300
start "$run keep name:Day save expert"
settle
vdesk shot "$work/expert.png"
stop_app
magick "$work/expert.png" -crop 700x955+0+1120 +repage "$out/expert.png"

# Matching by eye covers both displays: the wide one below the standard one.
vdesk sh swaymsg create_output > /dev/null
vdesk sh swaymsg 'output * bg #000000 solid_color' > /dev/null
vdesk sh swaymsg output HEADLESS-1 resolution 1536x672 position 0 672 > /dev/null
vdesk sh swaymsg output HEADLESS-2 resolution 1344x576 position 96 0 > /dev/null
start "eye second picture" MERIDIAN_DEMO_STACKED=1 MERIDIAN_DEMO_OUTPUTS="SIM-1=HEADLESS-1 SIM-2=HEADLESS-2"
# The debug build takes a while to scale the photo to both displays.
sleep 12
settle
vdesk shot "$work/by-eye.png"
stop_app
magick "$work/by-eye.png" -resize 1000x -quality 90 "$out/by-eye.jpg"

echo "wrote $out"
