#!/usr/bin/env bash
# Fetch pinned Linux ARM64 trailer tools for the release package.
set -euo pipefail
tools_dir=${1:?missing tools directory}
licenses_dir=${2:?missing licenses directory}
mkdir -p "$tools_dir" "$licenses_dir"

fetch_checked() {
  local url=$1 destination=$2 checksum=$3
  curl --fail --location --retry 3 --output "$destination" "$url"
  printf '%s  %s\n' "$checksum" "$destination" | sha256sum --check --status
}

fetch_checked \
  'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux_aarch64' \
  "$tools_dir/yt-dlp" '13bfe554bc33a4c476a57f95484ddc3003a67d57381002ce2193005b84cbb81a'
fetch_checked \
  'https://github.com/quickjs-ng/quickjs/releases/download/v0.18.0/qjs-linux-aarch64' \
  "$tools_dir/qjs" '2c005c7171424a598d31c53c8dc4a0ae2e4958eb6fbb37908c885a307c78187c'
chmod +x "$tools_dir/yt-dlp" "$tools_dir/qjs"
curl --fail --location --retry 3 --output "$licenses_dir/yt-dlp-third-party.txt" \
  'https://raw.githubusercontent.com/yt-dlp/yt-dlp/86991dfea6bcfd83eb25c29579026f60460aed13/THIRD_PARTY_LICENSES.txt'
curl --fail --location --retry 3 --output "$licenses_dir/quickjs-ng.txt" \
  'https://raw.githubusercontent.com/quickjs-ng/quickjs/v0.18.0/LICENSE'
