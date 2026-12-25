cmake_minimum_required(VERSION 3.5.0)
project(loopcraft)
set(NATIVERENDER_ROOT_PATH ${CMAKE_CURRENT_SOURCE_DIR})
include_directories(${NATIVERENDER_ROOT_PATH} ${NATIVERENDER_ROOT_PATH}/include)

# libloopcraft_bridge.a is the cross-compiled (aarch64-unknown-linux-ohos) Rust staticlib
# holding the vendored upstream loopcraft core crates plus the C ABI bridge.
set(LOOPCRAFT_BRIDGE ${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/libloopcraft_bridge.a)

add_library(loopcraft SHARED napi_init.cpp)
target_link_libraries(loopcraft PUBLIC
    ${LOOPCRAFT_BRIDGE}
    libace_napi.z.so
    libhilog_ndk.z.so
    libc++_shared.so
    dl
    m)
