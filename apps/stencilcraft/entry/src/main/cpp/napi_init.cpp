#include "napi/native_api.h"
#include <string>

// C ABI exported by the Rust bridge crate stencilcraft-ohos-bridge (vendored upstream
// stencilcraft-geom / stencilcraft-doc / stencilcraft-kerf / stencilcraft-tiling).
extern "C" {
char *sc_version(void);
char *sc_scene(const char *body);
char *sc_export_svg(const char *body);
void sc_free_string(char *s);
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
        sc_free_string(raw);
    }
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, sc_version());
}

static napi_value Scene(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, sc_scene(a0.c_str()));
}

static napi_value ExportSvg(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, sc_export_svg(a0.c_str()));
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"scene", nullptr, Scene, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"exportSvg", nullptr, ExportSvg, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module stencilcraftModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "stencilcraft",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterStencilcraftModule(void) {
    napi_module_register(&stencilcraftModule);
}
