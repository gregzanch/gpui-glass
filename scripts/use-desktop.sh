# shellcheck shell=bash
# Open windows on this Linux machine's own screen from an SSH session.
# Source it, in bash or zsh, so that the variables stay in your shell:
#
#   source scripts/use-desktop.sh
#   cargo run --release --example morph_lab
#
# You have to be logged in to the desktop on the machine as the same user.
# The windows appear on its monitor, not on the computer you connect from.

_use_desktop() {
  local runtime session name value socket
  runtime="/run/user/$(id -u)"
  if [ ! -d "$runtime" ]; then
    echo "use-desktop: no $runtime; log in on the machine itself first" >&2
    return 1
  fi

  export XDG_RUNTIME_DIR="$runtime"
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$runtime/bus"
  # what SSH set for X11 forwarding would send windows the other way
  unset DISPLAY WAYLAND_DISPLAY XAUTHORITY

  # the desktop tells systemd where it is
  session=$(systemctl --user show-environment 2>/dev/null)
  while IFS='=' read -r name value; do
    case $name in
      DISPLAY) export DISPLAY="$value" ;;
      WAYLAND_DISPLAY) export WAYLAND_DISPLAY="$value" ;;
      XAUTHORITY) export XAUTHORITY="$value" ;;
    esac
  done <<<"$session"

  # that outlives a desktop that was logged out, so look for the sockets
  if [ -n "${WAYLAND_DISPLAY:-}" ] && [ ! -S "$runtime/$WAYLAND_DISPLAY" ]; then
    unset WAYLAND_DISPLAY
  fi
  if [ -n "${DISPLAY:-}" ]; then
    socket=${DISPLAY#*:}
    [ -S "/tmp/.X11-unix/X${socket%%.*}" ] || unset DISPLAY XAUTHORITY
  fi

  # a desktop that tells systemd nothing
  if [ -z "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ]; then
    socket=$(find "$runtime" -maxdepth 1 -type s -name 'wayland-*' 2>/dev/null | sort | head -n 1)
    if [ -n "$socket" ]; then
      export WAYLAND_DISPLAY="${socket##*/}"
    elif [ -S /tmp/.X11-unix/X0 ]; then
      export DISPLAY=:0
      if [ -f "$runtime/gdm/Xauthority" ]; then
        export XAUTHORITY="$runtime/gdm/Xauthority"
      fi
    else
      echo "use-desktop: no desktop found; log in on the machine itself first" >&2
      return 1
    fi
  fi

  if [ -n "${WAYLAND_DISPLAY:-}" ]; then
    echo "Windows open on this machine's screen (Wayland, $WAYLAND_DISPLAY)."
  else
    echo "Windows open on this machine's screen (X11, $DISPLAY)."
  fi
}

# run instead of sourced, all of this would be gone when it ends
if [ -n "${BASH_VERSION:-}" ] && [ "${BASH_SOURCE[0]}" = "$0" ]; then
  echo "Source this file instead of running it: source $0" >&2
  exit 1
fi

_use_desktop
_use_desktop_status=$?
unset -f _use_desktop
if [ "$_use_desktop_status" -ne 0 ]; then
  unset _use_desktop_status
  return 1
fi
unset _use_desktop_status
