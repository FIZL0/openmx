# V151: the CMake toolchain tools/macos-build.sh hands to crates built with CMake (sdl3-sys, B85), so they build
# for the Mac and look for libraries in MacOSX.sdk only, never in this Linux machine's /usr/lib (SDL found the host's
# libusb there: "libusb-1.0.so.0.6.0 is not a .dylib shared library")
set(CMAKE_SYSTEM_NAME Darwin)
set(CMAKE_SYSTEM_PROCESSOR arm64)
set(CMAKE_OSX_ARCHITECTURES arm64)
set(CMAKE_OSX_SYSROOT $ENV{SDKROOT})
set(CMAKE_OSX_DEPLOYMENT_TARGET $ENV{MACOSX_DEPLOYMENT_TARGET})
set(CMAKE_C_COMPILER /usr/bin/clang)
set(CMAKE_CXX_COMPILER /usr/bin/clang++)
set(CMAKE_OBJC_COMPILER /usr/bin/clang)
set(CMAKE_FIND_ROOT_PATH $ENV{SDKROOT})
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
# SDL: only the static library openmx links. Its libSDL3.dylib can't link here (__isPlatformVersionAtLeast lives in
# compiler-rt, which this machine has no Mac copy of); the game's own link gets it from Rust's std
set(SDL_SHARED OFF CACHE BOOL "" FORCE)
