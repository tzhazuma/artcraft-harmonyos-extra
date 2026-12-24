#include "napi/native_api.h"
#include <string>

// C ABI exported by the Rust bridge crate deckcraft-ohos-bridge (vendored upstream deckcraft-model).
extern "C" {
char *dkc_version(void);
char *dkc_reset(void);
char *dkc_scene(void);
char *dkc_add_slide(const char *layout);
char *dkc_dup_slide(int32_t index);
char *dkc_del_slide(int32_t index);
char *dkc_move_slide(int32_t index, int32_t delta);
char *dkc_add_shape(int32_t slide_index, const char *kind, double x, double y, double w, double h, int32_t r, int32_t g, int32_t b, const char *text);
char *dkc_set_text(int32_t slide_index, int32_t shape_id, const char *text);
char *dkc_style_text(int32_t slide_index, int32_t shape_id, double size, int32_t bold, int32_t italic, int32_t underline, int32_t r, int32_t g, int32_t b);
char *dkc_set_theme(const char *name);
char *dkc_save(const char *path);
char *dkc_load(const char *path);
void dkc_free_string(char *s);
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
        dkc_free_string(raw);
    }
    napi_value out = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &out);
    return out;
}

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, dkc_version());
}

static napi_value Reset(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, dkc_reset());
}

static napi_value Scene(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, dkc_scene());
}

static napi_value AddSlide(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, dkc_add_slide(a0.c_str()));
}

static napi_value DupSlide(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    return TakeResult(env, dkc_dup_slide(a0));
}

static napi_value DelSlide(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    return TakeResult(env, dkc_del_slide(a0));
}

static napi_value MoveSlide(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    int32_t a1 = argc > 1 ? ArgI32(env, args[1]) : 0;
    return TakeResult(env, dkc_move_slide(a0, a1));
}

static napi_value AddShape(napi_env env, napi_callback_info info) {
    size_t argc = 10;
    napi_value args[10] = {nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    std::string a1 = argc > 1 ? ArgString(env, args[1]) : std::string();
    double a2 = argc > 2 ? ArgNum(env, args[2]) : 0;
    double a3 = argc > 3 ? ArgNum(env, args[3]) : 0;
    double a4 = argc > 4 ? ArgNum(env, args[4]) : 100;
    double a5 = argc > 5 ? ArgNum(env, args[5]) : 60;
    int32_t a6 = argc > 6 ? ArgI32(env, args[6]) : 0;
    int32_t a7 = argc > 7 ? ArgI32(env, args[7]) : 0;
    int32_t a8 = argc > 8 ? ArgI32(env, args[8]) : 0;
    std::string a9 = argc > 9 ? ArgString(env, args[9]) : std::string();
    return TakeResult(env, dkc_add_shape(a0, a1.c_str(), a2, a3, a4, a5, a6, a7, a8, a9.c_str()));
}

static napi_value SetText(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value args[3] = {nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    int32_t a1 = argc > 1 ? ArgI32(env, args[1]) : 0;
    std::string a2 = argc > 2 ? ArgString(env, args[2]) : std::string();
    return TakeResult(env, dkc_set_text(a0, a1, a2.c_str()));
}

static napi_value StyleText(napi_env env, napi_callback_info info) {
    size_t argc = 9;
    napi_value args[9] = {nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    int32_t a0 = argc > 0 ? ArgI32(env, args[0]) : 0;
    int32_t a1 = argc > 1 ? ArgI32(env, args[1]) : 0;
    double a2 = argc > 2 ? ArgNum(env, args[2]) : 0;
    int32_t a3 = argc > 3 ? ArgI32(env, args[3]) : 0;
    int32_t a4 = argc > 4 ? ArgI32(env, args[4]) : 0;
    int32_t a5 = argc > 5 ? ArgI32(env, args[5]) : 0;
    int32_t a6 = argc > 6 ? ArgI32(env, args[6]) : 0;
    int32_t a7 = argc > 7 ? ArgI32(env, args[7]) : 0;
    int32_t a8 = argc > 8 ? ArgI32(env, args[8]) : 0;
    return TakeResult(env, dkc_style_text(a0, a1, a2, a3, a4, a5, a6, a7, a8));
}

static napi_value SetTheme(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, dkc_set_theme(a0.c_str()));
}

static napi_value Save(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, dkc_save(a0.c_str()));
}

static napi_value Load(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string a0 = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, dkc_load(a0.c_str()));
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"reset", nullptr, Reset, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"scene", nullptr, Scene, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"addSlide", nullptr, AddSlide, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"dupSlide", nullptr, DupSlide, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"delSlide", nullptr, DelSlide, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"moveSlide", nullptr, MoveSlide, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"addShape", nullptr, AddShape, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setText", nullptr, SetText, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"styleText", nullptr, StyleText, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setTheme", nullptr, SetTheme, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"save", nullptr, Save, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"load", nullptr, Load, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module deckcraftModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "deckcraft",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterDeckcraftModule(void) {
    napi_module_register(&deckcraftModule);
}
