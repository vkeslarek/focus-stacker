# CMake toolchain for x86_64-w64-mingw32ucrt (Debian g++-mingw-w64-ucrt64, UCRT, POSIX threads).
# Libraries come from the MSYS2 UCRT64 tree: $ENV{MSYS2} (set by vendor.py), else the cache path.
set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_SYSTEM_PROCESSOR x86_64)

set(_triple x86_64-w64-mingw32ucrt)
set(CMAKE_C_COMPILER ${_triple}-gcc)
set(CMAKE_CXX_COMPILER ${_triple}-g++)
set(CMAKE_RC_COMPILER ${_triple}-windres)
set(CMAKE_AR ${_triple}-ar CACHE FILEPATH "")
set(CMAKE_RANLIB ${_triple}-ranlib CACHE FILEPATH "")

if(DEFINED ENV{MSYS2})
  set(_msys2 "$ENV{MSYS2}")
else()
  set(_msys2 "$ENV{HOME}/.cache/focus-stacker-vendor/x86_64-pc-windows-gnu/msys2/ucrt64")
endif()

set(CMAKE_SYSROOT /usr/${_triple})
set(CMAKE_FIND_ROOT_PATH /usr/${_triple} ${_msys2})
set(CMAKE_PREFIX_PATH ${_msys2})
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)

# pkg-config sees the MSYS2 tree only (its .pc prefixes were rewritten by msys2_fetch.py).
set(ENV{PKG_CONFIG_LIBDIR} "${_msys2}/lib/pkgconfig:${_msys2}/share/pkgconfig")
set(ENV{PKG_CONFIG_PATH} "")
