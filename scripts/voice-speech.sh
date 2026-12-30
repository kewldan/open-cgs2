#!/bin/bash
# Builds what `voice` answers aloud with into dist/speech: voice/say with RHVoice in it (static
# aarch64) in an arm64 Docker container, the Russian language and the voice Elena, 13 MB together.
# scripts/bundle.sh takes them from there. A release goes without them (update.sh keeps those a
# device has).
#
# RHVoice is LGPL 2.1+, with MAGE in it GPL 3+, and Elena is GPL 3, so whoever passes the built
# files on passes on their sources too. RHVoice's other Russian voices mostly do not allow that
# much; see doc/en/License.md there.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p dist
rm -rf dist/speech.part && mkdir dist/speech.part
docker run --rm --platform linux/arm64 -v "$PWD/voice/say:/say:ro" -v "$PWD/dist/speech.part:/out" python:3.14-alpine sh -euc '
  apk add -q g++ git linux-headers && pip install -q --root-user-action=ignore scons
  git init -q /src && cd /src
  git remote add origin https://github.com/RHVoice/RHVoice.git
  git fetch -q --depth 1 origin 0bfd231900b47805304923da98904af1c4e984d9 && git checkout -q FETCH_HEAD
  git submodule --quiet update --init --depth 1 --jobs 8 external/libs data/languages/Russian data/voices/elena
  scons -j"$(nproc)" enable_shared=False languages=Russian CCFLAGS="-O2 -mcpu=cortex-a35" >/tmp/log 2>&1 || { tail -n 40 /tmp/log; exit 1; }
  g++ -O2 -static -s -Isrc/include /say/say.cpp -o /out/say build/linux/lib/libRHVoice.a build/linux/core/libRHVoice_core.a
  mkdir -p /out/data/languages /out/data/voices
  cp -r data/languages/Russian /out/data/languages/
  cp -r data/voices/elena /out/data/voices/
  # The same at 16 kHz.
  rm -rf /out/data/voices/elena/16000
  find /out -name ".git*" -exec rm -rf {} +
  printf "/tmp/a.wav\tРаз, два, три.\n" | /out/say /out/data Elena
'
rm -rf dist/speech && mv dist/speech.part dist/speech
du -sh dist/speech
