cmake_minimum_required(VERSION 3.5.0)
project(wordcraft)
set(NATIVERENDER_ROOT_PATH ${CMAKE_CURRENT_SOURCE_DIR})
include_directories(${NATIVERENDER_ROOT_PATH} ${NATIVERENDER_ROOT_PATH}/include)

# libwordcraft_bridge.a is the cross-compiled (aarch64-unknown-linux-ohos) Rust staticlib
# holding the vendored upstream wordcraft core crates plus the C ABI bridge.
set(WORDCRAFT_BRIDGE ${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/libwordcraft_bridge.a)

add_library(wordcraft SHARED napi_init.cpp)
target_link_libraries(wordcraft PUBLIC
    ${WORDCRAFT_BRIDGE}
    libace_napi.z.so
    libhilog_ndk.z.so
    dl
    m)
