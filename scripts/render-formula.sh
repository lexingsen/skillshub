#!/bin/sh
# Render packaging/homebrew/skill-hub.rb.tpl for a release.
#
#   scripts/render-formula.sh OWNER v0.1.0 ARM_SHA MAC_SHA LINUX_SHA
#
# The checksums are in the .sha256 assets attached to the GitHub release.
set -eu

[ $# -eq 5 ] || {
  printf 'usage: %s OWNER VERSION ARM64_SHA256 X86_64_MAC_SHA256 X86_64_LINUX_SHA256\n' "$0" >&2
  exit 2
}

owner=$1
version=${2#v}
arm=$3
mac=$4
linux=$5
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
template="$root/packaging/homebrew/skill-hub.rb.tpl"
out="$root/packaging/homebrew/skill-hub.rb"

sed \
  -e "s/OWNER/$owner/g" \
  -e "s/VERSION/$version/g" \
  -e "s/ARM64_SHA256/$arm/g" \
  -e "s/X86_64_MAC_SHA256/$mac/g" \
  -e "s/X86_64_LINUX_SHA256/$linux/g" \
  "$template" > "$out"

printf 'wrote %s\n' "$out"
printf 'copy it into homebrew-tap as Formula/skill-hub.rb\n'
