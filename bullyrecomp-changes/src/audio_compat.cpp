#include "audio_compat.h"
#include <rex/audio/audio_driver.h>
#include <rex/runtime.h>
#include <rex/ppc.h>

using rex::X_STATUS;

#include <rex/logging.h>

#include <algorithm>
#include <chrono>
#include <condition_variable>
#include <functional>
#include <mutex>
#include <thread>
#include <utility>

namespace {

// Takes the game's sound as fast as a real device would (256 samples at 48 kHz a frame) and throws it away, until
// `open` manages to open the real device; from then on everything goes there.
class SilentUntilOpenDriver : public rex::audio::AudioDriver {
 public:
  using Open = std::function<rex::audio::AudioDriver*()>;
  SilentUntilOpenDriver(rex::memory::Memory* memory, rex::thread::Semaphore* semaphore, Open open)
      : AudioDriver(memory), semaphore_(semaphore), open_(std::move(open)), thread_([this] { Run(); }) {}

  ~SilentUntilOpenDriver() override { Stop(); }

  void SubmitFrame(uint32_t samples) override {
    std::lock_guard guard(mutex_);
    if (real_) {
      real_->SubmitFrame(samples);
    } else {
      ++queued_;
    }
  }

  // Ends the thread and hands over the real device's driver, if there is one by now.
  rex::audio::AudioDriver* Stop() {
    {
      std::lock_guard guard(mutex_);
      stop_ = true;
    }
    wake_.notify_all();
    if (thread_.joinable()) thread_.join();
    return std::exchange(real_, nullptr);
  }

 private:
  void Run() {
    using namespace std::chrono;
    constexpr auto kFrame = microseconds(5333);
    auto next = steady_clock::now();
    auto wait = seconds(3);
    auto retry = next + wait;
    std::unique_lock guard(mutex_);
    while (!stop_) {
      next = std::max(next + kFrame, steady_clock::now() - 4 * kFrame);
      wake_.wait_until(guard, next, [this] { return stop_; });
      if (stop_) return;
      if (queued_) {
        --queued_;
        semaphore_->Release(1, nullptr);
      }
      if (steady_clock::now() < retry) continue;
      // opening can take a while: the game may go on handing over sound meanwhile
      guard.unlock();
      auto* real = open_();
      guard.lock();
      if (real) {
        real_ = real;
        if (queued_) semaphore_->Release(int(std::exchange(queued_, 0)), nullptr);
        REXLOG_WARN("Sound: the sound device works now");
        return;
      }
      wait = std::min(wait * 2, seconds(60));
      retry = steady_clock::now() + wait;
    }
  }

  rex::thread::Semaphore* semaphore_;
  Open open_;
  std::mutex mutex_;
  std::condition_variable wake_;
  rex::audio::AudioDriver* real_ = nullptr;
  uint32_t queued_ = 0;
  bool stop_ = false;
  std::thread thread_;  // last: it uses all of the above
};

}  // namespace

rex::X_STATUS BullyAudioSystem::CreateDriver(size_t index, rex::thread::Semaphore* semaphore,
                                             rex::audio::AudioDriver** out_driver) {
  const auto status = SDLAudioSystem::CreateDriver(index, semaphore, out_driver);
  if (status == X_STATUS_SUCCESS) return status;
  REXLOG_WARN("Sound: Windows didn't open the sound device, so the game runs silently and keeps trying");
  *out_driver = new SilentUntilOpenDriver(memory_, semaphore, [this, index, semaphore] {
    rex::audio::AudioDriver* real = nullptr;
    return SDLAudioSystem::CreateDriver(index, semaphore, &real) == X_STATUS_SUCCESS ? real : nullptr;
  });
  return X_STATUS_SUCCESS;
}

void BullyAudioSystem::DestroyDriver(rex::audio::AudioDriver* driver) {
  if (auto* silent = dynamic_cast<SilentUntilOpenDriver*>(driver)) {
    if (auto* real = silent->Stop()) SDLAudioSystem::DestroyDriver(real);
    delete silent;
    return;
  }
  SDLAudioSystem::DestroyDriver(driver);
}

bool BullyAudioSystem::SubmitFrameIfActive(size_t index, uint32_t samples) {
  auto lock = global_critical_region_.Acquire();
  if (index >= kMaximumClientCount || !clients_[index].in_use || !clients_[index].driver) {
    return false;
  }
  clients_[index].driver->SubmitFrame(samples);
  return true;
}

// Strong host implementation of this imported kernel call. The generated
// mapping and direct calls both use this symbol; no generated source is edited.
extern "C" void __imp__XAudioSubmitRenderDriverFrame(PPCContext& ctx, uint8_t*) {
  using rex::X_RESULT;
  const uint32_t handle = ctx.r3.u32;
  auto* runtime = rex::Runtime::instance();
  auto* audio = runtime ? dynamic_cast<BullyAudioSystem*>(runtime->audio_system()) : nullptr;
  if ((handle & 0xFFFF0000) != 0x41550000 || !audio) {
    ctx.r3.u64 = X_ERROR_INVALID_HANDLE;
    return;
  }
  // A frame from an already-unregistered client is obsolete. Dropping it
  // preserves the kernel call's success behavior without touching freed state.
  audio->SubmitFrameIfActive(handle & 0xFFFF, ctx.r4.u32);
  ctx.r3.u64 = X_ERROR_SUCCESS;
}
