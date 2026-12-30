#!/bin/sh
# Brings open-cgs2 up to date from a GitHub release, run by the supervisor every CHECK_EVERY seconds
# (and on demand while /run/open-cgs2/update-now exists). The source is "OWNER/REPO TAG", from
# /userdata/open-cgs2/update-from, else from UPDATE_FROM in the installed files (CI writes the
# release it built them for); "off" in the first turns updates off. The release holds
# open-cgs2-device.tar, its .sha256 and version.txt, uploaded in that order.
#
# A new version is unpacked next to the running one, the stock screen is unpacked into it from the
# stock app on the device (stockui), and the two swap places; the services restart and the
# supervisor has to call the system healthy again (bootcount 0) within HEALTHY_WITHIN seconds, or
# the old version comes back and the new one is not tried again. A reboot before then rolls back in
# boot.sh. What the screen shows of it is in /run/open-cgs2/update.json.
. /etc/profile

STATE=/userdata/open-cgs2
OPT=/opt/open-cgs2
NEW=$OPT.new
PREV=$OPT.prev
WORK=$STATE/update
STATUS=/run/open-cgs2/update.json
HEALTHY_WITHIN=300
LOCK=/run/open-cgs2/update.pid

mkdir -p /run/open-cgs2 $WORK
if [ -f $LOCK ] && kill -0 "$(cat $LOCK)" 2>/dev/null; then
  exit 0
fi
echo $$ > $LOCK
trap 'rm -f $LOCK' EXIT

log() { echo "$(date '+%F %T') update: $*" >> $STATE/supervisor.log; }

# {"state": …, "version": …, "from": …, "progress": 0-100, "at": seconds since 1970}; the screen
# shows the states and the progress: the download is the first 80, the install the rest.
status() {
  printf '{"state":"%s","version":"%s","from":"%s","progress":%s,"at":%s}\n' "$1" "$2" "$3" "${4:-0}" "$(date +%s)" > $STATUS.tmp
  mv $STATUS.tmp $STATUS
}

clean() { rm -rf "${WORK:?}" && mkdir -p $WORK; }

fail() {
  log "$1"
  status failed "$latest" "$current"
  rm -rf $NEW
  clean
  exit 1
}

from=$(cat $STATE/update-from 2>/dev/null || cat $OPT/UPDATE_FROM 2>/dev/null)
[ -n "$from" ] && [ "$from" != off ] || exit 0
repo=${from% *}
tag=${from#* }
base=https://github.com/$repo/releases/download/$tag

current=$(cat $OPT/VERSION 2>/dev/null)
latest=$(curl -fsSL --max-time 30 $base/version.txt 2>/dev/null | head -n 1 | tr -cd 'A-Za-z0-9._+-')
[ -n "$latest" ] || exit 0
[ "$latest" != "$current" ] || exit 0
if grep -qx "$latest" $STATE/update-bad 2>/dev/null; then
  exit 0
fi
# Not while an alarm rings: the screen that rings it restarts.
if [ -s /run/open-cgs2/busy ]; then
  exit 0
fi

log "$current -> $latest from $from"
status downloading "$latest" "$current" 0
clean
rm -rf $NEW
size=$(curl -fsSIL --max-time 30 $base/open-cgs2-device.tar | tr -d '\r' | sed -n 's/^[Cc]ontent-[Ll]ength: *//p' | tail -n 1)
curl -fsSL --max-time 600 -o $WORK/device.tar $base/open-cgs2-device.tar &
pid=$!
while kill -0 $pid 2>/dev/null; do
  if [ -n "$size" ] && [ "$size" -gt 0 ]; then
    got=$(wc -c < $WORK/device.tar 2>/dev/null || echo 0)
    status downloading "$latest" "$current" $((got * 80 / size))
  fi
  sleep 1
done
wait $pid || fail "download failed"
curl -fsSL --max-time 30 -o $WORK/device.tar.sha256 $base/open-cgs2-device.tar.sha256 || fail "no checksum"
want=$(cut -d' ' -f1 < $WORK/device.tar.sha256)
got=$(sha256sum $WORK/device.tar | cut -d' ' -f1)
[ -n "$want" ] && [ "$want" = "$got" ] || fail "checksum mismatch"

status installing "$latest" "$current" 82
mkdir -p $WORK/x
nice -n 19 tar -xf $WORK/device.tar -C $WORK/x || fail "unpacking failed"
[ -f $WORK/x/open-cgs2/supervisor.sh ] && [ -x $WORK/x/open-cgs2/sensord ] || fail "the release has no open-cgs2"
mv $WORK/x/open-cgs2 $NEW
status installing "$latest" "$current" 88
# What the release does not carry stays: the Bluetooth modules built for this kernel, the
# voice's model and what it speaks with, Qt plugins, ntpd.
for f in $OPT/*; do
  [ -e "$NEW/${f##*/}" ] || cp -a "$f" $NEW/
done
# The stock screen, from the stock app this device runs, unless the release brought its own.
if [ ! -f $NEW/ui/stock/StockMain.qml ]; then
  app=
  for p in /qingping/bin/QingSnow2App /oem/bin/QingSnow2App /usr/bin/QingSnow2App; do
    [ -f $p ] && { app=$p; break; }
  done
  [ -n "$app" ] || fail "no QingSnow2App on this device"
  nice -n 19 $NEW/stockui $app $NEW/ui/stock --url file://$OPT/ui/stock/ >/dev/null 2>>$STATE/supervisor.log ||
    fail "stockui failed"
fi
status installing "$latest" "$current" 96
chmod 755 $NEW/sensord $NEW/panel $NEW/plug $NEW/stockui $NEW/voice $NEW/speech/say 2>/dev/null
sync

status restarting "$latest" "$current" 100
rm -rf $PREV
if ! mv $OPT $PREV || ! mv $NEW $OPT; then
  [ -d $OPT ] || mv $PREV $OPT
  fail "swap failed"
fi
echo "$current $latest" > $STATE/update-pending
echo 1 > $STATE/bootcount
sync
restart() {
  sh $OPT/start.sh supervisor
  killall panel sensord qmlscene voice 2>/dev/null
}
restart
log "installed $latest, waiting for a healthy system"

waited=0
while [ "$(cat $STATE/bootcount 2>/dev/null)" != 0 ] && [ $waited -lt $HEALTHY_WITHIN ]; do
  sleep 5
  waited=$((waited + 5))
done
if [ "$(cat $STATE/bootcount 2>/dev/null)" = 0 ]; then
  rm -f $STATE/update-pending
  clean
  status "done" "$latest" "$current" 100
  log "$latest is healthy"
  exit 0
fi

log "$latest did not come up within $HEALTHY_WITHIN s, back to $current"
echo "$latest" >> $STATE/update-bad
rm -rf $OPT.bad
mv $OPT $OPT.bad && mv $PREV $OPT
rm -f $STATE/update-pending
sync
restart
status failed "$latest" "$current"
clean
exit 1
