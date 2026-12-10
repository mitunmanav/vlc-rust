#!/usr/bin/env bash
# Run from a 64-bit MSYS2 UCRT64 shell with GCC, make, curl and tar installed.
set -euo pipefail
root=${1:?Pass the absolute dependency working directory}
mkdir -p "$root"
cd "$root"
curl --fail --location --retry 3 --output ffmpeg-7.1.6.tar.xz https://ffmpeg.org/releases/ffmpeg-7.1.6.tar.xz
printf '%s\n' 'd1406dea139dba8b99409d78222272fe25fe30cc5dad7e11c70874f45e4ed17f  ffmpeg-7.1.6.tar.xz' | sha256sum --check
tar -xf ffmpeg-7.1.6.tar.xz
curl --fail --location --retry 3 --output sdl2.tar.gz https://github.com/libsdl-org/SDL/releases/download/release-2.32.10/SDL2-devel-2.32.10-mingw.tar.gz
printf '%s\n' '83a5d74012311edc3c0d40ea6faecbe57ad692aa033fa5dc273cc937e3938ff2  sdl2.tar.gz' | sha256sum --check
tar -xf sdl2.tar.gz
cd ffmpeg-7.1.6
./configure --prefix="$root/ffmpeg" --target-os=mingw32 --arch=x86_64 --cc=gcc \
  --disable-programs --disable-doc --disable-static --enable-shared \
  --disable-network --disable-x86asm --disable-autodetect --disable-pthreads --disable-everything --extra-ldflags=-static-libgcc \
  --enable-avcodec --enable-avformat --enable-avutil --enable-swscale --enable-swresample \
  --enable-decoder=h264,aac --enable-parser=h264,aac --enable-demuxer=mov,matroska \
  --enable-protocol=file
make -j 4
make install
cd "$root"
find ffmpeg/bin SDL2-2.32.10/x86_64-w64-mingw32/bin -name '*.dll' -print0 | sort -z | xargs -0 sha256sum > DLL-SHA256SUMS.txt
cat DLL-SHA256SUMS.txt
