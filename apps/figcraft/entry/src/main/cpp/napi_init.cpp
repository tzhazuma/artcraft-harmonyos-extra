#include "napi/native_api.h"
#include <string>

// C ABI exported by the Rust bridge crate figcraft-ohos-bridge (vendored upstream figcraft-doc / figcraft-layout).
extern "C" {
char *fig_version(void);
char *fig_reset(void);
char *fig_scene(void);
char *fig_add(int64_t parent, const char *kind, const char *name, double x, double y, double w, double h);
char *fig_set_geom(int64_t id, double x, double y, double w, double h);
char *fig_set_style(int64_t id, double opacity, double corner, int32_t r, int32_t g, int32_t b);
char *fig_set_text(int64_t id, const char *text);
char *fig_set_layout(int64_t id, int32_t enabled, const char *mode, double gap, double padding);
char *fig_set_sizing(int64_t id, const char *h_mode, const char *v_mode);
char *fig_delete(int64_t id);
char *fig_layout(void);
char *fig_export_json(void);
char *fig_save(const char *path);
char *fig_load(const char *path);
void fig_free_string(char *s);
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

static int64_t ArgI64(napi_env env, napi_value v) {
    int64_t out = 0;
    if (napi_get_value_int64(env, v, &out) != napi_ok) {
        return 0;
    }
    return out;
}

static int32_t ArgI32(napi_env env, napi_value v) {
    int32_t out = 0;
    if (napi_get_value_int32(env, v, &out) != napi_ok) {
        return 0;
    }
    return out;
}

static double ArgNum(napi_env env, napi_value v) {
    double out = 0;
    if (napi_get_value_double(env, v, &out) != napi_ok) {
        return 0;
    }
    return out;
}

static napi_value TakeResult(napi_env env, char *raw) {
    std::string s = raw ? raw : "";
    if (raw) {
        fig_free_string(raw);
    }
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, fig_version());
}

static napi_value Reset(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, fig_reset());
}

static napi_value Scene(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, fig_scene());
}

static napi_value Add(napi_env env, napi_callback_info info) {
    size_t argc = 7;
    napi_value args[7] = {nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int64_t a0 = argc > 0 ? ArgI64(env, args[0]) : -1;
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    double a3 = argc > 3 ? ArgNum(env, args[3]) : 0;
    double a4 = argc > 4 ? ArgNum(env, args[4]) : 0;
    double a5 = argc > 5 ? ArgNum(env, args[5]) : 100;
    double a6 = argc > 6 ? ArgNum(env, args[6]) : 100;
    return TakeResult(env, fig_add(a0, a1.c_str(), a2.c_str(), a3, a4, a5, a6));
}

static napi_value SetGeom(napi_env env, napi_callback_info info) {
    size_t argc = 5;
    napi_value args[5] = {nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int64_t a0 = argc > 0 ? ArgI64(env, args[0]) : 0;
    double a1 = argc > 1 ? ArgNum(env, args[1]) : 0;
    double a2 = argc > 2 ? ArgNum(env, args[2]) : 0;
    double a3 = argc > 3 ? ArgNum(env, args[3]) : 10;
    double a4 = argc > 4 ? ArgNum(env, args[4]) : 10;
    return TakeResult(env, fig_set_geom(a0, a1, a2, a3, a4));
}

static napi_value SetStyle(napi_env env, napi_callback_info info) {
    size_t argc = 6;
    napi_value args[6] = {nullptr, nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int64_t a0 = argc > 0 ? ArgI64(env, args[0]) : 0;
    double a1 = argc > 1 ? ArgNum(env, args[1]) : 1;
    double a2 = argc > 2 ? ArgNum(env, args[2]) : 0;
    int32_t a3 = argc > 3 ? ArgI32(env, args[3]) : 0;
    int32_t a4 = argc > 4 ? ArgI32(env, args[4]) : 0;
    int32_t a5 = argc > 5 ? ArgI32(env, args[5]) : 0;
    return TakeResult(env, fig_set_style(a0, a1, a2, a3, a4, a5));
}

static napi_value SetText(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int64_t a0 = argc > 0 ? ArgI64(env, args[0]) : 0;
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    return TakeResult(env, fig_set_text(a0, a1.c_str()));
}

static napi_value SetLayout(napi_env env, napi_callback_info info) {
    size_t argc = 5;
    napi_value args[5] = {nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int64_t a0 = argc > 0 ? ArgI64(env, args[0]) : 0;
    int32_t a1 = argc > 1 ? ArgI32(env, args[1]) : 1;
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    double a3 = argc > 3 ? ArgNum(env, args[3]) : 0;
    double a4 = argc > 4 ? ArgNum(env, args[4]) : 0;
    return TakeResult(env, fig_set_layout(a0, a1, a2.c_str(), a3, a4));
}

static napi_value SetSizing(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value args[3] = {nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int64_t a0 = argc > 0 ? ArgI64(env, args[0]) : 0;
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    return TakeResult(env, fig_set_sizing(a0, a1.c_str(), a2.c_str()));
}

static napi_value DeleteNode(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int64_t a0 = argc > 0 ? ArgI64(env, args[0]) : 0;
    return TakeResult(env, fig_delete(a0));
}

static napi_value Layout(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, fig_layout());
}

static napi_value ExportJson(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, fig_export_json());
}

static napi_value Save(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, fig_save(a0.c_str()));
}

static napi_value Load(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, fig_load(a0.c_str()));
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"reset", nullptr, Reset, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"scene", nullptr, Scene, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"add", nullptr, Add, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setGeom", nullptr, SetGeom, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setStyle", nullptr, SetStyle, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setText", nullptr, SetText, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setLayout", nullptr, SetLayout, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setSizing", nullptr, SetSizing, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"deleteNode", nullptr, DeleteNode, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"layout", nullptr, Layout, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"exportJson", nullptr, ExportJson, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"save", nullptr, Save, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"load", nullptr, Load, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module figcraftModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "figcraft",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterFigcraftModule(void) {
    napi_module_register(&figcraftModule);
}
