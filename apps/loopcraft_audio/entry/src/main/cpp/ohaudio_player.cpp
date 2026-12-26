#include "ohaudio_player.h"

#include <ohaudio/native_audiorenderer.h>
#include <ohaudio/native_audiostream_base.h>
#include <ohaudio/native_audiostreambuilder.h>

#include <atomic>
#include <cstring>
#include <fstream>
#include <mutex>
#include <vector>

namespace loopaudio {
namespace {

struct PlayerState {
    std::mutex mu;
    OH_AudioRenderer *renderer = nullptr;
    std::vector<int16_t> pcm;
    size_t posBytes = 0;
    size_t totalBytes = 0;
    int32_t sampleRate = 44100;
    int32_t channels = 2;
    std::atomic<int64_t> callbackFrames{0};
    std::atomic<int64_t> callbackCalls{0};
    std::atomic<int64_t> loops{0};
    std::atomic<bool> playing{false};
    std::string state = "stopped";
    std::string error;
    std::string pcmPath;
};

PlayerState &P() {
    static PlayerState state;
    return state;
}

std::string Esc(const std::string &s) {
    std::string out;
    out.reserve(s.size() + 8);
    for (char c : s) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (static_cast<unsigned char>(c) < 0x20) {
                    out += ' ';
                } else {
                    out += c;
                }
        }
    }
    return out;
}

const char *ResultName(OH_AudioStream_Result r) {
    switch (r) {
        case AUDIOSTREAM_SUCCESS: return "success";
        case AUDIOSTREAM_ERROR_INVALID_PARAM: return "invalid_param";
        case AUDIOSTREAM_ERROR_ILLEGAL_STATE: return "illegal_state";
        case AUDIOSTREAM_ERROR_SYSTEM: return "system_error";
        default: return "unknown_result";
    }
}

std::string ErrorJson(const std::string &where, OH_AudioStream_Result r) {
    std::string msg = where + " failed: " + ResultName(r) + " (" + std::to_string(static_cast<int>(r)) + ")";
    return "{\"ok\":false,\"error\":\"" + Esc(msg) + "\",\"code\":" + std::to_string(static_cast<int>(r)) + "}";
}

int32_t OnWriteData(OH_AudioRenderer *renderer, void *userData, void *buffer, int32_t length) {
    (void)renderer;
    (void)userData;
    if (buffer == nullptr || length <= 0) {
        return 0;
    }
    std::memset(buffer, 0, static_cast<size_t>(length));
    PlayerState &p = P();
    std::lock_guard<std::mutex> lk(p.mu);
    if (p.pcm.empty() || p.totalBytes == 0 || p.channels <= 0) {
        return 0;
    }
    const size_t frameBytes = static_cast<size_t>(p.channels) * sizeof(int16_t);
    const size_t bytes = static_cast<size_t>(length);
    const uint8_t *src = reinterpret_cast<const uint8_t *>(p.pcm.data());
    uint8_t *dst = static_cast<uint8_t *>(buffer);
    size_t done = 0;
    while (done < bytes) {
        if (p.posBytes >= p.totalBytes) {
            p.posBytes = 0;
            p.loops.fetch_add(1, std::memory_order_relaxed);
        }
        size_t remain = p.totalBytes - p.posBytes;
        size_t chunk = bytes - done;
        if (chunk > remain) {
            chunk = remain;
        }
        chunk -= chunk % frameBytes;
        if (chunk == 0) {
            p.posBytes = 0;
            if (remain < frameBytes) {
                break;
            }
            continue;
        }
        std::memcpy(dst + done, src + p.posBytes, chunk);
        p.posBytes += chunk;
        done += chunk;
    }
    p.callbackFrames.fetch_add(static_cast<int64_t>(done / frameBytes), std::memory_order_relaxed);
    p.callbackCalls.fetch_add(1, std::memory_order_relaxed);
    return 0;
}

int32_t OnStreamEvent(OH_AudioRenderer *renderer, void *userData, OH_AudioStream_Event event) {
    (void)renderer;
    (void)userData;
    (void)event;
    return 0;
}

int32_t OnInterruptEvent(OH_AudioRenderer *renderer, void *userData, OH_AudioInterrupt_ForceType type,
                         OH_AudioInterrupt_Hint hint) {
    (void)renderer;
    (void)userData;
    (void)type;
    (void)hint;
    return 0;
}

int32_t OnError(OH_AudioRenderer *renderer, void *userData, OH_AudioStream_Result error) {
    (void)renderer;
    (void)userData;
    PlayerState &p = P();
    std::lock_guard<std::mutex> lk(p.mu);
    p.state = "error";
    p.error = std::string("OHAudio renderer error: ") + ResultName(error);
    p.playing.store(false, std::memory_order_relaxed);
    return 0;
}

OH_AudioRenderer_Callbacks gCallbacks = {
    OnWriteData,
    OnStreamEvent,
    OnInterruptEvent,
    OnError,
};

}  // namespace

std::string Start(const std::string &pcmPath, int32_t sampleRate, int32_t channels) {
    Stop();
    if (pcmPath.empty()) {
        return "{\"ok\":false,\"error\":\"pcm path is empty\"}";
    }
    if (sampleRate < 8000 || sampleRate > 192000) {
        sampleRate = 44100;
    }
    if (channels != 1 && channels != 2) {
        channels = 2;
    }
    std::ifstream f(pcmPath, std::ios::binary | std::ios::ate);
    if (!f) {
        return "{\"ok\":false,\"error\":\"cannot open PCM file: " + Esc(pcmPath) + "\"}";
    }
    const std::streamsize size = f.tellg();
    const size_t frameBytes = static_cast<size_t>(channels) * sizeof(int16_t);
    if (size <= 0 || (static_cast<size_t>(size) % frameBytes) != 0) {
        return "{\"ok\":false,\"error\":\"PCM file is empty or not frame-aligned\"}";
    }
    f.seekg(0, std::ios::beg);
    std::vector<int16_t> pcm(static_cast<size_t>(size) / sizeof(int16_t));
    if (!f.read(reinterpret_cast<char *>(pcm.data()), size)) {
        return "{\"ok\":false,\"error\":\"cannot read PCM file\"}";
    }
    PlayerState &p = P();
    {
        std::lock_guard<std::mutex> lk(p.mu);
        p.pcm = std::move(pcm);
        p.totalBytes = static_cast<size_t>(size);
        p.posBytes = 0;
        p.sampleRate = sampleRate;
        p.channels = channels;
        p.pcmPath = pcmPath;
        p.error.clear();
        p.state = "starting";
        p.callbackFrames.store(0, std::memory_order_relaxed);
        p.callbackCalls.store(0, std::memory_order_relaxed);
        p.loops.store(0, std::memory_order_relaxed);
        p.playing.store(false, std::memory_order_relaxed);
    }

    OH_AudioStreamBuilder *builder = nullptr;
    OH_AudioStream_Result r = OH_AudioStreamBuilder_Create(&builder, AUDIOSTREAM_TYPE_RENDERER);
    if (r != AUDIOSTREAM_SUCCESS || builder == nullptr) {
        std::lock_guard<std::mutex> lk(p.mu);
        p.pcm.clear();
        p.totalBytes = 0;
        p.state = "error";
        p.error = std::string("OH_AudioStreamBuilder_Create failed: ") + ResultName(r);
        return ErrorJson("OH_AudioStreamBuilder_Create", r);
    }
    auto fail = [&](const char *what, OH_AudioStream_Result res) {
        if (builder != nullptr) {
            OH_AudioStreamBuilder_Destroy(builder);
        }
        std::lock_guard<std::mutex> lk(p.mu);
        p.pcm.clear();
        p.totalBytes = 0;
        p.state = "error";
        p.error = std::string(what) + " failed: " + ResultName(res);
        return ErrorJson(what, res);
    };
    if ((r = OH_AudioStreamBuilder_SetSamplingRate(builder, sampleRate)) != AUDIOSTREAM_SUCCESS) return fail("SetSamplingRate", r);
    if ((r = OH_AudioStreamBuilder_SetChannelCount(builder, channels)) != AUDIOSTREAM_SUCCESS) return fail("SetChannelCount", r);
    if ((r = OH_AudioStreamBuilder_SetSampleFormat(builder, AUDIOSTREAM_SAMPLE_S16LE)) != AUDIOSTREAM_SUCCESS) return fail("SetSampleFormat", r);
    if ((r = OH_AudioStreamBuilder_SetEncodingType(builder, AUDIOSTREAM_ENCODING_TYPE_RAW)) != AUDIOSTREAM_SUCCESS) return fail("SetEncodingType", r);
    if ((r = OH_AudioStreamBuilder_SetLatencyMode(builder, AUDIOSTREAM_LATENCY_MODE_NORMAL)) != AUDIOSTREAM_SUCCESS) return fail("SetLatencyMode", r);
    if ((r = OH_AudioStreamBuilder_SetRendererInfo(builder, AUDIOSTREAM_USAGE_MUSIC)) != AUDIOSTREAM_SUCCESS) return fail("SetRendererInfo", r);
    if ((r = OH_AudioStreamBuilder_SetRendererCallback(builder, gCallbacks, nullptr)) != AUDIOSTREAM_SUCCESS) return fail("SetRendererCallback", r);

    OH_AudioRenderer *renderer = nullptr;
    r = OH_AudioStreamBuilder_GenerateRenderer(builder, &renderer);
    OH_AudioStreamBuilder_Destroy(builder);
    builder = nullptr;
    if (r != AUDIOSTREAM_SUCCESS || renderer == nullptr) {
        std::lock_guard<std::mutex> lk(p.mu);
        p.pcm.clear();
        p.totalBytes = 0;
        p.state = "error";
        p.error = std::string("GenerateRenderer failed: ") + ResultName(r);
        return ErrorJson("GenerateRenderer", r);
    }
    {
        std::lock_guard<std::mutex> lk(p.mu);
        p.renderer = renderer;
    }
    r = OH_AudioRenderer_Start(renderer);
    if (r != AUDIOSTREAM_SUCCESS) {
        OH_AudioRenderer_Release(renderer);
        std::lock_guard<std::mutex> lk(p.mu);
        p.renderer = nullptr;
        p.pcm.clear();
        p.totalBytes = 0;
        p.state = "error";
        p.error = std::string("OH_AudioRenderer_Start failed: ") + ResultName(r);
        return ErrorJson("OH_AudioRenderer_Start", r);
    }
    {
        std::lock_guard<std::mutex> lk(p.mu);
        p.state = "playing";
        p.error.clear();
        p.playing.store(true, std::memory_order_relaxed);
        const size_t totalFrames = p.totalBytes / frameBytes;
        const double duration = static_cast<double>(totalFrames) / static_cast<double>(sampleRate);
        return "{\"ok\":true,\"state\":\"playing\",\"sample_rate\":" + std::to_string(sampleRate) +
               ",\"channels\":" + std::to_string(channels) +
               ",\"total_frames\":" + std::to_string(totalFrames) +
               ",\"pcm_bytes\":" + std::to_string(p.totalBytes) +
               ",\"duration_secs\":" + std::to_string(duration) +
               ",\"pcm_path\":\"" + Esc(p.pcmPath) + "\"}";
    }
}

std::string Stop() {
    PlayerState &p = P();
    OH_AudioRenderer *renderer = nullptr;
    {
        std::lock_guard<std::mutex> lk(p.mu);
        renderer = p.renderer;
        p.renderer = nullptr;
        p.playing.store(false, std::memory_order_relaxed);
        p.state = "stopping";
    }
    if (renderer != nullptr) {
        OH_AudioRenderer_Stop(renderer);
        OH_AudioRenderer_Flush(renderer);
        OH_AudioRenderer_Release(renderer);
    }
    std::lock_guard<std::mutex> lk(p.mu);
    p.pcm.clear();
    p.totalBytes = 0;
    p.posBytes = 0;
    p.state = "stopped";
    return "{\"ok\":true,\"state\":\"stopped\",\"callback_frames\":" +
           std::to_string(p.callbackFrames.load(std::memory_order_relaxed)) +
           ",\"loops\":" + std::to_string(p.loops.load(std::memory_order_relaxed)) + "}";
}

std::string Status() {
    PlayerState &p = P();
    std::lock_guard<std::mutex> lk(p.mu);
    int64_t deviceFrames = 0;
    bool gotDevice = false;
    if (p.renderer != nullptr) {
        if (OH_AudioRenderer_GetFramesWritten(p.renderer, &deviceFrames) == AUDIOSTREAM_SUCCESS) {
            gotDevice = true;
        }
    }
    const int64_t cbFrames = p.callbackFrames.load(std::memory_order_relaxed);
    const int64_t framesPlayed = gotDevice ? deviceFrames : cbFrames;
    const int64_t totalFrames = (p.channels > 0) ? static_cast<int64_t>(p.totalBytes / (static_cast<size_t>(p.channels) * sizeof(int16_t))) : 0;
    const bool playing = p.playing.load(std::memory_order_relaxed);
    return "{\"ok\":true,\"state\":\"" + Esc(p.state) + "\",\"playing\":" + (playing ? "true" : "false") +
           ",\"device_frames\":" + std::to_string(deviceFrames) +
           ",\"device_frames_available\":" + (gotDevice ? "true" : "false") +
           ",\"callback_frames\":" + std::to_string(cbFrames) +
           ",\"callback_calls\":" + std::to_string(p.callbackCalls.load(std::memory_order_relaxed)) +
           ",\"frames_played\":" + std::to_string(framesPlayed) +
           ",\"total_frames\":" + std::to_string(totalFrames) +
           ",\"loops\":" + std::to_string(p.loops.load(std::memory_order_relaxed)) +
           ",\"sample_rate\":" + std::to_string(p.sampleRate) +
           ",\"channels\":" + std::to_string(p.channels) +
           ",\"pcm_path\":\"" + Esc(p.pcmPath) + "\"" +
           ",\"error\":\"" + Esc(p.error) + "\"}";
}

}  // namespace loopaudio
