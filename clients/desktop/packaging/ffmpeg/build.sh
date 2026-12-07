#!/bin/sh
# FFmpeg for the desktop app's theater (room-core's film.rs), shipped inside
# the app: ffmpeg and ffprobe, static, under the LGPL (no --enable-gpl), with
# what reading a film takes and nothing else: the common containers, the
# decoders for their pictures and sound (AV1 through dav1d), scaling and
# resampling, and raw output. Built from the release tarballs, pinned by
# hash, inside the AppImage's build container (linux/Containerfile).
#
#   sh build.sh linux|windows|windows-arm64 OUT   # ffmpeg[.exe], ffprobe[.exe] and the licenses into OUT
#
# Linux is built for the machine it runs on (x86_64 or aarch64). Windows is
# cross-compiled: x64 with MinGW, ARM64 with llvm-mingw (pinned below, which
# MinGW's GCC can't target). A build is kept in CACHE (a volume) by
# versions, target and this script's own hash, so it runs once.
set -eu
TARGET="$1"
OUT="$2"
FFMPEG=9.1
FFMPEG_SHA256=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433
DAV1D=1.5.5
DAV1D_SHA256=ca96b1d0ba3f01f55de7231d775892b64994ba061aaeeaaa4f662a390b3abf9e
LLVM_MINGW=20261117
LLVM_MINGW_SHA256_x86_64=e7a15a49a2ea95e9f3d8a9d0cfabe5052a4b10fb4777cc54de5a8c27b64bb701
LLVM_MINGW_SHA256_aarch64=6d9442ead9ace3b3e4c3389bfef69f93f873305e0705e6cc60978ac895320872
CACHE="${CACHE:-/ffmpeg}"
# The MinGW triple and FFmpeg's name for its processor, for Windows.
case "$TARGET" in
    linux) EXE="" CROSS="" ;;
    windows) EXE=.exe CROSS=x86_64-w64-mingw32 CPU=x86_64 ;;
    windows-arm64) EXE=.exe CROSS=aarch64-w64-mingw32 CPU=aarch64 ;;
    *) echo "usage: sh build.sh linux|windows|windows-arm64 OUT" >&2; exit 2 ;;
esac
DONE="$CACHE/$FFMPEG-$DAV1D-$TARGET-$(sha256sum "$0" | cut -c1-12)"

fetch() { # url sha256 file
    [ -f "$CACHE/$3" ] || curl -sSfL --retry 5 -o "$CACHE/$3" "$1"
    echo "$2  $CACHE/$3" | sha256sum -c - >/dev/null || { echo "$3: wrong checksum" >&2; rm -f "$CACHE/$3"; exit 1; }
}

dav1d() { # prefix
    tar -xJf "$CACHE/dav1d-$DAV1D.tar.xz"
    cross=""
    [ -n "$CROSS" ] && cross="--cross-file dav1d-$DAV1D/package/crossfiles/$CROSS.meson"
    # shellcheck disable=SC2086
    meson setup dav1d-build "dav1d-$DAV1D" $cross --prefix="$1" --libdir=lib --buildtype=release \
        --default-library=static -Denable_tools=false -Denable_tests=false >/dev/null
    ninja -C dav1d-build install >/dev/null
}

# Only these; configure adds what each needs (parsers' and decoders' helpers).
DEMUXERS=mov,matroska,avi,mpegts,mpegps,flv,ogg,wav,mp3,aac,flac,asf,m4v,h264,hevc,ivf,mxf,mpegvideo,ac3,eac3,dts,truehd
VIDEO=h264,hevc,vp8,vp9,libdav1d,mpeg4,mpeg2video,mpeg1video,msmpeg4v2,msmpeg4v3,wmv3,vc1,mjpeg,prores,theora,h263,flv,dnxhd
AUDIO=aac,aac_latm,mp3float,mp3,mp2,ac3,eac3,dca,truehd,mlp,opus,vorbis,flac,alac,wmav2,wmapro,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s32le,pcm_f32le,pcm_u8,pcm_alaw,pcm_mulaw
PARSERS=h264,hevc,vp8,vp9,av1,mpeg4video,mpegvideo,mpegaudio,aac,aac_latm,ac3,dca,opus,vorbis,flac,vc1,mjpeg,mlp

ffmpeg() { # prefix
    tar -xJf "$CACHE/ffmpeg-$FFMPEG.tar.xz"
    cd "ffmpeg-$FFMPEG"
    cross=""
    [ -n "$CROSS" ] && cross="--target-os=mingw32 --arch=$CPU --cross-prefix=$CROSS-"
    # shellcheck disable=SC2086
    PKG_CONFIG_PATH="$1/lib/pkgconfig" ./configure $cross --prefix="$1" --cc="${FFMPEG_CC:-gcc}" \
        --pkg-config=pkg-config --pkg-config-flags=--static --extra-ldflags=-static \
        --enable-static --disable-shared --disable-debug --disable-doc --disable-network \
        --disable-autodetect --disable-everything --disable-ffplay --enable-ffmpeg --enable-ffprobe \
        --enable-libdav1d --enable-swscale --enable-swresample \
        --enable-protocol=file,pipe --enable-demuxer="$DEMUXERS" \
        --enable-decoder="$VIDEO,$AUDIO" --enable-parser="$PARSERS" \
        --enable-filter=scale,fps,format,aformat,aresample,null,anull \
        --enable-encoder=rawvideo,pcm_s16le --enable-muxer=rawvideo,pcm_s16le >/dev/null
    make -j"$(nproc)" >/dev/null 2>&1 || make >&2
    make install >/dev/null
    cd ..
}

if [ ! -f "$DONE/ffprobe$EXE" ]; then
    mkdir -p "$CACHE"
    fetch "https://ffmpeg.org/releases/ffmpeg-$FFMPEG.tar.xz" "$FFMPEG_SHA256" "ffmpeg-$FFMPEG.tar.xz"
    fetch "https://downloads.videolan.org/pub/videolan/dav1d/$DAV1D/dav1d-$DAV1D.tar.xz" "$DAV1D_SHA256" "dav1d-$DAV1D.tar.xz"
    WORK="$(mktemp -d)"
    PREFIX="$WORK/prefix"
    cd "$WORK"
    [ -n "$CROSS" ] && FFMPEG_CC=$CROSS-gcc
    if [ "$TARGET" = windows-arm64 ]; then
        host="$(uname -m)"
        sum="$(eval echo "\$LLVM_MINGW_SHA256_$host")"
        name="llvm-mingw-$LLVM_MINGW-ucrt-ubuntu-22.04-$host"
        fetch "https://github.com/mstorsjo/llvm-mingw/releases/download/$LLVM_MINGW/$name.tar.xz" "$sum" "$name.tar.xz"
        tar -xJf "$CACHE/$name.tar.xz"
        PATH="$WORK/$name/bin:$PATH"
    fi
    dav1d "$PREFIX"
    ffmpeg "$PREFIX"
    mkdir -p "$DONE.tmp"
    cp "$PREFIX/bin/ffmpeg$EXE" "$PREFIX/bin/ffprobe$EXE" "$DONE.tmp/"
    cp "ffmpeg-$FFMPEG/COPYING.LGPLv2.1" "$DONE.tmp/LICENSE-ffmpeg.txt"
    cp "dav1d-$DAV1D/COPYING" "$DONE.tmp/LICENSE-dav1d.txt"
    rm -rf "$DONE" && mv "$DONE.tmp" "$DONE"
    rm -rf "$WORK"
fi
mkdir -p "$OUT"
cp "$DONE"/* "$OUT/"
