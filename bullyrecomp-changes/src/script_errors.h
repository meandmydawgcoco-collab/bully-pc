// Script errors: the game runs its mission scripts (Lua 5.0) in a protected call, so a script that goes wrong is stopped
// and the game carries on. The console does that with setjmp/longjmp: setjmp notes a place, longjmp jumps back to it.
// The converted longjmp put the registers back but couldn't jump: it returned, and the game read a wrong address and
// closed. Here the protected call notes a place of the PC's own, and the jump goes there.
#pragma once
#include <csetjmp>
#include <cstdint>
#include <cstring>
#include <string>

#include "generated/default/BullyRecomp_init.h"

namespace bully {

struct ProtectedCall {
  uint32_t guest_buffer = 0;   // where the game's own jump buffer is, that's what the game throws to
  ProtectedCall* outer = nullptr;
  jmp_buf place;
};
inline thread_local ProtectedCall* protected_calls = nullptr;

// what the script engine has put on top of its stack: the error, mostly as text
inline void LogScriptError(uint8_t* base, uint32_t lua, uint32_t status) {
  static thread_local int logged = 0;
  if (logged >= 50) return;
  ++logged;
  std::string text;
  const uint32_t top = REX_LOAD_U32(lua + 8);
  if (top >= 8 && REX_LOAD_U32(top - 8) == 4) {   // 4: a string, its text starts 16 bytes in
    const uint32_t from = REX_LOAD_U32(top - 4) + 16;
    for (uint32_t i = 0; i < 240; ++i) {
      const char c = static_cast<char>(REX_LOAD_U8(from + i));
      if (!c) break;
      text += c >= ' ' && c < 127 ? c : ' ';
    }
  }
  REXLOG_WARN("A game script stopped with an error, the game carries on (status {}): {}", status,
              text.empty() ? "no message" : text);
}

}  // namespace bully

// luaD_rawrunprotected(state, function, argument): runs function(state, argument), returns 0 or the error's number.
// The frame is laid out like the game's: the link to the outer call at +80, its jump buffer at +96, the status at +1440.
extern "C" REX_FUNC(sub_825998A8) {
  const PPCContext saved = ctx;
  const uint32_t lua = ctx.r3.u32, function = ctx.r4.u32, argument = ctx.r5.u32;
  const uint32_t frame = ctx.r1.u32 - 1472;
  const uint32_t outer = REX_LOAD_U32(lua + 80);
  REX_STORE_U32(frame, saved.r1.u32);
  REX_STORE_U32(frame + 80, outer);
  REX_STORE_U32(frame + 1440, 0);
  REX_STORE_U32(lua + 80, frame + 80);

  bully::ProtectedCall call;
  call.guest_buffer = frame + 96;
  call.outer = bully::protected_calls;
  bully::protected_calls = &call;
  if (setjmp(call.place) == 0) {
    ctx.r1.u64 = frame;
    ctx.r3.u64 = lua;
    ctx.r4.u64 = argument;
    ctx.ctr.u64 = function;
    ctx.lr = 0x82599908;
    REX_CALL_INDIRECT_FUNC(function);
  } else {
    // the registers as they were at the start, as the game's longjmp has it (the PC's own jump did the same for the
    // rounding mode; after a normal return ctx knows the current one and has to keep it)
    ctx = saved;
  }
  bully::protected_calls = call.outer;
  const uint32_t status = REX_LOAD_U32(frame + 1440);
  if (status) bully::LogScriptError(base, lua, status);
  REX_STORE_U32(lua + 80, outer);
  ctx.r1 = saved.r1;
  ctx.lr = saved.lr;
  ctx.r3.u64 = status;
}

// longjmp(buffer, value): to the protected call it was meant for, whatever was called since
extern "C" REX_FUNC(sub_828A3770) {
  for (auto* call = bully::protected_calls; call; call = call->outer) {
    if (call->guest_buffer == ctx.r3.u32) {
      bully::protected_calls = call;
      longjmp(call->place, 1);
    }
  }
  __imp__sub_828A3770(ctx, base);
}
