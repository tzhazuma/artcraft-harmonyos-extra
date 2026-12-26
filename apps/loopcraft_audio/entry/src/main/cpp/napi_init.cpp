#include "napi/native_api.h"
#include <string>
#include "ohaudio_player.h"

// C ABI exported by the Rust bridge crate loopcraft-ohos-bridge (vendored upstream
// loopcraft-dsp / loopcraft-project / loopcraft-audio) plus the OHAudio NDK player above.
extern "C" {
char *loop_version(void);
char *loop_render(const char *body);
char *loop_render_pcm(const char *body);
void loop_free_string(char *s);
}

static std::string ArgString(napi_env env, napi_value v) {
    size_t len = 0;
    if (napi_get_value_string_utf8(env, v, nullptr, 0, &len) != napi_ok) {
        return std::string();
    }
    std::string s(len, '\0');
    size_t copied = 0;
    napi_get_value_string_utf8(env, v, &s[0], len, &copied);
    s.resize(copied);
    return s;
}

static napi_value TakeResult(napi_env env, char *raw) {
    std::string s = raw ? raw : "";
    if (raw) {
        loop_free_string(raw);
    }
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value TakeStd(napi_env env, const std::string &s) {
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, loop_version());
}

static napi_value Render(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, loop_render(a0.c_str()));
}

static napi_value RenderPcm(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, loop_render_pcm(a0.c_str()));
}

static napi_value AudioStart(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string path = argc > 0 ? ArgString(env, args[0]) : std::string();
    int32_t sampleRate = 44100;
    if (argc > 1) {
        int32_t v = 0;
        if (napi_get_value_int32(env, args[1], &v) == napi_ok && v > 0) {
            sampleRate = v;
        }
    }
    return TakeStd(env, loopaudio::Start(path, sampleRate, 2));
}

static napi_value AudioStop(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeStd(env, loopaudio::Stop());
}

static napi_value AudioStatus(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeStd(env, loopaudio::Status());
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"render", nullptr, Render, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"renderPcm", nullptr, RenderPcm, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"audioStart", nullptr, AudioStart, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"audioStop", nullptr, AudioStop, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"audioStatus", nullptr, AudioStatus, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module loopcraftAudioModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "loopcraft_audio",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterLoopcraftAudioModule(void) {
    napi_module_register(&loopcraftAudioModule);
}
