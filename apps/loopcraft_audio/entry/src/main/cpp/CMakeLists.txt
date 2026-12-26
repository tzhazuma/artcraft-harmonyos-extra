cmake_minimum_required(VERSION 3.5.0)
project(loopcraft_audio)
set(NATIVERENDER_ROOT_PATH ${CMAKE_CURRENT_SOURCE_DIR})
include_directories(${NATIVERENDER_ROOT_PATH} ${NATIVERENDER_ROOT_PATH}/include)

# libloopcraft_bridge.a is the cross-compiled (aarch64-unknown-linux-ohos) Rust staticlib
# holding the vendored upstream loopcraft core crates plus the C ABI bridge (version, render,
# renderPcm for 16-bit stereo PCM, ...).
set(LOOPCRAFT_BRIDGE ${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/libloopcraft_bridge.a)

# Real speaker output through the OpenHarmony OHAudio NDK (libohaudio.so).
add_library(loopcraft_audio SHARED napi_init.cpp ohaudio_player.cpp)
target_link_libraries(loopcraft_audio PUBLIC
    ${LOOPCRAFT_BRIDGE}
    libace_napi.z.so
    libhilog_ndk.z.so
    libohaudio.so
    libc++_shared.so
    dl
    m)
