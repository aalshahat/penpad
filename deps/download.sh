#!/usr/bin/env bash

set -ex

rm -rf x264 ffmpeg
git clone --depth 1 -b stable https://github.com/mirror/x264.git x264
git clone --depth 1 -b n4.4 https://github.com/FFmpeg/FFmpeg.git ffmpeg
if [ "$TARGET_OS" == "linux" ]; then
    git clone --depth 1 https://github.com/FFmpeg/nv-codec-headers.git
    git clone --depth 1 -b 2.12.0 https://github.com/intel/libva
fi
if [ "$TARGET_OS" == "windows" ]; then
    git clone --depth 1 https://github.com/FFmpeg/nv-codec-headers.git
fi
cd ffmpeg

if [ "$TARGET_OS" == "windows" ] && [ "$HOST_OS" == "windows" ]; then
    git apply ../command_limit.patch
    git apply ../awk.patch
    git apply ../ffmpeg-x264-static.patch
fi
