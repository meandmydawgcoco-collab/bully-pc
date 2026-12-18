# rexgpu-regpu.dll: ReGPU (https://github.com/zer0ducksgiven/ReGPU, MIT) as a ReXGlue GPU plugin for Bully,
# the optional renderer (renderer = regpu in BullyRecomp.ini). Adapted from ssx-recomp's regpu-plugin
# (https://github.com/AmarilloNL/ssx-recomp) and Glue2GPU (https://github.com/zer0ducksgiven/Glue2GPU), both MIT.
# Built by build-regpu.ps1. Contains no game code.
cmake_minimum_required(VERSION 3.25)
project(rexgpu_regpu CXX)
set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(BULLY_REGPU_SOURCE "" CACHE PATH "ReGPU checkout (pinned, with patches/ applied)")
set(BULLY_REXGLUE_SDK "" CACHE PATH "The installed ReXGlue SDK the game is built with")

find_package(rexglue CONFIG REQUIRED)

# ReGPU without its Vd* exports, against ReXGlue's PPCContext (regpu::driver).
set(REGPU_GUEST_ABI rexglue)
set(REGPU_REXGLUE_DIR "${BULLY_REXGLUE_SDK}")
add_subdirectory("${BULLY_REGPU_SOURCE}" regpu)
# the installed SDK keeps SIMDe in include/simde, ReGPU looks in thirdparty/simde too
target_include_directories(regpu PRIVATE "${BULLY_REXGLUE_SDK}/include")

# ReXGlue's loader looks for rexgpu-<name>.dll beside the executable.
add_library(rexgpu-regpu SHARED
    src/plugin_main.cpp
    src/regpu_graphics_system.cpp
    src/stack_dump.cpp)
target_link_libraries(rexgpu-regpu PRIVATE regpu rex::runtime dbghelp)
