#!/usr/bin/env bash
set -euo pipefail

deps=${1:?Pass the existing dependency build dir}
package=${2:?Pass the absolute staging dir}
test ! -e "$package"
repo=$(git rev-parse --show-toplevel)
revision=$(git -C "$repo" rev-parse HEAD)
cd "$repo/rust-player"
mkdir -p "$package"/{licenses,sources,sample}
cp target/release/vlc-rust-player.exe "$package/"
for dll in avcodec-61.dll avformat-61.dll avutil-59.dll swresample-5.dll swscale-8.dll; do
  cp "$deps/ffmpeg/bin/$dll" "$package/"
done
sdl="$deps/SDL2-2.32.10"
cp "$sdl/x86_64-w64-mingw32/bin/SDL2.dll" "$package/"
# The Windows PE import check confirmed avutil needs the UCRT winpthreads DLL.
cp /ucrt64/bin/libwinpthread-1.dll "$package/"
cp /ucrt64/share/licenses/libwinpthread/COPYING "$package/licenses/Winpthreads-COPYING.txt"
cp /ucrt64/share/licenses/crt/COPYING.MinGW-w64-runtime.txt "$package/licenses/MinGW-runtime.txt"
pacman -Q mingw-w64-ucrt-x86_64-libwinpthread mingw-w64-ucrt-x86_64-crt > "$package/licenses/MinGW-package-versions.txt"
cp "$deps/ffmpeg-7.1.6/COPYING.LGPLv2.1" "$package/licenses/FFmpeg-LGPL-2.1.txt"
cp "$sdl/LICENSE.txt" "$package/licenses/SDL2-License.txt"
cp "$repo/COPYING" "$package/licenses/Project-GPL-2.0.txt"
cp "$deps/ffmpeg-7.1.6.tar.xz" "$package/sources/"
cp scripts/build-windows-deps.sh "$package/sources/"
cp tests/fixtures/sample.{mp4,srt} "$package/sample/"
git -C "$repo" archive --format=tar.gz --prefix=vlc-rust-source/ \
  -o "$package/sources/vlc-rust-source.tar.gz" "$revision" \
  COPYING rust-player .github/workflows/rust-windows-playback.yml

cargo vendor --locked --versioned-dirs "$deps/crate-sources" > "$deps/cargo-vendor-config.toml"
# Keep notices at their original relative paths so license provenance is clear.
(
  cd "$deps/crate-sources"
  find . -type f \( -iname 'license*' -o -iname 'licence*' -o -iname 'copying*' -o -iname 'notice*' -o -iname 'copyright*' \) -print0 |
    tar --null --files-from=- -cf -
) | (mkdir -p "$package/licenses/rust-crates"; cd "$package/licenses/rust-crates"; tar -xf -)

win=$(cygpath -u "$SYSTEMROOT")
# Analyze the package's actual PE imports. Allow the OS but no ambient CI DLLs.
for binary in "$package"/*.exe "$package"/*.dll; do
  objdump -p "$binary" > "$deps/current-package-imports.txt"
  while IFS= read -r dll; do
    case "${dll,,}" in api-ms-win-*.dll|ext-ms-win-*.dll) continue ;; esac
    if ! test -f "$package/$dll" && ! test -f "$win/System32/$dll"; then
      printf 'Unbundled DLL imported by %s: %s\n' "${binary##*/}" "$dll" >&2
      exit 1
    fi
  done < <(awk '/DLL Name:/ { print $3 }' "$deps/current-package-imports.txt" | tr -d '\r')
done
printf '%s\n' "$revision" > "$package/COMMIT.txt"
cat > "$package/START-HERE.txt" <<'NOTE'
VLC Rust prototype for Windows 11 x64. This is not an official VideoLAN release.

Extract the whole ZIP. Keep the DLL files next to vlc-rust-player.exe.
Run vlc-rust-player.exe, then drag sample/sample.mp4 into the window.
The adjacent sample.srt loads automatically. Space pauses, Home goes to the
start, arrows seek or change volume, F toggles fullscreen, and Q quits.

Unsigned development build. Use only trusted sample files; the native decoder
is not sandboxed. No installer or automatic updates. Screen and speakers on
a physical Windows PC have not yet been verified.

This software uses libraries from the FFmpeg project (https://ffmpeg.org)
under LGPL version 2.1 or later. They are dynamically linked and unmodified.
Their exact source archive and Windows build recipe are in sources/.
The app's corresponding source, Cargo.lock and workflow are in sources/.
See licenses/ for license texts and notices. The Rust standard library is
available at https://github.com/rust-lang/rust/tree/1.100.1/library under
its MIT/Apache-2.0 license terms.
NOTE
(
  cd "$package"
  sha256sum *.exe *.dll > SHA256SUMS.txt
  # No native toolchain paths or development DLL directories are visible.
  PATH="$win/System32:$win" SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy \
    ./vlc-rust-player.exe --smoke sample/sample.mp4
)
