#!/usr/bin/env bash
# The binaries carry no .px, the source language of pixelart.studio's models: the app only ever gets pictures and
# compiled models. This catches a file of it that was embedded by mistake.
# It says "clean" only of binaries it has read: without a name, or with one that is not there or holds no text, it fails.
set -euo pipefail
WORDS='#! recipe|#! param|#! preset|tex=blocks|lathe |storey |awning |hull half=|make cow|DSL guide|<<<END>>>'
if [ $# = 0 ]; then
  echo "check-secrets: name the binaries to check: scripts/check-secrets.sh <binary>…" >&2
  exit 2
fi
fail=0
for f in "$@"; do
  if [ ! -f "$f" ]; then
    echo "check-secrets: there is no $f"
    fail=1
    continue
  fi
  # (the whole text first, then the search: in a pipe, a grep that stops at its first hit ends `strings` with an error,
  # and with pipefail the hit would read as none)
  if ! text="$(strings -n 6 "$f")" || [ -z "$text" ]; then
    echo "check-secrets: $f holds no text that could be read: is it a binary, and is \`strings\` (binutils) installed?"
    fail=1
  elif found="$(grep -E "$WORDS" <<<"$text")"; then
    echo "check-secrets: $f contains words of the px language:"
    head -5 <<<"$found"
    fail=1
  fi
done
[ $fail = 0 ] && echo "check-secrets: clean ($#)"
exit $fail
