// Writes how fast the game runs to bully.log, a line every 30 s, so that a report about low fps says so by itself:
// the average, the slowest 1% of the frames, and how long the longest one took.
#pragma once

#include <windows.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <functional>
#include <thread>
#include <vector>

#include <rex/logging.h>

namespace bully {

// `swaps` counts the game's frames, `times` has the QPC time of each at its number modulo `ring`.
inline void StartSpeedNotes(const std::atomic<uint64_t>& swaps, const int64_t* times, uint64_t ring) {
  std::thread([&swaps, times, ring] {
    LARGE_INTEGER frequency;
    QueryPerformanceFrequency(&frequency);
    uint64_t seen = swaps.load(std::memory_order_acquire);
    int64_t previous = 0;
    std::vector<double> frames;
    auto since = std::chrono::steady_clock::now();
    for (;;) {
      std::this_thread::sleep_for(std::chrono::seconds(1));
      const uint64_t count = swaps.load(std::memory_order_acquire);
      if (count - seen >= ring) {  // more in a second than there's room for: only the menus without a limit
        seen = count - ring + 1;
        previous = 0;
      }
      for (; seen < count; ++seen) {
        const int64_t time = times[seen % ring];
        if (previous && time > previous) frames.push_back(1000.0 * double(time - previous) / double(frequency.QuadPart));
        previous = time;
      }
      const auto now = std::chrono::steady_clock::now();
      const double seconds = std::chrono::duration<double>(now - since).count();
      if (seconds < 30.0) continue;
      if (frames.empty()) {
        REXLOG_WARN("Speed: no new picture in {:.0f} s", seconds);
      } else {
        std::sort(frames.begin(), frames.end(), std::greater<>());
        double all = 0, slow = 0;
        for (double ms : frames) all += ms;
        const size_t part = std::max<size_t>(1, frames.size() / 100);
        for (size_t i = 0; i < part; ++i) slow += frames[i];
        REXLOG_WARN("Speed: {:.1f} fps, slowest 1% {:.1f} fps, longest frame {:.0f} ms",
                    1000.0 * double(frames.size()) / all, 1000.0 * double(part) / slow, frames.front());
      }
      frames.clear();
      since = now;
    }
  }).detach();
}

}  // namespace bully
