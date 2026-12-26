#include "napi/native_api.h"
#include <mutex>
#include <string>
#include <thread>
#include <chrono>

// C ABI exported by the Rust bridge crate craftanything-ai-ohos-bridge (vendored upstream
// craft-anything-ai: config, keys, ureq+rustls HTTP backends, AiHub, agent loop).
extern "C" {
char *caai_version(void);
char *caai_config_save(const char *body);
char *caai_list_models(const char *body);
char *caai_test_backend(const char *body);
char *caai_check_reachability(const char *body);
char *caai_prompt_start(const char *body);
char *caai_prompt_poll(void);
char *caai_prompt_stop(void);
char *caai_reset(void);
void caai_free_string(char *s);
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
        caai_free_string(raw);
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

static long long NowMs() {
    using namespace std::chrono;
    return duration_cast<milliseconds>(steady_clock::now().time_since_epoch()).count();
}

static std::string JsonEsc(const std::string &s) {
    std::string out;
    out.reserve(s.size() + 16);
    for (unsigned char c : s) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) {
                    static const char *hex = "0123456789abcdef";
                    out += "\\u00";
                    out += hex[(c >> 4) & 0xf];
                    out += hex[c & 0xf];
                } else {
                    out += static_cast<char>(c);
                }
        }
    }
    return out;
}

namespace {

using RustFn = char *(*)(const char *);

struct JobState {
    std::mutex mu;
    bool busy = false;
    bool done = true;
    std::string op;
    std::string result;
    std::string error;
    long long started_ms = 0;
    long long elapsed_ms = 0;
    unsigned long long seq = 0;
};

JobState &Job() {
    static JobState job;
    return job;
}

RustFn FnForOp(const std::string &op) {
    if (op == "test") return caai_test_backend;
    if (op == "models") return caai_list_models;
    if (op == "reach") return caai_check_reachability;
    if (op == "prompt") return caai_prompt_start;
    return nullptr;
}

}  // namespace

static napi_value Version(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, caai_version());
}

static napi_value SaveConfig(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string body = argc > 0 ? ArgString(env, args[0]) : std::string();
    return TakeResult(env, caai_config_save(body.c_str()));
}

// startJob(op, bodyJson): runs the blocking upstream AiHub helper (test_backend, list_models,
// check_reachability) or prompt_start on a std::thread, leaving the ArkUI thread free; poll()
// returns the job result and the upstream agent-loop events.
static napi_value StartJob(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    std::string op = argc > 0 ? ArgString(env, args[0]) : std::string();
    std::string body = argc > 1 ? ArgString(env, args[1]) : std::string();
    RustFn fn = FnForOp(op);
    if (fn == nullptr) {
        return TakeStd(env, std::string("{\"ok\":false,\"error\":\"unknown job op: ") + JsonEsc(op) + "\"}");
    }
    JobState &job = Job();
    {
        std::lock_guard<std::mutex> lk(job.mu);
        if (job.busy) {
            return TakeStd(env, std::string("{\"ok\":false,\"error\":\"a job is already running\",\"op\":\"") + JsonEsc(job.op) + "\"}");
        }
        job.busy = true;
        job.done = false;
        job.op = op;
        job.result.clear();
        job.error.clear();
        job.started_ms = NowMs();
        job.elapsed_ms = 0;
        job.seq++;
    }
    try {
        std::thread worker([fn, body, &job]() {
            char *raw = fn(body.c_str());
            std::string res = raw ? raw : "";
            if (raw) {
                caai_free_string(raw);
            }
            std::lock_guard<std::mutex> lk(job.mu);
            job.result = res;
            job.busy = false;
            job.done = true;
            job.elapsed_ms = NowMs() - job.started_ms;
        });
        worker.detach();
    } catch (...) {
        std::lock_guard<std::mutex> lk(job.mu);
        job.busy = false;
        job.done = true;
        job.error = "could not start worker thread";
        job.elapsed_ms = NowMs() - job.started_ms;
        return TakeStd(env, "{\"ok\":false,\"error\":\"could not start worker thread\"}");
    }
    return TakeStd(env, std::string("{\"ok\":true,\"started\":true,\"op\":\"") + JsonEsc(op) + "\"}");
}

static napi_value Poll(napi_env env, napi_callback_info info) {
    (void)info;
    char *chatRaw = caai_prompt_poll();
    std::string chat = chatRaw ? chatRaw : "{\"ok\":true,\"active\":false,\"busy\":false}";
    if (chatRaw) {
        caai_free_string(chatRaw);
    }
    JobState &job = Job();
    std::string jobJson;
    {
        std::lock_guard<std::mutex> lk(job.mu);
        long long elapsed = job.busy ? (NowMs() - job.started_ms) : job.elapsed_ms;
        jobJson = "{\"op\":\"" + JsonEsc(job.op) + "\",\"busy\":" + (job.busy ? "true" : "false") +
                  ",\"done\":" + (job.done ? "true" : "false") +
                  ",\"elapsed_ms\":" + std::to_string(elapsed) +
                  ",\"seq\":" + std::to_string(job.seq) +
                  ",\"result\":\"" + JsonEsc(job.result) + "\",\"error\":\"" + JsonEsc(job.error) + "\"}";
    }
    std::string out = "{\"ok\":true,\"job\":" + jobJson + ",\"chat\":" + chat + "}";
    return TakeStd(env, out);
}

static napi_value Stop(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, caai_prompt_stop());
}

static napi_value Reset(napi_env env, napi_callback_info info) {
    (void)info;
    return TakeResult(env, caai_reset());
}

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"version", nullptr, Version, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"saveConfig", nullptr, SaveConfig, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"startJob", nullptr, StartJob, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"poll", nullptr, Poll, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"stop", nullptr, Stop, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"reset", nullptr, Reset, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module craftanythingAiModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "craftanything_ai",
    .nm_priv = ((void *)0),
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterCraftanythingAiModule(void) {
    napi_module_register(&craftanythingAiModule);
}
