cmake_minimum_required(VERSION 3.5.0)
project(craftanything_ai)
set(NATIVERENDER_ROOT_PATH ${CMAKE_CURRENT_SOURCE_DIR})
include_directories(${NATIVERENDER_ROOT_PATH} ${NATIVERENDER_ROOT_PATH}/include)

# libcraftanything_ai_bridge.a is the cross-compiled (aarch64-unknown-linux-ohos) Rust staticlib
# holding the vendored upstream craft-anything-ai pipeline (config, keys, ureq+rustls HTTP
# backends, AiHub and the agent loop) plus the C ABI bridge.
set(CRAFTANYTHING_AI_BRIDGE ${CMAKE_CURRENT_SOURCE_DIR}/prebuilt/libcraftanything_ai_bridge.a)

add_library(craftanything_ai SHARED napi_init.cpp)
target_link_libraries(craftanything_ai PUBLIC
    ${CRAFTANYTHING_AI_BRIDGE}
    libace_napi.z.so
    libhilog_ndk.z.so
    libc++_shared.so
    dl
    m)
