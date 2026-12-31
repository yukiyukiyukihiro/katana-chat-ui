#!/usr/bin/env bash

ime_lifecycle_init() {
  ime_lifecycle_dir=${IME_LIFECYCLE_DIR:-/artifacts/ime-lifecycle}
  mkdir -p "$ime_lifecycle_dir"
  touch "$ime_lifecycle_dir/events.log" "$ime_lifecycle_dir/first-anomaly.log"
}

ime_lifecycle_event() {
  printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$1" >> "$ime_lifecycle_dir/events.log"
}

ime_lifecycle_anomaly() {
  if [[ ! -s "$ime_lifecycle_dir/first-anomaly.log" ]]; then
    printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$1" > "$ime_lifecycle_dir/first-anomaly.log"
  fi
}

ime_lifecycle_run() {
  local label=$1
  shift
  local stderr_file="$ime_lifecycle_dir/${label}.stderr"
  ime_lifecycle_event "stage=${label} start"
  if "$@" 2>"$stderr_file"; then
    ime_lifecycle_event "stage=${label} end exit=0"
    return 0
  else
    local status=$?
  fi
  ime_lifecycle_event "stage=${label} end exit=${status}"
  ime_lifecycle_anomaly "stage=${label} exit=${status}"
  return "$status"
}

ime_lifecycle_child_start() {
  ime_lifecycle_event "child=$1 pid=$2 start"
}

ime_lifecycle_child_end() {
  ime_lifecycle_event "child=$1 pid=$2 end exit=$3"
}

ime_wm_ready() {
  local root id child
  kill -0 "$1" 2>/dev/null || return 1
  root=$(xprop -root _NET_SUPPORTING_WM_CHECK) || return 1
  id=${root##* }
  [[ "$root" == "_NET_SUPPORTING_WM_CHECK(WINDOW): window id # $id" ]] || return 1
  [[ "$id" =~ ^0x[[:xdigit:]]+$ && ! "$id" =~ ^0x0+$ ]] || return 1
  # ルート側のIDはOpenbox終了後も残り得るため、参照先の自己参照も確認する。
  child=$(xprop -id "$id" _NET_SUPPORTING_WM_CHECK) || return 1
  [[ "$root" == "$child" ]] && kill -0 "$1" 2>/dev/null
}

ime_prepare_mozc() {
  local directory="$HOME/.config/mozc"
  ime_lifecycle_run mozc-directory mkdir -p "$directory" || return $?
  ime_lifecycle_run mozc-write tee "$directory/ibus_config.textproto" >/dev/null <<'CONFIG' || return $?
engines {
  name: "mozc-jp"
  longname: "Mozc"
  layout: "us"
  rank: 80
}
active_on_launch: True
CONFIG
  ime_lifecycle_run mozc-save cp "$directory/ibus_config.textproto" /artifacts/ibus_config.textproto
}

ime_check_mozc() {
  local executable
  local -a engines=()
  for executable in /proc/[0-9]*/exe; do
    if [[ "$executable" -ef /usr/lib/ibus-mozc/ibus-engine-mozc ]]; then
      engines+=("$executable")
    fi
  done
  ime_lifecycle_event "engine=mozc-jp processes=${#engines[@]}"
  [[ ${#engines[@]} == 1 ]]
}
