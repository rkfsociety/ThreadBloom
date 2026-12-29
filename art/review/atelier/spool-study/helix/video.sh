#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
MOVIE="$tmp" node build.cjs
node movie.cjs "$tmp" | ffmpeg -loglevel error -y -f rawvideo -pix_fmt rgba -s 720x1600 -r 60 -i - -vf 'tpad=start_mode=clone:start_duration=0.5:stop_mode=clone:stop_duration=1' -an -c:v libx264 -threads 4 -preset veryfast -crf 15 -pix_fmt yuv420p -movflags +faststart winding.mp4
