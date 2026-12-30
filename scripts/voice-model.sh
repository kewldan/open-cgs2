#!/bin/bash
# Fetches what `voice` recognizes speech with into dist/voice: TinyASR's model for Russian, English
# and Ukrainian and Silero's VAD, 40 MB unpacked. scripts/bundle.sh takes them from there. A release
# goes without them (update.sh keeps those a device has).
set -euo pipefail
cd "$(dirname "$0")/.."
base=https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models
mkdir -p dist/voice
fetch() {
  [ -f "dist/voice/$1" ] || curl -fsSL "$base/$1.gz" | gunzip > "dist/voice/$1.part"
  [ ! -f "dist/voice/$1.part" ] || mv "dist/voice/$1.part" "dist/voice/$1"
  echo "$2  dist/voice/$1" | shasum -a 256 -c -
}
fetch en-ru-uk.tzf 78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69
fetch silero_vad.onnx f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31
