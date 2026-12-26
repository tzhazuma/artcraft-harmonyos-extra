#ifndef LOOPCRAFT_OHAUDIO_PLAYER_H
#define LOOPCRAFT_OHAUDIO_PLAYER_H

#include <cstdint>
#include <string>

namespace loopaudio {

// Start streaming the interleaved s16le PCM file through an OHAudio renderer
// (libohaudio.so, AUDIOSTREAM_USAGE_MUSIC) in an audio-service callback that loops the file.
std::string Start(const std::string &pcmPath, int32_t sampleRate, int32_t channels);

// Stop and release the renderer; the PCM buffer is released.
std::string Stop();

// JSON status: state, playing, device/callback frame counters from OHAudio, loops, error.
std::string Status();

}  // namespace loopaudio

#endif
