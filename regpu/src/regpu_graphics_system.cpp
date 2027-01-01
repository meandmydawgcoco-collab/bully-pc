// rexgpu-regpu for Bully: ReGPU (https://github.com/zer0ducksgiven/ReGPU, rexglue-driver branch) behind
// ReXGlue's GPU plugin interface. Adapted from ssx-recomp's plugin (https://github.com/AmarilloNL/ssx-recomp)
// and Glue2GPU (https://github.com/zer0ducksgiven/Glue2GPU), both MIT (see ../LICENSE-*.txt): the SSX and
// Forza parts (overlay, static shaders, pipeline seed, wide view) are left out.
#include "regpu_graphics_system.h"
#include "stack_dump.h"

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <mutex>
#include <string>
#include <thread>
#include <unordered_map>

#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <rex/cvar.h>
#include <rex/filesystem.h>
#include <rex/kernel/xboxkrnl/video.h>
#include <rex/logging.h>
#include <rex/runtime.h>
#include <rex/system/function_dispatcher.h>
#include <rex/system/kernel_state.h>
#include <rex/system/thread_state.h>
#include <rex/system/xmemory.h>
#include <rex/system/xthread.h>
#include <rex/system/xvideo.h>
#include <rex/ui/window.h>

#include <regpu/driver.h>
#include <regpu/regpu.h>

// Settings of the standard renderer that mean the same here (BullyRecomp.ini [Graphics]), so they are
// still known settings with ReGPU.
REXCVAR_DEFINE_INT32(resolution_scale, 1, "GPU",
                     "The drawing size with regpu_resolution = auto: 1 is 1280x720, 2 is 2560x1440, 3 is 3840x2160")
    .range(1, 3);
REXCVAR_DEFINE_STRING(regpu_resolution, "auto", "GPU",
                      "ReGPU's drawing size: auto (720p times resolution_scale), screen (the monitor's) or WIDTHxHEIGHT");
REXCVAR_DEFINE_INT32(anisotropic_override, 3, "GPU",
                     "Texture filtering: -1 the game's, 0 off, 1-5 1x-16x anisotropic")
    .range(-1, 5);
REXCVAR_DEFINE_BOOL(d3d12_vsync, true, "GPU", "Present on the display's refresh (no tearing)");

namespace glue2gpu
{
namespace
{
constexpr uint32_t kRegisterBase = 0x7FC80000;

rex::memory::Memory* g_memory = nullptr;
rex::runtime::FunctionDispatcher* g_dispatcher = nullptr;
rex::system::KernelState* g_kernel = nullptr;

// ReGPU's threads (vblank interrupt, command processor) are guest threads.
std::mutex g_threadsMutex;
std::vector<rex::system::object_ref<rex::system::XHostThread>> g_threads;

std::atomic<bool> g_running{ false };
std::atomic<uint64_t> g_swaps{ 0 };
HWND g_window = nullptr;

int32_t FlagInt(const char* name, int32_t fallback)
{
    const std::string v = rex::cvar::GetFlagByName(name);
    return v.empty() ? fallback : std::atoi(v.c_str());
}

// Bully paces itself (bully_fps_limit, 0 = unlimited); ReGPU's cap only keeps it from running past that.
uint32_t TargetFps()
{
    const int32_t fps = FlagInt("bully_fps_limit", 60);
    return uint32_t(fps <= 0 ? 360 : std::clamp(fps, 30, 360));
}

void DrawingSize(uint32_t& width, uint32_t& height)
{
    const int32_t scale = std::clamp(REXCVAR_GET(resolution_scale), 1, 3);
    width = 1280 * scale;
    height = 720 * scale;
    const std::string v = REXCVAR_GET(regpu_resolution);
    if (v == "screen")
    {
        MONITORINFOEXW info = {};
        info.cbSize = sizeof(info);
        DEVMODEW mode = {};
        mode.dmSize = sizeof(mode);
        if (GetMonitorInfoW(MonitorFromWindow(g_window, MONITOR_DEFAULTTOPRIMARY), &info) &&
            EnumDisplaySettingsW(info.szDevice, ENUM_CURRENT_SETTINGS, &mode))
        {
            width = mode.dmPelsWidth;
            height = mode.dmPelsHeight;
        }
    }
    else if (v != "auto")
    {
        std::sscanf(v.c_str(), "%ux%u", &width, &height);
    }
    // Bully draws 16:9: other shapes get the largest 16:9 size inside them.
    if (uint64_t(width) * 9 < uint64_t(height) * 16)
        height = width * 9 / 16;
    else
        width = height * 16 / 9;
    width = std::clamp<uint32_t>(width & ~1u, 640, 7680);
    height = std::clamp<uint32_t>(height & ~1u, 360, 4320);
}

// Settings changed while the game runs (frame rate, VSync, filtering).
void FollowSettings()
{
    static uint32_t lastFps = 0;
    static int lastVsync = -1;
    static int32_t lastAniso = -2;
    const bool vsync = REXCVAR_GET(d3d12_vsync);
    if (const uint32_t fps = TargetFps(); fps != lastFps || int(vsync) != lastVsync)
    {
        regpu::SetFrameLimit(fps, vsync);
        lastFps = fps;
        lastVsync = vsync;
    }
    if (const int32_t aniso = REXCVAR_GET(anisotropic_override); aniso != lastAniso)
    {
        regpu::SetAnisotropy(aniso <= 0 ? aniso : 1 << (aniso - 1));
        lastAniso = aniso;
    }
}

// The window title shows the frame rate (from a thread of its own: WM_SETTEXT waits for the window's thread).
void StartTitleFps(HWND hwnd)
{
    if (!hwnd)
        return;
    std::thread([hwnd] {
        auto last = std::chrono::steady_clock::now();
        uint64_t lastSwaps = g_swaps.load();
        while (IsWindow(hwnd) && g_running)
        {
            std::this_thread::sleep_for(std::chrono::milliseconds(500));
            const auto now = std::chrono::steady_clock::now();
            const uint64_t swaps = g_swaps.load();
            const double fps = double(swaps - lastSwaps) / std::chrono::duration<double>(now - last).count();
            last = now;
            lastSwaps = swaps;
            wchar_t title[96];
            swprintf_s(title, L"Bully (ReGPU) - %.0f fps", fps);
            SendMessageTimeoutW(hwnd, WM_SETTEXT, 0, reinterpret_cast<LPARAM>(title), SMTO_ABORTIFHUNG, 200, nullptr);
            FollowSettings();
        }
    }).detach();
}

uint32_t Alloc(bool physical, uint32_t size, uint32_t align)
{
    if (!physical)
        return g_memory->SystemHeapAlloc(size, align);
    // The 0xA0000000 view (64 KB pages), as MmAllocatePhysicalMemoryEx does.
    constexpr uint32_t kPage = 64 * 1024;
    auto* heap = g_memory->LookupHeapByType(true, kPage);
    const uint32_t base = heap->heap_base();
    uint32_t address = 0;
    if (!heap->AllocRange(base, base + heap->heap_size() - 1, (size + kPage - 1) & ~(kPage - 1),
                          std::max(align, kPage),
                          rex::memory::kMemoryAllocationReserve | rex::memory::kMemoryAllocationCommit,
                          rex::memory::kMemoryProtectRead | rex::memory::kMemoryProtectWrite,
                          /*top_down=*/true, &address))
    {
        REXLOG_ERROR("regpu: physical alloc of {:#x} bytes (align {:#x}) failed", size, align);
        return 0;
    }
    return address;
}

void CreateThread(const char* name, void (*body)(PPCContext&))
{
    auto* thread = new rex::system::XHostThread(g_kernel, 128 * 1024, 0, [body]() {
        body(*rex::system::XThread::GetCurrentThread()->thread_state()->context());
        return 0;
    });
    thread->set_name(name);
    thread->Create();
    std::lock_guard lock(g_threadsMutex);
    g_threads.emplace_back(thread);
}

uint32_t CurrentPcr()
{
    return rex::system::XThread::GetCurrentThread()->pcr_ptr();
}

void GuestCall(PPCContext& ctx, uint32_t address)
{
    auto* thread = rex::system::XThread::GetCurrentThread();
    uint64_t args[] = { ctx.r3.u64, ctx.r4.u64 };
    g_dispatcher->ExecuteInterrupt(thread->thread_state(), address, args, 2);
}

void InterruptLockAcquire(int) {}
void InterruptLockRelease() {}

// Which resolves are also written to guest memory, for what the game reads on the CPU: small ones
// every time (a frame late), and every image the first 4 times it is resolved (at once). Large
// per-frame resolves stay on the GPU. BULLY_REGPU_WRITEBACK=none|all for tests.
regpu::Writeback ResolveWriteback(const regpu::ResolveCopy& copy)
{
    static const std::string mode = std::getenv("BULLY_REGPU_WRITEBACK") ? std::getenv("BULLY_REGPU_WRITEBACK") : "";
    regpu::Writeback w;
    if (mode == "none")
        return w;
    if (mode == "all")
    {
        w.mode = regpu::Writeback::Mode::Now;
        return w;
    }
    if (copy.width * copy.height <= 4096)
    {
        w.mode = regpu::Writeback::Mode::Deferred;
        return w;
    }
    static std::mutex mutex;
    static std::unordered_map<uint64_t, uint32_t> seen;
    const uint64_t key = uint64_t(copy.base) << 32 ^ uint64_t(copy.width) << 18 ^ uint64_t(copy.height) << 6 ^
                         copy.format ^ (copy.depth ? 1ull << 63 : 0);
    std::lock_guard lock(mutex);
    if (uint32_t& count = seen[key]; count < 4)
    {
        count++;
        w.mode = regpu::Writeback::Mode::Now;
    }
    return w;
}

// ReGPU's vblank follows the refresh rate the title paces itself by.
void RefreshRateLoop()
{
    while (g_running)
    {
        rex::system::X_VIDEO_MODE mode;
        rex::kernel::xboxkrnl::VdQueryVideoMode(&mode);
        regpu::driver::SetRefreshRate(std::max(1.0, double(float(mode.refresh_rate))));
        std::this_thread::sleep_for(std::chrono::milliseconds(250));
    }
}

void SetDefaultSwitch(const char* name)
{
    if (!std::getenv(name))
    {
        _putenv_s(name, "1");
        regpu::driver::SetSwitch(name, true);
    }
}
} // namespace

ReGpuGraphicsSystem::~ReGpuGraphicsSystem() { Shutdown(); }

X_STATUS ReGpuGraphicsSystem::SetupPresentation(rex::ui::WindowedAppContext*)
{
    // ReGPU creates its device in regpu::Start(), which needs Host filled: the work waits for SetupGuestGpu.
    presentation_ = true;
    return X_STATUS_SUCCESS;
}

void ReGpuGraphicsSystem::FillHost()
{
    regpu::Host& host = regpu::GetHost();
    host.base = g_memory->virtual_membase();
    host.physicalSection = nullptr;
    host.alloc = Alloc;
    host.createThread = CreateThread;
    host.currentPcr = CurrentPcr;
    host.guestCall = GuestCall;
    host.interruptLockAcquire = InterruptLockAcquire;
    host.interruptLockRelease = InterruptLockRelease;
    host.logThreadStacks = LogThreadStacks;
    host.resolveWriteback = ResolveWriteback;
    host.onSwap = [](uint64_t) { g_swaps.fetch_add(1, std::memory_order_relaxed); };
}

X_STATUS ReGpuGraphicsSystem::SetupGuestGpu(rex::runtime::FunctionDispatcher* dispatcher,
                                            rex::system::KernelState* kernel_state)
{
    g_dispatcher = dispatcher;
    g_memory = dispatcher->memory();
    g_kernel = kernel_state;
    FillHost();

    regpu::Config& config = regpu::GetConfig();
    // Present into ReXGlue's game window (it keeps input, focus, closing and fullscreen).
    if (auto* runtime = rex::Runtime::instance(); runtime && runtime->display_window())
        config.hostWindow = runtime->display_window()->GetNativeWindowHandle();
    g_window = static_cast<HWND>(config.hostWindow);
    DrawingSize(config.width, config.height);
    if (const char* res = std::getenv("BULLY_REGPU_RES"))
        std::sscanf(res, "%ux%u", &config.width, &config.height);
    config.vsync = REXCVAR_GET(d3d12_vsync);
    config.maxFps = TargetFps();
    config.windowTitle = L"Bully (ReGPU)";
    // ReGPU's caches in regpu in the game's cache folder, not the working folder.
    if (cacheRoot_.empty())
        if (auto* runtime = rex::Runtime::instance())
            cacheRoot_ = runtime->cache_root();
    if (!cacheRoot_.empty())
    {
        config.userDir = cacheRoot_ / "regpu";
        std::error_code ec;
        std::filesystem::create_directories(config.userDir, ec);
    }
    // regpu.log beside the game's own logs.
    if (!std::getenv("REGPU_LOG_DIR"))
    {
        const auto logs = rex::filesystem::GetExecutableFolder() / "logs";
        std::error_code ec;
        std::filesystem::create_directories(logs, ec);
        _putenv_s("REGPU_LOG_DIR", logs.string().c_str());
    }

    // Same range, mask and size as ReXGlue's own GraphicsSystem.
    g_memory->AddVirtualMappedRange(
        kRegisterBase, 0xFFFF0000, 0x0000FFFF, this,
        reinterpret_cast<rex::runtime::MMIOReadCallback>(ReadRegisterThunk),
        reinterpret_cast<rex::runtime::MMIOWriteCallback>(WriteRegisterThunk));

    // The switches Glue2GPU and ssx-recomp turn on for ReXGlue games (each can be set to 0 in the
    // environment): console gamma, shaders and pipelines compiled in the background, filtering as the
    // fetch asks, fences when reached, draws translated on their own thread, one sample per 2D fetch.
    SetDefaultSwitch("REGPU_TEXTURE_GAMMA");
    SetDefaultSwitch("REGPU_RESOLVE_GAMMA");
    SetDefaultSwitch("REGPU_ASYNC_SHADERS");
    SetDefaultSwitch("REGPU_ASYNC_PIPELINES");
    SetDefaultSwitch("REGPU_NO_SETTLED_SKIP");
    SetDefaultSwitch("REGPU_ANISO_FROM_FETCH");
    SetDefaultSwitch("REGPU_NO_FETCH_BOUNDS");
    SetDefaultSwitch("REGPU_EARLY_FENCES");
    SetDefaultSwitch("REGPU_DRAW_THREAD");
    SetDefaultSwitch("REGPU_LEAN_FETCH");
    // ReGPU's status box is for testing (BULLY_REGPU_STATUS=1 shows it).
    if (!std::getenv("BULLY_REGPU_STATUS"))
        SetDefaultSwitch("REGPU_NO_OVERLAY");
    if (!std::getenv("REGPU_DENSE_HASH_KB"))
        _putenv_s("REGPU_DENSE_HASH_KB", "4096");

    // the graphics chip chosen for the standard renderer is ReGPU's too (the launcher names the card when
    // Windows lists built-in graphics first); -1 is Windows' own choice
    if (const int32_t adapter = FlagInt("d3d12_adapter", -1); adapter >= 0 && !std::getenv("REGPU_ADAPTER"))
        _putenv_s("REGPU_ADAPTER", std::to_string(adapter).c_str());

    regpu::Start();
    started_ = true;
    g_running = true;
    StartTitleFps(g_window);
    std::thread(RefreshRateLoop).detach();
    REXLOG_INFO("regpu: started, drawing {}x{}, frame cap {}", config.width, config.height, config.maxFps);
    return X_STATUS_SUCCESS;
}

uint32_t ReGpuGraphicsSystem::ReadRegisterThunk(void*, ReGpuGraphicsSystem*, uint32_t addr)
{
    return regpu::driver::ReadRegister((addr & 0xFFFF) >> 2);
}

void ReGpuGraphicsSystem::WriteRegisterThunk(void*, ReGpuGraphicsSystem*, uint32_t addr, uint32_t value)
{
    regpu::driver::WriteRegister((addr & 0xFFFF) >> 2, value);
}

void ReGpuGraphicsSystem::SetInterruptCallback(uint32_t callback, uint32_t user_data)
{
    regpu::driver::SetInterruptCallback(callback, user_data);
}

void ReGpuGraphicsSystem::InitializeRingBuffer(uint32_t ptr, uint32_t size_log2)
{
    regpu::driver::InitializeRingBuffer(ptr, size_log2);
}

void ReGpuGraphicsSystem::EnableReadPointerWriteBack(uint32_t ptr, uint32_t block_size_log2)
{
    regpu::driver::EnableReadPointerWriteBack(ptr, block_size_log2);
}

void ReGpuGraphicsSystem::InitializeShaderStorage(const std::filesystem::path& cache_root, uint32_t, bool)
{
    cacheRoot_ = cache_root;
}

void ReGpuGraphicsSystem::Shutdown()
{
    if (!started_)
        return;
    started_ = false;
    g_running = false;
    regpu::SaveCaches();
}
} // namespace glue2gpu
