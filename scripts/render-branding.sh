#!/usr/bin/env bash
set -e
export PATH="$HOME/.local/bin:$PATH"
cd "$(dirname "$0")/.."
for slug in neon-synthwave sakura-pink mocha aurora-green ocean sunset monochrome; do
  d="assets/branding/variants/$slug"
  for sz in 16 32 256; do
    source="$d/icon.svg"
    if [ "$sz" -le 16 ]; then
      source="$d/simplified.svg"
    fi
    magick -background none -density 1200 "$source" -resize ${sz}x${sz} "PNG32:$d/render-${sz}.png"
  done
  for sz in 16 24; do
    magick -background none -density 1200 "$d/simplified.svg" -resize ${sz}x${sz} "PNG32:$d/simplified-${sz}.png"
  done
  work=$(mktemp -d)
  pics=()
  for sz in 16 20 24 32 40 48 64 256; do
    source="$d/icon.svg"
    if [ "$sz" -le 16 ]; then
      source="$d/simplified.svg"
    fi
    magick -background none -density 1200 "$source" -resize ${sz}x${sz} "PNG32:$work/$sz.png"
    pics+=("$work/$sz.png")
  done
  magick "${pics[@]}" "$d/icon.ico"
  rm -rf "$work"
  echo "done $slug"
done
echo "ALL DONE"
