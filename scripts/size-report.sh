#!/bin/bash
# Prints a Markdown table of the device files' sizes in HEAD_DIST, against BASE_DIST when it has
# them: two dist/ folders as scripts/bundle.sh leaves them.
# Usage: scripts/size-report.sh BASE_DIST HEAD_DIST
set -euo pipefail
base=$1
head=$2
files=(device/open-cgs2/panel device/open-cgs2/sensord device/open-cgs2/voice device/open-cgs2/adbd-auth.so bundle.tar)

size() { [ -f "$1" ] && wc -c < "$1" | tr -d ' ' || true; }
kib() { awk -v b="$1" 'BEGIN { printf "%.1f KiB", b / 1024 }'; }

# "🔺 +12.3 KiB (+1.2%)", in bytes under a KiB, or "0".
change() {
  awk -v d="$1" -v o="$2" 'BEGIN {
    if (d == 0) { print "0"; exit }
    a = d < 0 ? -d : d
    amount = a < 1024 ? sprintf("%+d B", d) : sprintf("%+.1f KiB", d / 1024)
    printf "%s %s (%+.1f%%)", (d > 0 ? "🔺" : "🔻"), amount, 100 * d / o
  }'
}

echo "### Binary size"
echo
echo "| File | Base | This change | Δ |"
echo "|---|---:|---:|---:|"
total_old=0
total_new=0
compared=0
for f in "${files[@]}"; do
  new=$(size "$head/$f")
  old=$(size "$base/$f")
  [ -n "$new" ] || continue
  if [ -z "$old" ]; then
    echo "| \`${f##*/}\` | — | $(kib "$new") | new |"
    continue
  fi
  echo "| \`${f##*/}\` | $(kib "$old") | $(kib "$new") | **$(change $((new - old)) "$old")** |"
  if [ "$f" != bundle.tar ]; then
    total_old=$((total_old + old))
    total_new=$((total_new + new))
    compared=1
  fi
done
if [ "$compared" = 1 ]; then
  echo "| **Programs** | $(kib "$total_old") | $(kib "$total_new") | **$(change $((total_new - total_old)) "$total_old")** |"
else
  echo
  echo "No base build to compare with."
fi
echo
echo "Static aarch64 musl release builds, as \`scripts/bundle.sh\` makes them for the device."
