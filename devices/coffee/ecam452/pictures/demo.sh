#!/bin/sh
# demo.sh: the demo film in both languages with 60 pictures per second, and the animated picture for the README.
cd "$(dirname "$0")" || exit 1
PYTHON=${PYTHON:-python3}; W=${PICTURES_WORK:-$PWD/work}/pages
for l in 0 1; do for p in '0 6' '6 12' '12 18' '18 23.45'; do echo "$l $p"; done; done |
    nice xargs -P 2 -L 1 sh -c "'$PYTHON' demo.py raw \$0 \$1 \$2 '$W'/part_\$0_\$1.mkv"
i=0
for l in de en; do
    for a in 0 6 12 18; do echo "file $W/part_${i}_$a.mkv"; done > "$W/list"
    nice ffmpeg -y -loglevel error -f concat -safe 0 -i "$W/list" -c copy "$W/all.mkv"
    nice ffmpeg -y -loglevel error -i "$W/all.mkv" -vf scale=960:-2:flags=neighbor -c:v libx264 -crf 16 -preset slow -pix_fmt yuv420p -movflags +faststart "$W/$l/demo.mp4"
    nice ffmpeg -y -loglevel error -i "$W/all.mkv" -vf fps=60 -c:v libwebp_anim -loop 0 -quality 72 -compression_level 4 "$W/$l/demo.webp"
    i=$((i + 1))
done
