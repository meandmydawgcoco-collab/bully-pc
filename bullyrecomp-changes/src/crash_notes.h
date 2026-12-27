// Crash notes: when the game stops for good, bully.log gets the way there as the game's own function addresses.
// Without it a player's log says only that a wrong address was read, not by which part of the game.
#pragma once
#ifdef _WIN32
#include <windows.h>

#include <atomic>
#include <csignal>
#include <cstdint>
#include <cstdio>
#include <string>

#include "generated/default/BullyRecomp_init.h"

namespace bully {

inline std::string DescribeFrame(DWORD64 rip) {
  DWORD64 base = 0;
  auto* entry = RtlLookupFunctionEntry(rip, &base, nullptr);
  char text[96];
  if (!rip) return " 0";
  if (entry && base == reinterpret_cast<DWORD64>(GetModuleHandleW(nullptr))) {
    const DWORD64 start = base + entry->BeginAddress;
    // The function that starts closest below: a function can have more than one unwind entry.
    const PPCFuncMapping* best = nullptr;
    for (const PPCFuncMapping* m = PPCFuncMappings; m->host; ++m) {
      const auto host = reinterpret_cast<DWORD64>(m->host);
      if (host <= start && (!best || host > reinterpret_cast<DWORD64>(best->host))) best = m;
    }
    // Too far past a game function for that function's size: the port's own code.
    if (best && start - reinterpret_cast<DWORD64>(best->host) < 1024 + 24 * (best[1].host ? best[1].guest - best->guest : 64)) {
      snprintf(text, sizeof(text), " %08X+%llX", static_cast<unsigned>(best->guest),
               static_cast<unsigned long long>(rip - reinterpret_cast<DWORD64>(best->host)));
      return text;
    }
    snprintf(text, sizeof(text), " exe+%llX", static_cast<unsigned long long>(rip - base));
    return text;
  }
  HMODULE module = nullptr;
  char path[MAX_PATH] = "?";
  if (GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                         reinterpret_cast<LPCSTR>(rip), &module))
    GetModuleFileNameA(module, path, sizeof(path));
  const char* name = path;
  for (const char* c = path; *c; ++c)
    if (*c == '\\' || *c == '/') name = c + 1;   // the file's name only: a path can hold the player's name
  snprintf(text, sizeof(text), " %.40s+%llX", name,
           static_cast<unsigned long long>(rip - reinterpret_cast<DWORD64>(module)));
  return text;
}

inline void WriteCrashNotes(const char* what, const CONTEXT& at) {
  static std::atomic<bool> done{false};
  if (done.exchange(true)) return;
  char regs[420];
  snprintf(regs, sizeof(regs),
           "rax=%llX rcx=%llX rdx=%llX rbx=%llX rbp=%llX rsi=%llX rdi=%llX r8=%llX r9=%llX r10=%llX r11=%llX "
           "r12=%llX r13=%llX r14=%llX r15=%llX",
           at.Rax, at.Rcx, at.Rdx, at.Rbx, at.Rbp, at.Rsi, at.Rdi, at.R8, at.R9, at.R10, at.R11, at.R12, at.R13,
           at.R14, at.R15);
  std::string way;
  CONTEXT unwind = at;
  for (int depth = 0; depth < 32 && (unwind.Rip || !depth); ++depth) {
    way += DescribeFrame(unwind.Rip);
    DWORD64 base = 0, frame = 0;
    PVOID data = nullptr;
    auto* entry = RtlLookupFunctionEntry(unwind.Rip, &base, nullptr);
    if (!entry) {
      if (depth) break;
      // A call to an address with no code: the way back is on top of the stack.
      unwind.Rip = *reinterpret_cast<DWORD64*>(unwind.Rsp);
      unwind.Rsp += 8;
      continue;
    }
    RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, unwind.Rip, entry, &unwind, &data, &frame, nullptr);
  }
  REXLOG_ERROR("Crash notes: {} in:{}", what, way);
  REXLOG_ERROR("Crash notes: {}", regs);
}

inline LPTOP_LEVEL_EXCEPTION_FILTER g_next_filter = nullptr;

inline LONG WINAPI CrashFilter(EXCEPTION_POINTERS* info) {
  char what[48];
  snprintf(what, sizeof(what), "exception %08lX", info->ExceptionRecord->ExceptionCode);
  WriteCrashNotes(what, *info->ContextRecord);
  return g_next_filter ? g_next_filter(info) : EXCEPTION_CONTINUE_SEARCH;
}

inline void AbortNotes(int) {
  CONTEXT here{};
  RtlCaptureContext(&here);
  WriteCrashNotes("stopped itself", here);
}

inline void StartCrashNotes() {
  g_next_filter = SetUnhandledExceptionFilter(CrashFilter);
  std::signal(SIGABRT, AbortNotes);
}

}  // namespace bully
#endif
