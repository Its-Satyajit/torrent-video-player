#!/usr/bin/env bash
# tidy-target.sh — prune stale Cargo build units and incremental sessions.
#
# Cargo 1.100 keeps one directory per compilation unit under
# target/<profile>/build/<pkg>/<hash>/ and one session per unit under
# target/<profile>/incremental/. Every rebuild with a different flag, feature or
# env value creates a new one and nothing removes the old ones, so the cache
# grows without bound (this repo reached 65 GB in 8 days).
#
# What this keeps:
#   * the newest <--keep> units of every package (default 1), so the build you
#     just did is never invalidated;
#   * everything younger than <--days> (default 3);
#   * target/<profile>/deps-adjacent state, ui-screens baselines, dist/.
#
# Usage:
#   scripts/tidy-target.sh [--days N] [--keep N] [--dry-run] [--profiles dev,release]
#   scripts/tidy-target.sh --install     # daily systemd user timer
#   scripts/tidy-target.sh --uninstall
#
# Safe to run at any time; Cargo re-fingerprints whatever it needs.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="$ROOT/target"

DAYS=3
KEEP=1
DRY_RUN=0
PROFILES="debug,release"
ACTION="clean"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --days)      DAYS="${2:?--days needs a number}"; shift 2 ;;
    --keep)      KEEP="${2:?--keep needs a number}"; shift 2 ;;
    --profiles)  PROFILES="${2:?--profiles needs a list}"; shift 2 ;;
    --dry-run)   DRY_RUN=1; shift ;;
    --install)   ACTION="install"; shift ;;
    --uninstall) ACTION="uninstall"; shift ;;
    -h|--help)   sed -n '2,26p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "tidy-target: unknown option $1" >&2; exit 2 ;;
  esac
done

cutoff_epoch() { date -d "-${DAYS} days" +%s; }

human() {  # bytes -> "12.3 GB"
  awk -v b="$1" 'BEGIN { split("B KB MB GB TB", u); i=1;
    while (b >= 1024 && i < 5) { b /= 1024; i++ }
    printf (i == 1 ? "%.0f %s" : "%.1f %s"), b, u[i] }'
}

# prune_build <profile-dir>
#   Deletes unit dirs of every package that are older than DAYS, except the
#   newest KEEP units per package.
prune_build() {
  local build="$1" pkgdir pkg removed=0 bytes=0
  [[ -d "$build" ]] || return 0
  local cutoff; cutoff="$(cutoff_epoch)"

  for pkgdir in "$build"/*/; do
    [[ -d "$pkgdir" ]] || continue
    pkg="${pkgdir%/}"; pkg="$(basename "$pkg")"
    # Newest-first list of unit dirs with their mtime.
    local list; list="$(find "$pkgdir" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %p\n' 2>/dev/null | sort -rn || true)"
    [[ -n "$list" ]] || continue
    local idx=0
    while IFS=' ' read -r mtime path; do
      [[ -n "${path:-}" ]] || continue
      # mtime is like 1766... with fractional part; trim it.
      local secs="${mtime%%.*}"
      idx=$((idx + 1))
      if (( idx <= KEEP )); then continue; fi
      if (( secs >= cutoff )); then continue; fi

      local sz; sz="$(du -sk "$path" 2>/dev/null | awk '{print $1}')"; sz="${sz:-0}"
      if (( DRY_RUN )); then
        printf '  would prune %s (%s)\n' "${path#"$ROOT"/}" "$(human $((sz * 1024)))"
      else
        rm -rf -- "$path"
      fi
      removed=$((removed + 1)); bytes=$((bytes + sz * 1024))
    done <<< "$list"
  done
  PRUNED_UNITS=$removed
  PRUNED_BYTES=$((PRUNED_BYTES + bytes))
}

# prune_incremental <profile-dir>
prune_incremental() {
  local inc="$1" dir removed=0 bytes=0
  [[ -d "$inc" ]] || return 0
  while IFS= read -r -d '' dir; do
    local sz; sz="$(du -sk "$dir" 2>/dev/null | awk '{print $1}')"; sz="${sz:-0}"
    if (( DRY_RUN )); then
      printf '  would prune %s (%s)\n' "${dir#"$ROOT"/}" "$(human $((sz * 1024)))"
    else
      rm -rf -- "$dir"
    fi
    removed=$((removed + 1)); bytes=$((bytes + sz * 1024))
  done < <(find "$inc" -mindepth 1 -maxdepth 1 -type d -mtime +"$DAYS" -print0 2>/dev/null || true)
  PRUNED_SESSIONS=$removed
  PRUNED_BYTES=$((PRUNED_BYTES + bytes))
}

run_clean() {
  PRUNED_BYTES=0
  echo "tidy-target: root=$ROOT keep=$KEEP days=$DAYS dry_run=$DRY_RUN"
  IFS=',' read -r -a profs <<< "$PROFILES"
  for p in "${profs[@]}"; do
    echo "profile: $p"
    PRUNED_UNITS=0; PRUNED_SESSIONS=0
    prune_build "$TARGET/$p/build"
    prune_incremental "$TARGET/$p/incremental"
    echo "  -> $PRUNED_UNITS unit dirs, $PRUNED_SESSIONS incremental sessions"
  done
  if (( DRY_RUN )); then
    echo "dry run: would free $(human "$PRUNED_BYTES")"
  else
    echo "freed $(human "$PRUNED_BYTES")"
  fi
  du -sh "$TARGET" 2>/dev/null | sed 's/^/target/'
}

# --- systemd user timer -------------------------------------------------------

unit_dir() { echo "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"; }
service_name="torrent-video-player-tidy.service"
timer_name="torrent-video-player-tidy.timer"

install_timer() {
  local dir; dir="$(unit_dir)"
  mkdir -p "$dir"
  cat > "$dir/$service_name" <<EOF
[Unit]
Description=Prune stale Cargo build units for torrent-video-player

[Service]
Type=oneshot
ExecStart=/usr/bin/env bash "$ROOT/scripts/tidy-target.sh" --days $DAYS --keep $KEEP
Nice=10
IOSchedulingClass=idle
EOF
  cat > "$dir/$timer_name" <<EOF
[Unit]
Description=Daily Cargo cache prune for torrent-video-player

[Timer]
OnCalendar=daily
RandomizedDelaySec=30m
Persistent=true
Unit=$service_name

[Install]
WantedBy=timers.target
EOF
  if systemctl --user daemon-reload 2>/dev/null && systemctl --user enable --now "$timer_name" 2>/dev/null; then
    echo "installed: $timer_name (daily)"
    systemctl --user list-timers --no-pager "$timer_name" 2>/dev/null || true
  else
    echo "systemd user session unavailable. Units written to $dir; if you use cron instead:"
    echo "  0 3 * * * bash \"$ROOT/scripts/tidy-target.sh\" --days $DAYS --keep $KEEP"
  fi
}

uninstall_timer() {
  local dir; dir="$(unit_dir)"
  systemctl --user disable --now "$timer_name" 2>/dev/null || true
  rm -f "$dir/$service_name" "$dir/$timer_name"
  systemctl --user daemon-reload 2>/dev/null || true
  echo "removed $timer_name"
}

case "$ACTION" in
  install)   install_timer ;;
  uninstall) uninstall_timer ;;
  clean)     run_clean ;;
esac
