#include "napi/native_api.h"
#include <string>

// C ABI exported by the Rust bridge crate pdfcraft-ohos-bridge (vendored upstream pdfcraft-cos / pdfcraft-model).
extern "C" {
char *pdf_version(void);
char *pdf_demo(int32_t kind);
char *pdf_analyze(void);
char *pdf_page(int32_t page_index);
char *pdf_search(const char *query);
char *pdf_create(const char *title, const char *author, const char *body);
char *pdf_add_page(const char *text);
char *pdf_save(const char *path);
char *pdf_load(const char *path);
void pdf_free_string(char *s);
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

static int32_t ArgI32(napi_env env, napi_value v) {
    int32_t out = 0;
    if (napi_get_value_int32(env, v, &out) != napi_ok) {
        return 0;
    }
    return out;
}

static napi_value TakeResult(napi_env env, char *raw) {
    std::string s = raw ? raw : "";
    if (raw) {
        pdf_free_string(raw);
    }
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, pdf_version());
}

static napi_value Demo(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    return TakeResult(env, pdf_demo(a0));
}

static napi_value Analyze(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, pdf_analyze());
}

static napi_value Page(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    return TakeResult(env, pdf_page(a0));
}

static napi_value Search(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, pdf_search(a0.c_str()));
}

static napi_value Create(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value args[3] = {nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    return TakeResult(env, pdf_create(a0.c_str(), a1.c_str(), a2.c_str()));
}

static napi_value AddPage(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, pdf_add_page(a0.c_str()));
}

static napi_value Save(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, pdf_save(a0.c_str()));
}

static napi_value Load(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, pdf_load(a0.c_str()));
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"demo", nullptr, Demo, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"analyze", nullptr, Analyze, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"page", nullptr, Page, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"search", nullptr, Search, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"create", nullptr, Create, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"addPage", nullptr, AddPage, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"save", nullptr, Save, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"load", nullptr, Load, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module pdfcraftModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "pdfcraft",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterPdfcraftModule(void) {
    napi_module_register(&pdfcraftModule);
}
