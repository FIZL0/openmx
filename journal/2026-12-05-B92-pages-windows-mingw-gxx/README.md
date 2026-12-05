# B92: Pages windows job fails since B85

**Before:** pages runs 47574342427 (B85), 47582411033 (B89), 47582544948 (B88) fail in the `windows` job:
`sdl3-sys v0.7.4+SDL-3.4.22` build script: `failed to find tool "x86_64-w64-mingw32-g++"`, then
`CMake Error at CMakeLists.txt:2175 (enable_language)`. B85 brought SDL3 in; SDL3's CMake build enables C++,
and the job only installed `gcc-mingw-w64-x86-64`. linux, web and ci jobs were green.

**Fix:** pages.yml's windows step also installs `g++-mingw-w64-x86-64`.

**Tried:** `gh workflow run pages.yml --ref task/B92` (run 47583505410) was cancelled within seconds: the
dispatch shares the `pages-main` concurrency group, and plan commits to main queued behind it replace it.

**Not verified:** the windows job going green; it runs on the first push to main after this merges.
Local builds were never affected (this machine has x86_64-w64-mingw32-g++).

Next: watch the pages run of this merge's push.
