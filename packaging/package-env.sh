#!/bin/sh
# Print the `export` lines of package mode for a target. Use: eval "$(packaging/package-env.sh <target>)"
# Package mode changes nothing in dev builds: build.rs reads FOCUS_STACKER_PACKAGE.
# The build lock is not exported here: the package scripts and light.sh take their own flock,
# and a second lock variable would deadlock the two (see tasks.md Handoff).
set -eu
target=${1:?usage: package-env.sh <target>}
cache=${FOCUS_STACKER_CACHE:-$HOME/.cache/focus-stacker-vendor}
case $target in
x86_64-unknown-linux-gnu)
    echo "export FOCUS_STACKER_PACKAGE=1"
    echo "export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS='-C link-arg=-Wl,-rpath,\$ORIGIN/lib -C link-arg=-Wl,--disable-new-dtags'"
    ;;
x86_64-pc-windows-gnu)
    msys2=$cache/$target/msys2/ucrt64
    prefix=$cache/$target/prefix
    echo "export FOCUS_STACKER_PACKAGE=1"
    echo "export PKG_CONFIG_LIBDIR_x86_64_pc_windows_gnu='$msys2/lib/pkgconfig:$msys2/share/pkgconfig'"
    echo "export PKG_CONFIG_ALLOW_CROSS=1"
    echo "export OPENCV_LINK_LIBS=opencv_video4100,opencv_calib3d4100,opencv_features2d4100,opencv_flann4100,opencv_imgproc4100,opencv_core4100"
    echo "export OPENCV_LINK_PATHS='$prefix/lib'"
    echo "export OPENCV_INCLUDE_PATHS='$prefix/include/opencv4'"
    echo "export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32ucrt-gcc"
    echo "export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32ucrt-g++"
    ;;
*)
    echo "package-env.sh: unknown target $target" >&2
    exit 2
    ;;
esac
