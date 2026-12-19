#!/usr/bin/env bash
# Fetch pinned Linux ARM64 trailer tools for the release package.
set -euo pipefail
tools_dir=${1:?missing tools directory}
licenses_dir=${2:?missing licenses directory}
mkdir -p "$tools_dir" "$licenses_dir"
temp_dir=$(mktemp -d)
trap 'rm -rf "$temp_dir"' EXIT

fetch_checked() {
  local url=$1 destination=$2 checksum=$3
  curl --fail --location --retry 3 --output "$destination" "$url"
  printf '%s  %s\n' "$checksum" "$destination" | sha256sum --check --status
}

fetch_checked \
  'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux_aarch64' \
  "$tools_dir/yt-dlp" '13bfe554bc33a4c476a57f95484ddc3003a67d57381002ce2193005b84cbb81a'
fetch_checked \
  'https://github.com/denoland/deno/releases/download/v2.9.9/deno-aarch64-unknown-linux-gnu.zip' \
  "$temp_dir/deno.zip" '038787cef2029b4c8260abfea17bbfd7b7af2d62e023d4d629d0006848c36df1'
unzip -p "$temp_dir/deno.zip" deno > "$tools_dir/deno"
chmod +x "$tools_dir/yt-dlp" "$tools_dir/deno"
curl --fail --location --retry 3 --output "$licenses_dir/yt-dlp-third-party.txt" \
  'https://raw.githubusercontent.com/yt-dlp/yt-dlp/86991dfea6bcfd83eb25c29579026f60460aed13/THIRD_PARTY_LICENSES.txt'
curl --fail --location --retry 3 --output "$licenses_dir/deno.txt" \
  'https://raw.githubusercontent.com/denoland/deno/v2.9.9/LICENSE.md'
