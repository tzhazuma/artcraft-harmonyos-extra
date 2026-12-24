#include "napi/native_api.h"
#include <string>

// C ABI exported by the Rust bridge crate mailcraft-ohos-bridge (vendored upstream mailcraft-mime).
extern "C" {
char *mc_version(void);
char *mc_samples(void);
char *mc_inspect(const char *raw);
char *mc_attachment(const char *raw, int32_t index, const char *path);
char *mc_compose(const char *to, const char *cc, const char *subject, const char *body, const char *att_name, const char *att_b64);
char *mc_match(const char *raw, const char *query, const char *scope);
char *mc_save_text(const char *path, const char *content);
void mc_free_string(char *s);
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
        mc_free_string(raw);
    }
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, mc_version());
}

static napi_value Samples(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, mc_samples());
}

static napi_value Inspect(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, mc_inspect(a0.c_str()));
}

static napi_value Attachment(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value args[3] = {nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    int32_t a1 = 0;
    if (argc > 1) { napi_get_value_int32(env, args[1], &a1); }
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    return TakeResult(env, mc_attachment(a0.c_str(), a1, a2.c_str()));
}

static napi_value Compose(napi_env env, napi_callback_info info) {
    size_t argc = 6;
    napi_value args[6] = {nullptr, nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    std::string a3 = argc > 3 ? ArgString(env, args[3]) : std::string();
    std::string a4 = argc > 4 ? ArgString(env, args[4]) : std::string();
    std::string a5 = argc > 5 ? ArgString(env, args[5]) : std::string();
    return TakeResult(env, mc_compose(a0.c_str(), a1.c_str(), a2.c_str(), a3.c_str(), a4.c_str(), a5.c_str()));
}

static napi_value Match(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value args[3] = {nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    return TakeResult(env, mc_match(a0.c_str(), a1.c_str(), a2.c_str()));
}

static napi_value SaveText(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    return TakeResult(env, mc_save_text(a0.c_str(), a1.c_str()));
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"samples", nullptr, Samples, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"inspect", nullptr, Inspect, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"attachment", nullptr, Attachment, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"compose", nullptr, Compose, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"match", nullptr, Match, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"saveText", nullptr, SaveText, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module mailcraftModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "mailcraft",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterMailcraftModule(void) {
    napi_module_register(&mailcraftModule);
}
