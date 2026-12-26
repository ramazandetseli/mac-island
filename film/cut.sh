#!/bin/bash
# Cuts the recordings into the films of the README: bash cut.sh <recordings> <docs>
set -e; from=$1; to=$2; web="-c:v libwebp_anim -loop 0 -quality 84 -compression_level 5"
for l in tr en; do
  ffmpeg -v error -y -ss 3.4 -t 9.2 -i "$from/mac/panel-$l.mkv" -ss 2.4 -t 14.6 -i "$from/mac/ask-$l.mkv" -filter_complex "[0:v]crop=760:330:260:0,fps=20[a];[1:v]crop=760:330:260:0,fps=20[b];[a][b]concat=n=2,format=yuv420p" $web "$to/mac-$l.webp"
  ffmpeg -v error -y -ss 1.0 -i "$from/windows/bar-$l.mkv" -vf "crop=760:430:260:370,fps=20,format=yuv420p" $web "$to/windows-$l.webp"
  ffmpeg -v error -y -ss 0.9 -i "$from/windows/search-$l.mkv" -ss 1.5 -i "$from/windows/quick-$l.mkv" -filter_complex "[0:v]crop=760:550:260:250,fps=20[a];[1:v]crop=760:550:260:250,fps=20[b];[a][b]concat=n=2,format=yuv420p" $web "$to/quick-$l.webp"
  ffmpeg -v error -y -ss 0.8 -i "$from/windows/ask-$l.mkv" -vf "crop=760:300:260:500,fps=20,format=yuv420p" $web "$to/ask-$l.webp"
  ffmpeg -v error -y -framerate "$(cat "$from/windows/live-$l/rate.txt")" -i "$from/windows/live-$l/%04d.jpg" -vf "scale=480:-2:flags=lanczos,fps=15,format=yuv420p" $web "$to/live-$l.webp"
done
