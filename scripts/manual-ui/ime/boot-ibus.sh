#!/usr/bin/env bash
set -euo pipefail

source /workspace/scripts/manual-ui/ime/lifecycle.sh
ime_lifecycle_init
exec 2>"$ime_lifecycle_dir/boot-ibus.stderr"
ime_lifecycle_event 'stage=boot-ibus start'
finish() {
  local status=$?
  if (( status != 0 )); then set +e; fi
  ime_lifecycle_event "stage=boot-ibus end exit=${status}"
  if (( status != 0 )); then ime_lifecycle_anomaly "stage=boot-ibus exit=${status}"; fi
  exit "$status"
}
trap finish EXIT

# ユーザーの入力ソースと分離した、container内だけの日本語IMEを起動する。
ime_prepare_mozc
ime_lifecycle_run ibus-write-cache ibus write-cache
ime_lifecycle_run gsettings-preload gsettings set org.freedesktop.ibus.general preload-engines "['mozc-jp']"
ime_lifecycle_run gsettings-global gsettings set org.freedesktop.ibus.general use-global-engine true
ime_lifecycle_run ibus-daemon ibus-daemon --replace --daemonize --xim
deadline=$((SECONDS + 30))
while ! ibus list-engine 2>>"$ime_lifecycle_dir/ibus-list.stderr" | grep mozc-jp >/dev/null; do
  if (( SECONDS >= deadline )); then
    ime_lifecycle_anomaly 'stage=ibus-engine-list timeout'
    echo 'Mozc did not become available on the private IBus session' >&2
    exit 1
  fi
  sleep 0.1
done
# preload済みエンジンを別プロセスで起動するとIBusの選択要求と競合する。
ime_lifecycle_event 'stage=ibus-engine-activation start'
while [[ "$(ibus engine 2>>"$ime_lifecycle_dir/ibus-current.stderr")" != mozc-jp ]]; do
  if (( SECONDS >= deadline )); then
    ime_lifecycle_anomaly 'stage=ibus-engine-activation timeout'
    echo 'Mozc engine activation did not complete' >&2
    exit 1
  fi
  sleep 0.1
done
ime_lifecycle_event 'stage=ibus-engine-activation end exit=0'
ime_lifecycle_run mozc-process ime_check_mozc
ime_lifecycle_run ibus-address ibus address > /artifacts/ibus-address.txt
ime_lifecycle_run ibus-engines ibus list-engine > /artifacts/ibus-engines.txt
ime_lifecycle_run driver /usr/bin/python3 "${KCU_IME_DRIVER:-/workspace/scripts/manual-ui/ime/probe.py}"
