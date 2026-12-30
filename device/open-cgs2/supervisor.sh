#!/bin/sh
# Keeps sensord, the screen (panel and qmlscene), the plug's controller, voice, wpa_supplicant, dhcpcd and, on firmware without
# one, ntpd running, restarts Wi-Fi while the router stays silent for NET_TIMEOUT seconds and marks
# the boot healthy (bootcount=0) once sensord, and the screen when there is a config for it, have
# stayed up for HEALTHY_AFTER seconds.
. /etc/profile

STATE=/userdata/open-cgs2
LOG=$STATE/supervisor.log
OPT=/opt/open-cgs2
UI=$OPT/ui
HEALTHY_AFTER=60
NET_TIMEOUT=120

export LC_ALL=zh_CN.utf8 XDG_RUNTIME_DIR=/var/run QT_QPA_FONTDIR=/usr/share/fonts
export QT_PLUGIN_PATH=$OPT/qt/plugins
export QT_QPA_EGLFS_ALWAYS_SET_MODE=1 QT_QPA_EGLFS_KMS_ATOMIC=1
# A page that slides is one batch moved by its matrix. By default Qt does so only for pages of more
# than 64 nodes; ours have fewer, and it sorted and sent to the GPU all their vertices again on
# every frame of a swipe. Less work, though on the device it made no difference to the frame rate:
# what did is `pace` in UiPrefs.qml.
export QSG_RENDERER_BATCH_NODE_THRESHOLD=1
export QT_QPA_EGLFS_WIDTH=720 QT_QPA_EGLFS_HEIGHT=720 QT_QPA_EGLFS_PHYSICAL_WIDTH=720 QT_QPA_EGLFS_PHYSICAL_HEIGHT=720

echo $$ > /run/open-cgs2-supervisor.pid
mkdir -p $STATE $STATE/cache

log() {
  echo "$(date '+%F %T') $*" >> $LOG
  [ "$(wc -c < $LOG)" -lt 262144 ] || mv $LOG $LOG.1
}

# Keeps the tail of a log that a running process appends to.
trim() {
  [ "$(wc -c < $1 2>/dev/null || echo 0)" -gt 262144 ] || return 0
  tail -c 65536 $1 > $1.tmp && cat $1.tmp > $1
  rm -f $1.tmp
}

# Without a program of its own, as what the loop below runs every 5 s is not.
now() { read -r up _ < /proc/uptime; echo "${up%%.*}"; }

# The processes' names in one pass and without a program for each, which some twenty every 5 seconds
# came to; then whether one is there. By name, as busybox pidof takes btbridge, a link to plug,
# for plug.
look() {
  names=" "
  for c in /proc/[0-9]*/comm; do
    read -r name < "$c" && names="$names$name "
  done 2>/dev/null
}
running() { case "$names" in *" $1 "*) return 0 ;; esac; return 1; }

# The default route's gateway, else the router dhcpcd was given, which LAN-only mode keeps out of
# the routing table (dhcpcd -U needs a lease file, which read-only firmware does not keep).
router() {
  gw=$(ip route | sed -n 's/^default via \([0-9.]*\).*/\1/p' | head -n 1)
  [ -n "$gw" ] || gw=$(dhcpcd -U wlan0 2>/dev/null | sed -n "s/^routers='\{0,1\}\([0-9.]*\).*/\1/p" | head -n 1)
  echo "$gw"
}

# The firmware's ntpd takes its server from a file.
ntp_conf() {
  if [ -s $STATE/ntp-server ]; then
    printf 'server %s iburst\nrestrict default nomodify nopeer noquery limited kod\nrestrict 127.0.0.1\nrestrict [::1]\n' \
      "$(cat $STATE/ntp-server)" > /run/open-cgs2/ntp.conf
    echo /run/open-cgs2/ntp.conf
  else
    echo /etc/ntp.conf
  fi
}

# Files in /userdata can lose their executable bit across a reboot on some firmware.
chmod 755 $OPT/sensord $OPT/panel $OPT/plug $OPT/voice $OPT/speech/say 2>/dev/null

# Bluetooth through the kernel: the stock modules built by device/kernel/build-bt.sh, `btbridge`
# (plug's bridge, under its own name) between the chip and hci0, and BlueZ. A load that brought
# the kernel down leaves its marker behind, and Bluetooth stays off until the marker is removed.
BT=$OPT/bt
bt_ok=0
load_bt() {
  [ -f $BT/bluetooth.ko ] || return 0
  if [ -f $STATE/bt-loading ]; then
    log "Bluetooth modules crashed the last boot; remove $STATE/bt-loading to try again"
    return 0
  fi
  touch $STATE/bt-loading && sync
  for m in bluetooth hci_vhci rfcomm hidp; do
    grep -q "^$m " /proc/modules || insmod $BT/$m.ko 2>>$LOG || log "insmod $m failed"
  done
  rm -f $STATE/bt-loading
  grep -q "^hci_vhci " /proc/modules && bt_ok=1
  ln -sf $OPT/plug $OPT/btbridge
}

start_sensord() {
  log "starting sensord"
  $OPT/sensord </dev/null >/dev/null 2>>$STATE/sensord.log &
  sensord_since=$(now)
}

start_panel() {
  log "starting panel"
  $OPT/panel $STATE/config.json </dev/null >/dev/null 2>>$STATE/panel.log &
}

start_screen() {
  log "starting screen"
  mkdir -p -m 700 /run/qt
  # The stock screen when the bundle has it (scripts/bundle.sh with the stock app), else ours. Both
  # read sensord's readings from /run/open-cgs2/sensors; the stock one writes its alarms.
  if [ -f $UI/stock/StockMain.qml ]; then
    set -- -I $UI/stock $UI/stock/Root.qml
  else
    set -- $UI/qml/main.qml
  fi
  QML_XHR_ALLOW_FILE_READ=1 QML_XHR_ALLOW_FILE_WRITE=1 XDG_RUNTIME_DIR=/run/qt qmlscene -platform eglfs "$@" </dev/null >/dev/null 2>>$STATE/screen.log &
  screen_since=$(now)
}

# A screen that keeps crashing is not a healthy boot either: after three such boots the stock
# firmware comes up instead of a black screen. Without a config there is no screen to wait for.
screen_healthy() {
  [ -x $OPT/panel ] && [ -f $STATE/config.json ] || return 0
  running panel && running qmlscene && [ $screen_since != 0 ] && [ $((t - screen_since)) -ge $HEALTHY_AFTER ]
}

log "supervisor started, mode $(cat /run/open-cgs2-mode 2>/dev/null)"
load_bt
# The init script has started the firmware's ntpd with the firmware's servers.
[ -x $OPT/ntpd ] || [ ! -s $STATE/ntp-server ] || killall ntpd 2>/dev/null
screen_since=0
sensord_since=$(now)
restarts=0
window_start=$(now)
net_checked=0
net_ok=$(now)
net_lost=0
UPDATE_EVERY=1800
UPDATE_FIRST=300
update_checked=$(($(now) - UPDATE_EVERY + UPDATE_FIRST))

trimmed=0
voice_since=0
while :; do
  t=$(now)
  look

  # sensord feeds the hardware watchdog, so a sensord that cannot start ends in a reboot.
  if ! running sensord; then
    [ $((t - window_start)) -lt 300 ] || { window_start=$t; restarts=0; }
    restarts=$((restarts + 1))
    if [ $restarts -gt 5 ]; then
      log "sensord keeps exiting, waiting 60 s"
      sleep 60
    fi
    start_sensord
  elif [ "$(cat $STATE/bootcount 2>/dev/null)" != 0 ] && [ $((t - sensord_since)) -ge $HEALTHY_AFTER ] && screen_healthy; then
    echo 0 > $STATE/bootcount
    sync
    log "healthy"
  fi

  if [ -x $OPT/panel ] && [ -f $STATE/config.json ]; then
    running panel || start_panel
    if ! running qmlscene && [ $((t - screen_since)) -ge 10 ]; then
      start_screen
    fi
  fi
  # plug pauses the bridge while it pairs over Bluetooth itself; a pause it left behind expires.
  [ ! -e /run/open-cgs2/bt-paused ] || find /run/open-cgs2/bt-paused -mmin +10 -delete 2>/dev/null
  if [ $bt_ok = 1 ] && [ ! -f /run/open-cgs2/bt-paused ]; then
    running btbridge || { log "starting btbridge"; $OPT/btbridge bridge </dev/null >/dev/null 2>>$STATE/bt.log & }
    running bluetoothd || /usr/libexec/bluetooth/bluetoothd -n </dev/null >/dev/null 2>>$STATE/bt.log &
  fi
  if [ -x $OPT/plug ] && ! running plug; then
    log "starting plug"
    $OPT/plug serve </dev/null >/dev/null 2>>$STATE/plug.log &
  fi
  # Once the boot is healthy: reading its model would slow the start. It is the first to go when
  # memory runs out, so not again at once.
  if [ -x $OPT/voice ] && [ -f $OPT/voice-model/en-ru-uk.tzf ] && ! running voice && [ "$(cat $STATE/bootcount 2>/dev/null)" = 0 ] &&
    [ $((t - voice_since)) -ge 60 ]; then
    log "starting voice"
    voice_since=$t
    $OPT/voice serve </dev/null >/dev/null 2>>$STATE/voice.log &
  fi
  if [ $((t - trimmed)) -ge 60 ]; then
    trimmed=$t
    for l in panel screen sensord plug bt voice; do trim $STATE/$l.log; done
  fi

  # Updates (update.sh): a first look UPDATE_FIRST seconds after start, then every UPDATE_EVERY, or
  # at once when the screen asks for one. update.sh keeps a second copy from starting.
  if [ $((t - update_checked)) -ge $UPDATE_EVERY ] || [ -e /run/open-cgs2/update-now ]; then
    rm -f /run/open-cgs2/update-now
    update_checked=$t
    setsid sh $OPT/update.sh </dev/null >/dev/null 2>>$STATE/supervisor.log &
  fi

  if [ $((t - net_checked)) -ge 30 ] && ! grep -q wifi_disabled=true /data/etc/setting.ini; then
    net_checked=$t
    gateway=$(router)
    if [ -z "$gateway" ] || ping -c 1 -W 2 $gateway >/dev/null 2>&1; then
      [ $net_lost = 0 ] || log "network back after $((t - net_lost)) s"
      net_ok=$t
      net_lost=0
    elif [ $((t - net_ok)) -ge $NET_TIMEOUT ]; then
      [ $net_lost != 0 ] || net_lost=$net_ok
      log "no reply from $gateway for $((t - net_lost)) s, restarting Wi-Fi"
      killall wpa_supplicant 2>/dev/null
      /etc/init.d/S41dhcpcd stop </dev/null >/dev/null 2>&1
      ip link set wlan0 down
      ip link set wlan0 up
      sleep 1
      net_ok=$t
    fi
  fi
  if ! running wpa_supplicant && ! grep -q wifi_disabled=true /data/etc/setting.ini; then
    log "restarting wpa_supplicant"
    wpa_supplicant -Dnl80211 -iwlan0 -c/data/cfg/wpa_supplicant.conf </dev/null >/dev/null 2>&1 &
  fi
  if ! running dhcpcd; then
    log "restarting dhcpcd"
    /etc/init.d/S41dhcpcd start </dev/null >/dev/null 2>&1
  fi
  if [ -x $OPT/ntpd ] && ! running ntpd; then
    log "starting ntpd"
    $OPT/ntpd -n -p "$(cat $STATE/ntp-server 2>/dev/null || echo pool.ntp.org)" </dev/null >/dev/null 2>&1 &
  elif [ ! -x $OPT/ntpd ] && [ -x /usr/sbin/ntpd ] && ! running ntpd; then
    # The firmware's own, which panel stops when the server is changed.
    log "starting ntpd"
    /usr/sbin/ntpd -n -g -c "$(ntp_conf)" </dev/null >/dev/null 2>&1 &
  fi

  sleep 5
done
