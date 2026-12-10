#!/bin/sh
set -eu
cd "$(dirname "$0")"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=160x96:rate=25 -f lavfi -i sine=frequency=440:sample_rate=48000 -t 2 -c:v libx264 -threads 1 -g 25 -crf 36 -pix_fmt yuv420p -c:a aac -b:a 40k sample.mp4
ffmpeg -hide_banner -loglevel error -y -i sample.mp4 -c copy sample.mkv
ffmpeg -hide_banner -loglevel error -y -i sample.mp4 -map 0:v:0 -c copy silent.mp4
head -c 100 sample.mp4 > truncated.mp4
cp sample.mkv 日本語.mkv
