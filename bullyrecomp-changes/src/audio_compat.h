#pragma once
#include <rex/audio/sdl/sdl_audio_system.h>

// The SDK's SubmitFrame asserts a driver exists, but a queued callback may
// finish after UnregisterClient has cleared that slot. Check under the same
// critical region used by registration and teardown before dereferencing it.
class BullyAudioSystem : public rex::audio::sdl::SDLAudioSystem {
 public:
  using SDLAudioSystem::SDLAudioSystem;
  bool SubmitFrameIfActive(size_t index, uint32_t samples);

  // Without a sound device (none there, or Windows refuses to open it) the SDK reports an error, and the game's
  // sound engine crashes on it a few seconds later (sub_82854F70, a read of address 0). The game gets a silent
  // driver instead, which goes on trying to open the real one.
  rex::X_STATUS CreateDriver(size_t index, rex::thread::Semaphore* semaphore,
                             rex::audio::AudioDriver** out_driver) override;
  void DestroyDriver(rex::audio::AudioDriver* driver) override;
};
