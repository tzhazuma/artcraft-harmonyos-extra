cmake_minimum_required(VERSION 3.5.0)
project(stencilcraft)
set(NATIVERENDER_ROOT_PATH ${CMAKE_CURRENT_SOURCE_DIR})
include_directories(${NATIVERENDER_ROOT_PATH} ${NATIVERENDER_ROOT_PATH}/include)

# libstencilcraft_bridge.a is the cross-compiled (aarch64-unknown-linux-ohos) Rust staticlib
# holding the vendored upstream stencilcraft core crates plus the C ABI bridge.
set(STENCILCRAFT_BRIDGE ${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/libstencilcraft_bridge.a)

add_library(stencilcraft SHARED napi_init.cpp)
target_link_libraries(stencilcraft PUBLIC
    ${STENCILCRAFT_BRIDGE}
    libace_napi.z.so
    libhilog_ndk.z.so
    libc++_shared.so
    dl
    m)
