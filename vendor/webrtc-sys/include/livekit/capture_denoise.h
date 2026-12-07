// Patch do Call (cancelamento de ruído): o APM é montado com um processamento de pós-captura,
// que passa cada quadro de 10 ms a 48 kHz pelo RNNoise (em Rust, src/capture_denoise.rs) quando o
// modo Avançado está ligado. Roda depois do cancelamento de eco e antes do Opus.

#pragma once

#include <memory>

#include "api/audio/audio_processing.h"

namespace livekit_ffi {

// O construtor do APM que o PeerConnectionFactory usa: o padrão do WebRTC com o gancho, e guarda
// o APM montado para set_noise_suppression.
std::unique_ptr<webrtc::AudioProcessingBuilderInterface> create_call_apm_builder();

// Liga ou desliga a supressão de ruído clássica do APM, ao vivo. O WebRTC regrava a configuração
// quando publica o microfone: chame de novo depois disso.
void set_noise_suppression(bool enabled);

}  // namespace livekit_ffi
