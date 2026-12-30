#!/usr/bin/env bash
# Downloads the large raw-data CSVs of the UAVx experiments and unpacks them into their folders under `experiments/`.
# The small CSVs (including all overhead-measurement data) are part of the repository; only golden-run and security-tests need this download.
#
# Usage: experiments/fetch-data.sh [--force] [all|golden-run|security-tests ...]
#   --force   download and unpack again, even if the data is already in place
#
# The download address is in experiments/DATA_SOURCE ({file} is replaced by the archive name).
# The expected checksums are in experiments/DATA_SHA256SUMS (archives) and experiments/DATA_MANIFEST.sha256 (every CSV).
# Set UAVX_DATA_DIR=/path/to/archives to use archives that are already on disk instead of downloading them.
# Needs: bash, curl or wget, tar with gzip, sha256sum or shasum.

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(dirname "$here")"
cache="$here/.downloads"
all_parts=(golden-run security-tests)

force=0
parts=()
for arg in "$@"; do
  case "$arg" in
    --force) force=1 ;;
    all) parts+=("${all_parts[@]}") ;;
    golden-run|security-tests) parts+=("$arg") ;;
    -h|--help) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown argument '$arg' (expected all, golden-run, security-tests or --force)" >&2; exit 2 ;;
  esac
done
[ ${#parts[@]} -eq 0 ] && parts=("${all_parts[@]}")

if command -v sha256sum >/dev/null; then sha() { sha256sum "$@"; }
elif command -v shasum >/dev/null; then sha() { shasum -a 256 "$@"; }
else echo "error: needs sha256sum or shasum" >&2; exit 1; fi

download() {  # download <url> <dest>
  if command -v curl >/dev/null; then curl -fL --retry 3 --progress-bar -o "$2" "$1"
  elif command -v wget >/dev/null; then wget -q --show-progress -O "$2" "$1"
  else echo "error: needs curl or wget" >&2; exit 1; fi
}

source_tpl="$(grep -v '^#' "$here/DATA_SOURCE" | grep -m1 .)"
mkdir -p "$cache"

for part in "${parts[@]}"; do
  file="$part.tar.gz"
  archive="$cache/$file"
  expected="$(awk -v f="$file" '$2 == f {print $1}' "$here/DATA_SHA256SUMS")"
  [ -n "$expected" ] || { echo "error: no checksum for $file in DATA_SHA256SUMS" >&2; exit 1; }
  stamp="$cache/$part.ok"

  # Skip if this exact archive was already unpacked and verified, and its files are still there.
  if [ $force -eq 0 ] && [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$expected" ] \
     && (cd "$root" && grep " experiments/$part/" "$here/DATA_MANIFEST.sha256" | awk '{print $2}' | xargs ls >/dev/null 2>&1); then
    echo "[$part] already in place (use --force to fetch again)"
    continue
  fi

  # Get the archive: reuse a verified copy, take it from UAVX_DATA_DIR, or download it.
  if [ $force -eq 1 ] || [ ! -f "$archive" ] || [ "$(sha "$archive" | awk '{print $1}')" != "$expected" ]; then
    if [ -n "${UAVX_DATA_DIR:-}" ]; then
      echo "[$part] copying $file from $UAVX_DATA_DIR"
      cp "$UAVX_DATA_DIR/$file" "$archive.part"
    else
      url="${source_tpl//\{file\}/$file}"
      echo "[$part] downloading $url"
      download "$url" "$archive.part"
    fi
    mv "$archive.part" "$archive"
  fi

  echo "[$part] checking the archive checksum"
  actual="$(sha "$archive" | awk '{print $1}')"
  if [ "$actual" != "$expected" ]; then
    rm -f "$archive"
    echo "error: checksum mismatch for $file (expected $expected, got $actual); the file was removed, run the script again" >&2
    exit 1
  fi

  # Only unpack entries below experiments/<part>/ (no absolute paths, no ..).
  if tar -tzf "$archive" | grep -v "^experiments/$part/" | grep -q . || tar -tzf "$archive" | grep -q '\.\./'; then
    echo "error: $file contains entries outside experiments/$part/" >&2
    exit 1
  fi

  echo "[$part] unpacking into experiments/$part/"
  tar -xzf "$archive" -C "$root"

  echo "[$part] checking the unpacked files"
  (cd "$root" && grep " experiments/$part/" "$here/DATA_MANIFEST.sha256" | sha -c --quiet -)
  echo "$expected" > "$stamp"
  echo "[$part] done ($(grep -c " experiments/$part/" "$here/DATA_MANIFEST.sha256") files)"
done

echo
echo "Data is in place. The archives are kept in experiments/.downloads/ (about 260 MB for all parts) and can be deleted."
