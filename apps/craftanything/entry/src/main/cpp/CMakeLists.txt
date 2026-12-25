cmake_minimum_required(VERSION 3.5.0)
project(craftanything)
set(NATIVERENDER_ROOT_PATH ${CMAKE_CURRENT_SOURCE_DIR})
include_directories(${NATIVERENDER_ROOT_PATH} ${NATIVERENDER_ROOT_PATH}/include)

# libcraftanything_bridge.a is the cross-compiled (aarch64-unknown-linux-ohos) Rust staticlib
# holding the vendored upstream craftanything core crates plus the C ABI bridge.
set(CRAFTANYTHING_BRIDGE ${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/libcraftanything_bridge.a)

add_library(craftanything SHARED napi_init.cpp)
target_link_libraries(craftanything PUBLIC
    ${CRAFTANYTHING_BRIDGE}
    libace_napi.z.so
    libhilog_ndk.z.so
    libc++_shared.so
    dl
    m)
