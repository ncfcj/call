// Patch do Call (cancelamento de ruído). Veja include/livekit/capture_denoise.h.

#include "livekit/capture_denoise.h"

#include <atomic>
#include <cstring>
#include <mutex>
#include <string>

#include "api/audio/builtin_audio_processing_builder.h"
#include "api/scoped_refptr.h"
#include "modules/audio_processing/audio_buffer.h"
#include "rust/cxx.h"
#include "webrtc-sys/src/capture_denoise.rs.h"

namespace livekit_ffi {

namespace {

constexpr size_t kFrame = 480;  // 10 ms a 48 kHz, o quadro do RNNoise

std::atomic<bool> g_noise_suppression{true};
std::mutex g_apm_mutex;
webrtc::scoped_refptr<webrtc::AudioProcessing> g_apm;

void apply_noise_suppression(webrtc::AudioProcessing* apm, bool enabled) {
  webrtc::AudioProcessing::Config config = apm->GetConfig();
  if (config.noise_suppression.enabled != enabled) {
    config.noise_suppression.enabled = enabled;
    apm->ApplyConfig(config);
  }
}

// Na thread de áudio: o quadro já sem eco vai para o Rust, que decide se filtra.
class DenoiseProcessing : public webrtc::CustomProcessing {
 public:
  void Initialize(int, int) override {}

  void Process(webrtc::AudioBuffer* audio) override {
    // Outra taxa (o APM processando abaixo de 48 kHz) passa sem filtro.
    if (audio->num_channels() == 0 || audio->num_frames() != kFrame) {
      return;
    }
    float* const* channels = audio->channels();
    capture_denoise_process(rust::Slice<float>(channels[0], kFrame));
    for (size_t ch = 1; ch < audio->num_channels(); ++ch) {
      std::memcpy(channels[ch], channels[0], kFrame * sizeof(float));
    }
  }

  std::string ToString() const override { return "CallDenoise"; }

  void SetRuntimeSetting(webrtc::AudioProcessing::RuntimeSetting) override {}
};

class CallApmBuilder : public webrtc::AudioProcessingBuilderInterface {
 public:
  webrtc::scoped_refptr<webrtc::AudioProcessing> Build(
      const webrtc::Environment& env) override {
    // O padrão deste libwebrtc processa a 32 kHz, e o RNNoise só trata quadros de 48 kHz.
    webrtc::AudioProcessing::Config config;
    config.pipeline.maximum_internal_processing_rate = 48000;
    auto apm = webrtc::BuiltinAudioProcessingBuilder(config)
                   .SetCapturePostProcessing(std::make_unique<DenoiseProcessing>())
                   .Build(env);
    if (apm) {
      std::lock_guard<std::mutex> lock(g_apm_mutex);
      g_apm = apm;
      apply_noise_suppression(apm.get(), g_noise_suppression.load());
    }
    return apm;
  }
};

}  // namespace

std::unique_ptr<webrtc::AudioProcessingBuilderInterface> create_call_apm_builder() {
  return std::make_unique<CallApmBuilder>();
}

void set_noise_suppression(bool enabled) {
  g_noise_suppression.store(enabled);
  std::lock_guard<std::mutex> lock(g_apm_mutex);
  if (g_apm) {
    apply_noise_suppression(g_apm.get(), enabled);
  }
}

}  // namespace livekit_ffi
