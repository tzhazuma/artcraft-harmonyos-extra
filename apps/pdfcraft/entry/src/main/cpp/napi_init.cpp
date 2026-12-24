#include "napi/native_api.h"
#include <string>

// C ABI exported by the Rust bridge crate wordcraft-ohos-bridge (vendored upstream core).
extern "C" {
char *wc_version(void);
char *wc_new_doc(void);
char *wc_outline(const char *);
char *wc_set_style(const char *, int32_t, const char *);
char *wc_format(const char *, int32_t, int32_t, int32_t, int32_t);
char *wc_align(const char *, int32_t, const char *);
char *wc_insert(const char *, int32_t, const char *, const char *);
char *wc_delete(const char *, int32_t);
char *wc_search(const char *, const char *);
char *wc_save(const char *, const char *);
char *wc_load(const char *);
void wc_free_string(char *s);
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
        wc_free_string(raw);
    }
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, wc_version());
}

static napi_value NewDoc(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, wc_new_doc());
}

static napi_value Outline(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, wc_outline(a0.c_str()));
}

static napi_value SetStyle(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value args[3] = {nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    int32_t a1 = 0;
    if (argc > 1) { napi_get_value_int32(env, args[1], &a1); }
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    return TakeResult(env, wc_set_style(a0.c_str(), a1, a2.c_str()));
}

static napi_value Format(napi_env env, napi_callback_info info) {
    size_t argc = 5;
    napi_value args[5] = {nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    int32_t a1 = 0;
    if (argc > 1) { napi_get_value_int32(env, args[1], &a1); }
    int32_t a2 = 0;
    if (argc > 2) { napi_get_value_int32(env, args[2], &a2); }
    int32_t a3 = 0;
    if (argc > 3) { napi_get_value_int32(env, args[3], &a3); }
    int32_t a4 = 0;
    if (argc > 4) { napi_get_value_int32(env, args[4], &a4); }
    return TakeResult(env, wc_format(a0.c_str(), a1, a2, a3, a4));
}

static napi_value Align(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value args[3] = {nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    int32_t a1 = 0;
    if (argc > 1) { napi_get_value_int32(env, args[1], &a1); }
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    return TakeResult(env, wc_align(a0.c_str(), a1, a2.c_str()));
}

static napi_value Insert(napi_env env, napi_callback_info info) {
    size_t argc = 4;
    napi_value args[4] = {nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    int32_t a1 = 0;
    if (argc > 1) { napi_get_value_int32(env, args[1], &a1); }
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    std::string a3 = argc > 3 ? ArgString(env, args[3]) : std::string();
    return TakeResult(env, wc_insert(a0.c_str(), a1, a2.c_str(), a3.c_str()));
}

static napi_value DeleteBlock(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    int32_t a1 = 0;
    if (argc > 1) { napi_get_value_int32(env, args[1], &a1); }
    return TakeResult(env, wc_delete(a0.c_str(), a1));
}

static napi_value Search(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    return TakeResult(env, wc_search(a0.c_str(), a1.c_str()));
}

static napi_value Save(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    return TakeResult(env, wc_save(a0.c_str(), a1.c_str()));
}

static napi_value Load(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, wc_load(a0.c_str()));
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"newDoc", nullptr, NewDoc, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"outline", nullptr, Outline, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setStyle", nullptr, SetStyle, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"format", nullptr, Format, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"align", nullptr, Align, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"insert", nullptr, Insert, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"deleteBlock", nullptr, DeleteBlock, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"search", nullptr, Search, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"save", nullptr, Save, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"load", nullptr, Load, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module wordcraftModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "wordcraft",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterWordcraftModule(void) {
    napi_module_register(&wordcraftModule);
}
