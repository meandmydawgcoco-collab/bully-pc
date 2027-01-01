//! Play Bully: one click to build your own copy of Bully: Scholarship Edition (Xbox 360) into a Windows
//! program (the first time only), then play it.
//!
//! BRING YOUR OWN GAME: nothing from the game ships with this. It reads your own disc image and builds
//! the game on your PC from BullyRecomp's code and the ReXGlue SDK, both in this folder.
//!
//! Plain:           Play Bully.exe                 asks for your disc image once, builds, plays
//! RecompLauncher:  Play Bully.exe --prepare --game=<iso>   builds only, prints "progress <0..1> <text>"
//!                  Play Bully.exe --play                   plays only
//! Everything it writes goes in one data folder: RECOMPLAUNCHER_DATA when RecompLauncher sets it, the
//! `portable` folder next to the exe when there's one (or a portable.txt), else %LOCALAPPDATA%\bully-pc.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Bully: Scholarship Edition, NTSC-U disc, the copy BullyRecomp is made for
const TITLE_ID: u32 = 0x5454_081A;
/// a tool fetched when the PC has none: an official release, pinned, and its SHA-256 as published there. A download that
/// isn't that file is deleted, never unpacked or run
struct Download {
    url: &'static str,
    sha256: &'static str,
}
const CMAKE: Download = Download {
    url: "https://github.com/Kitware/CMake/releases/download/v4.5.1/cmake-4.5.1-windows-x86_64.zip",
    sha256: "bfe6eadb245dc8213e0d3feea316b520cb2aae92f5667ffd76059ba6b05c430c",
};
const NINJA: Download = Download {
    url: "https://github.com/ninja-build/ninja/releases/download/v1.13.2/ninja-win.zip",
    sha256: "07fc8261b42b20e71d1720b39068c2e14ffcee6396b76fb7a795fb460b78dc65",
};
const LLVM: Download = Download {
    url: "https://github.com/llvm/llvm-project/releases/download/llvmorg-23.1.6/clang+llvm-23.1.6-x86_64-pc-windows-msvc.tar.xz",
    sha256: "16af05919cf36958dfb4ddaa4fc4d9d4ff577f5daeb76bc112ea49cd8ced82b2",
};
const XWIN: Download = Download {
    url: "https://github.com/Jake-Shadle/xwin/releases/download/0.10.0/xwin-0.10.0-x86_64-pc-windows-msvc.tar.gz",
    sha256: "96e83665ef5c1406aabd0be603a8d08e67e604f36fda630b6807ee948a614e26",
};

/// when RecompLauncher runs this, a line it reads as the progress bar
fn progress(at: f32, text: &str) {
    println!("progress {at:.3} {text}");
    let _ = std::io::stdout().flush();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let prepare_only = args.iter().any(|a| a == "--prepare");
    let play_only = args.iter().any(|a| a == "--play");
    let given = args.iter().find_map(|a| a.strip_prefix("--game=")).map(PathBuf::from);
    let interactive = !prepare_only && !play_only;
    if interactive {
        println!("Play Bully  (BRING YOUR OWN GAME)");
        println!("---------------------------------");
    }
    let result = run(prepare_only, play_only, given, interactive);
    if let Err(problem) = result {
        println!();
        println!("Stopped: {problem}");
        if interactive {
            pause();
        }
        std::process::exit(1);
    }
}

struct Places {
    /// the folder this exe is in, with source/, rexglue/ and xdvdfs.exe
    install: PathBuf,
    /// everything written goes here
    data: PathBuf,
}

impl Places {
    fn find() -> Result<Places, String> {
        let install = std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("no folder")?.to_path_buf();
        let data = if let Some(dir) = std::env::var_os("RECOMPLAUNCHER_DATA").filter(|d| !d.is_empty()) {
            PathBuf::from(dir)
        } else if install.join("portable").is_dir() || install.join("portable.txt").is_file() {
            install.join("portable")
        } else {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA isn't set")?).join("bully-pc")
        };
        std::fs::create_dir_all(&data).map_err(|e| format!("can't make {}: {e}", data.display()))?;
        Ok(Places { install, data })
    }
    fn game(&self) -> PathBuf {
        self.data.join("game")
    }
    fn build(&self) -> PathBuf {
        self.data.join("build")
    }
    fn exe(&self) -> PathBuf {
        self.build().join("BullyRecomp.exe")
    }
    fn stamp(&self) -> PathBuf {
        self.data.join("built-with.txt")
    }
    fn tools(&self) -> PathBuf {
        self.data.join("cache").join("tools")
    }
}

fn run(prepare_only: bool, play_only: bool, given: Option<PathBuf>, interactive: bool) -> Result<(), String> {
    let places = Places::find()?;
    if interactive {
        println!("Your data folder: {}", places.data.display());
    }
    if !play_only {
        let remembered = places.data.join("disc-image.txt");
        let iso = match given {
            Some(iso) => iso,
            None if places.exe().exists() && is_current(&places) => PathBuf::new(),
            None => match std::fs::read_to_string(&remembered).ok().map(|t| PathBuf::from(t.trim())).filter(|p| p.is_file()) {
                Some(iso) => iso,
                None if interactive => pick_iso()?,
                None => return Err("no disc image given (--game=<path to your Bully .iso>)".into()),
            },
        };
        if iso.as_os_str().is_empty() {
            progress(1.0, "Already built");
        } else {
            let _ = std::fs::write(&remembered, iso.display().to_string());
            prepare(&places, &iso)?;
        }
        if prepare_only {
            return Ok(());
        }
    }
    play(&places)
}

/// built by this version of the launcher, so nothing's to do
fn is_current(places: &Places) -> bool {
    std::fs::read_to_string(places.stamp()).is_ok_and(|text| text.trim() == stamp_text())
}

/// the game code's version: a release that changes only the launcher or the files beside it keeps it, so players
/// don't rebuild the game (15 to 60 minutes) for it. Raise it when the game's source, the SDK or the build changes.
const GAME_BUILD: &str = "0.1.13";
/// builds that differ from GAME_BUILD only in a few of the source files: those files are replaced and the build
/// carries on from what is there, which takes a minute or two instead of a whole build
const QUICK_FROM: &[&str] = &["0.1.6", "0.1.10", "0.1.11", "0.1.12"];

fn stamp_text() -> String {
    format!("bully-pc {GAME_BUILD}")
}

fn pick_iso() -> Result<PathBuf, String> {
    println!("Pick your own Bully: Scholarship Edition Xbox 360 disc image (USA, .iso) in the window that opened.");
    rfd::FileDialog::new()
        .set_title("Your Bully: Scholarship Edition (Xbox 360, USA) disc image")
        .add_filter("Xbox 360 disc image", &["iso"])
        .pick_file()
        .ok_or_else(|| "no disc image picked".to_string())
}

fn quick_update_possible(places: &Places) -> bool {
    let old = std::fs::read_to_string(places.stamp()).unwrap_or_default();
    QUICK_FROM.iter().any(|v| old.trim() == format!("bully-pc {v}"))
        && places.build().join("build.ninja").is_file()
        && places.data.join("src").join("generated").join("default").join("BullyRecomp_init.cpp").is_file()
}

fn quick_update(places: &Places) -> Result<(), String> {
    progress(0.05, "Updating the game (a minute or two, not a whole build)");
    let tools = Tools::find_or_fetch(places)?;
    // src only: the code converter notes its own version in the manifest beside it, and would start all over
    let changed = copy_changed(&places.install.join("source").join("src"), &places.data.join("src").join("src"))?;
    println!("  {changed} changed file(s)");
    progress(0.20, "Building what changed");
    let mut build = Command::new(&tools.cmake);
    build.arg("--build").arg(places.build()).arg("--parallel").arg(build_jobs().to_string());
    tools.environment(&mut build);
    run_with_steps(&mut build, 0.20, 0.97)?;
    std::fs::write(places.stamp(), stamp_text()).map_err(|e| e.to_string())?;
    progress(1.0, "Ready to play");
    Ok(())
}

/// copies the files whose content differs. Written, not copied: a copy keeps the zip's old date, and the build
/// would think nothing had changed
fn copy_changed(from: &Path, to: &Path) -> Result<usize, String> {
    let mut changed = 0;
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            changed += copy_changed(&entry.path(), &target)?;
        } else {
            let new = std::fs::read(entry.path()).map_err(|e| e.to_string())?;
            if std::fs::read(&target).ok().as_deref() != Some(&new[..]) {
                std::fs::write(&target, &new).map_err(|e| format!("{}: {e}", target.display()))?;
                changed += 1;
            }
        }
    }
    Ok(changed)
}

fn prepare(places: &Places, iso: &Path) -> Result<(), String> {
    if places.exe().exists() && is_current(places) {
        progress(1.0, "Already built");
        return Ok(());
    }
    if places.exe().exists() && quick_update_possible(places) {
        match quick_update(places) {
            Ok(()) => return Ok(()),
            Err(e) => println!("  the quick update didn't work ({e}), building the game again instead"),
        }
    }
    // a run that was cut short leaves no stamp, so it's simply done again
    let _ = std::fs::remove_file(places.stamp());

    progress(0.01, "Reading your disc image");
    extract_disc(places, iso)?;

    progress(0.04, "Checking the build tools");
    let tools = Tools::find_or_fetch(places)?;

    progress(0.10, "Converting the game's code (about a minute)");
    let src = places.data.join("src");
    let _ = std::fs::remove_dir_all(&src);
    copy_tree(&places.install.join("source"), &src)?;
    std::fs::create_dir_all(src.join("assets")).map_err(|e| e.to_string())?;
    std::fs::copy(find_xex(&places.game())?, src.join("assets").join("default.xex")).map_err(|e| e.to_string())?;
    let rexglue = places.install.join("rexglue");
    run_quiet(Command::new(rexglue.join("bin").join("rexglue.exe")).arg("codegen").arg("BullyRecomp_manifest.toml").current_dir(&src), "the code converter")?;

    progress(0.15, "Setting up the build");
    let flags = tools.flags();
    let mut configure = Command::new(&tools.cmake);
    configure
        .arg("-S")
        .arg(&src)
        .arg("-B")
        .arg(places.build())
        .args(["-G", "Ninja", "-DCMAKE_BUILD_TYPE=Release", "-DCMAKE_CXX_STANDARD=23"])
        // CMake's first "does the compiler work" test builds in Debug, which links msvcrtd.lib: the libraries xwin
        // downloads (for PCs w/o Visual Studio) have only the release one, so the setup failed there (issue #4)
        .arg("-DCMAKE_TRY_COMPILE_CONFIGURATION=Release")
        .arg(format!("-DCMAKE_MAKE_PROGRAM={}", cm(&tools.ninja)))
        .arg(format!("-DCMAKE_C_COMPILER={}", cm(&tools.llvm.join("clang.exe"))))
        .arg(format!("-DCMAKE_CXX_COMPILER={}", cm(&tools.llvm.join("clang++.exe"))))
        .arg(format!("-DCMAKE_RC_COMPILER={}", cm(&tools.llvm.join("llvm-rc.exe"))))
        .arg(format!("-DCMAKE_PREFIX_PATH={}", cm(&rexglue)))
        .arg(format!("-DCMAKE_C_FLAGS={flags}"))
        .arg(format!("-DCMAKE_CXX_FLAGS={flags}"));
    if let Some(link) = tools.link_flags() {
        for kind in ["EXE", "SHARED", "MODULE"] {
            configure.arg(format!("-DCMAKE_{kind}_LINKER_FLAGS={link}"));
        }
    }
    tools.environment(&mut configure);
    println!("  If your antivirus reports a file named a.exe in recompdata: that is the compiler's own test program, made on");
    println!("  this PC a moment ago from CMakeCXXCompilerId.cpp beside it. Fresh programs like it can set off a false alarm.");
    // an antivirus scanning the compiler's tiny test program can hold it for a moment: CMake then can't read it
    // ("Permission denied" on CompilerIdCXX/a.exe, issue #4), so the setup tries again a few times
    let mut tries = 0;
    loop {
        tries += 1;
        match run_quiet(&mut configure, "the build setup") {
            Ok(()) => break,
            Err(_) if tries < 4 => {
                println!("  the build setup stopped, trying again in {} seconds ({tries} of 3)", tries * 5);
                std::thread::sleep(std::time::Duration::from_secs(tries as u64 * 5));
                let _ = std::fs::remove_dir_all(places.build().join("CMakeFiles"));
                let _ = std::fs::remove_file(places.build().join("CMakeCache.txt"));
            }
            Err(e) => {
                println!("  If the lines above say \"Permission denied\", your antivirus (or Windows' Controlled folder access)");
                println!("  is blocking the compiler's test program. Add the bully-pc folder to its exclusions and run the setup again.");
                return Err(e);
            }
        }
    }

    let jobs = build_jobs();
    progress(0.18, &format!("Building the game ({jobs} at a time, this is the long part)"));
    let mut build = Command::new(&tools.cmake);
    build.arg("--build").arg(places.build()).arg("--parallel").arg(jobs.to_string());
    tools.environment(&mut build);
    run_with_steps(&mut build, 0.18, 0.97)?;
    if !places.exe().exists() {
        return Err("the build finished but made no BullyRecomp.exe".into());
    }
    std::fs::write(places.stamp(), stamp_text()).map_err(|e| e.to_string())?;
    progress(1.0, "Ready to play");
    Ok(())
}

/// the disc's files into data/game (once), checked to be the USA Bully disc
fn extract_disc(places: &Places, iso: &Path) -> Result<(), String> {
    let game = places.game();
    let fresh = find_xex(&game).is_err();
    if fresh {
        if !iso.is_file() {
            return Err(format!("{} isn't there", iso.display()));
        }
        let unpacking = places.data.join("game-unpacking");
        let _ = std::fs::remove_dir_all(&unpacking);
        let xdvdfs = places.install.join("xdvdfs.exe");
        run_quiet(Command::new(&xdvdfs).arg("unpack").arg(iso).arg(&unpacking), "unpacking the disc image")?;
        // the console's system update on the disc isn't the game, and isn't needed
        let _ = std::fs::remove_dir_all(unpacking.join("$SystemUpdate"));
        let _ = std::fs::remove_dir_all(&game);
        std::fs::rename(&unpacking, &game).map_err(|e| e.to_string())?;
    }
    let xex = std::fs::read(find_xex(&game)?).map_err(|e| e.to_string())?;
    let not_usa = region_name(&xex);
    if let (Some(TITLE_ID), Some(region)) = (title_id(&xex), not_usa) {
        // the European and Japanese discs share the title id, but their code is a different build
        if fresh {
            let _ = std::fs::remove_dir_all(&game);
        }
        return Err(format!(
            "this is the {region} disc of Bully: Scholarship Edition. Only the USA (NTSC-U) disc works for now: \
             BullyRecomp is made from its code, and other regions' code is different. \
             / Este es el disco {region}. Por ahora solo funciona el disco de EE. UU. (NTSC-U)."
        ));
    }
    match title_id(&xex) {
        Some(TITLE_ID) => Ok(()),
        Some(other) => {
            if fresh {
                let _ = std::fs::remove_dir_all(&game);
            }
            Err(format!("this disc is title {other:08X}, not Bully: Scholarship Edition (USA, {TITLE_ID:08X})"))
        }
        None => Err("the disc's default.xex couldn't be read: is this an Xbox 360 disc image?".into()),
    }
}

fn find_xex(game: &Path) -> Result<PathBuf, String> {
    std::fs::read_dir(game)
        .map_err(|_| "no game files yet".to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("default.xex")))
        .ok_or_else(|| "the disc has no default.xex".into())
}

/// the title id in an XEX2 header (its execution info, optional header 0x00040006)
fn title_id(xex: &[u8]) -> Option<u32> {
    let be = |at: usize| xex.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    if xex.get(0..4)? != b"XEX2" {
        return None;
    }
    let count = be(0x14)? as usize;
    (0..count.min(64)).find_map(|i| {
        let key = be(0x18 + i * 8)?;
        (key == 0x0004_0006).then(|| be(0x18 + i * 8 + 4)).flatten().and_then(|at| be(at as usize + 12))
    })
}

/// None for a disc that plays in North America; otherwise the region it's for. The regions are a
/// bit mask in the XEX2 security info (0x178 into it): 0xFF North America, 0xFF00 Japan and Asia,
/// 0xFF0000 Europe and Australia.
fn region_name(xex: &[u8]) -> Option<&'static str> {
    let be = |at: usize| xex.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let regions = be(be(0x10)? as usize + 0x178)?;
    if regions & 0xFF != 0 {
        None
    } else if regions & 0x00FF_0000 != 0 {
        Some("European (PAL)")
    } else if regions & 0xFF00 != 0 {
        Some("Japanese / Asian (NTSC-J)")
    } else {
        Some("non-USA")
    }
}

struct Tools {
    cmake: PathBuf,
    ninja: PathBuf,
    /// LLVM's bin folder, with clang for Windows (MSVC)
    llvm: PathBuf,
    /// the Windows SDK and MSVC libraries fetched by xwin, when Visual Studio's aren't on the PC
    sysroot: Option<PathBuf>,
}

impl Tools {
    fn find_or_fetch(places: &Places) -> Result<Tools, String> {
        let tools = places.tools();
        std::fs::create_dir_all(&tools).map_err(|e| e.to_string())?;
        // for testing: act like a PC with no compilers, so every tool is downloaded
        let fresh = std::env::var_os("BULLY_PC_FRESH_TOOLS").is_some();
        let cmake = match on_path("cmake.exe").or_else(|| existing(r"C:\Program Files\CMake\bin\cmake.exe")).filter(|_| !fresh) {
            Some(cmake) => cmake,
            None => fetch(&tools, "cmake", &CMAKE, "cmake.exe")?,
        };
        let ninja = match on_path("ninja.exe").filter(|_| !fresh) {
            Some(ninja) => ninja,
            None => fetch(&tools, "ninja", &NINJA, "ninja.exe")?,
        };
        let clang = existing(r"C:\Program Files\LLVM\bin\clang++.exe").filter(|c| !fresh && clang_major(c).is_some_and(|v| v >= 18));
        let llvm = match clang {
            Some(clang) => clang.parent().unwrap().to_path_buf(),
            None => {
                progress(0.05, "Downloading the free LLVM compiler (about 900 MB, once)");
                fetch(&tools, "llvm", &LLVM, "clang++.exe")?.parent().unwrap().to_path_buf()
            }
        };
        let sysroot = if !fresh && visual_studio_libraries() {
            None
        } else {
            let root = tools.join("winsdk");
            if !root.join("crt").is_dir() {
                progress(0.07, "Downloading Microsoft's Windows SDK and C++ libraries (about 700 MB, once)");
                let xwin = fetch(&tools, "xwin", &XWIN, "xwin.exe")?;
                run_quiet(
                    Command::new(xwin)
                        .args(["--accept-license", "--cache-dir"])
                        .arg(tools.join("xwin-cache"))
                        .args(["splat", "--use-winsysroot-style", "--preserve-ms-arch-notation", "--output"])
                        .arg(&root),
                    "the Windows SDK download",
                )?;
                let _ = std::fs::remove_dir_all(tools.join("xwin-cache"));
            }
            Some(root)
        };
        Ok(Tools { cmake, ninja, llvm, sysroot })
    }

    fn flags(&self) -> String {
        // newer Visual Studio libraries refuse clang versions older than themselves for no reason that matters here
        let mut flags = "-march=x86-64-v2 -D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH".to_string();
        if let Some(root) = &self.sysroot {
            flags += &format!(" -Xmicrosoft-windows-sys-root \"{}\" -fuse-ld=lld", cm(root));
        }
        flags
    }

    fn link_flags(&self) -> Option<String> {
        self.sysroot.as_ref().map(|root| format!("-fuse-ld=lld -Xmicrosoft-windows-sys-root \"{}\"", cm(root)))
    }

    /// the tools' folders first on PATH, so the build finds lld, llvm-rc and ninja
    fn environment(&self, command: &mut Command) {
        let mut path = std::ffi::OsString::new();
        for dir in [Some(self.llvm.clone()), self.ninja.parent().map(Path::to_path_buf), self.cmake.parent().map(Path::to_path_buf)].into_iter().flatten() {
            path.push(dir);
            path.push(";");
        }
        path.push(std::env::var_os("PATH").unwrap_or_default());
        command.env("PATH", path);
    }
}

/// a path as CMake wants it, with forward slashes
fn cm(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|dir| dir.join(name)).find(|p| p.is_file())
}

fn existing(path: &str) -> Option<PathBuf> {
    Some(PathBuf::from(path)).filter(|p| p.is_file())
}

fn clang_major(clang: &Path) -> Option<u32> {
    let out = Command::new(clang).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let version = text.split("clang version ").nth(1)?;
    version.split('.').next()?.trim().parse().ok()
}

/// Visual Studio (or its Build Tools) with the C++ tools, whose libraries clang uses by itself
fn visual_studio_libraries() -> bool {
    let vswhere = PathBuf::from(r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe");
    let Ok(out) = Command::new(vswhere)
        .args(["-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"])
        .output()
    else {
        return false;
    };
    !String::from_utf8_lossy(&out.stdout).trim().is_empty()
        && Path::new(r"C:\Program Files (x86)\Windows Kits\10\Include").is_dir()
}

/// the file is the published one, else it's deleted
fn check(file: &Path, sha256: &str) -> Result<(), String> {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    let mut open = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    std::io::copy(&mut open, &mut hash).map_err(|e| format!("{}: {e}", file.display()))?;
    drop(open);
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got == sha256 {
        return Ok(());
    }
    let _ = std::fs::remove_file(file);
    Err(format!(
        "the download {} is not the official file (its SHA-256 is {got}, it should be {sha256}), so it was deleted. \
         It may have been cut off or changed on the way: check your connection and run the setup again",
        file.file_name().unwrap_or_default().to_string_lossy()
    ))
}

/// downloads an archive into tools/<name> (once), checks it and finds the program in it
fn fetch(tools: &Path, name: &str, download: &Download, program: &str) -> Result<PathBuf, String> {
    let url = download.url;
    let dir = tools.join(name);
    if let Some(found) = find_file(&dir, program) {
        return Ok(found);
    }
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = tools.join(url.rsplit('/').next().unwrap());
    println!("Downloading {url}");
    // curl and tar come with Windows 10 and 11
    run_quiet(Command::new("curl.exe").args(["-L", "--fail", "--retry", "3", "-o"]).arg(&file).arg(url), "the download")?;
    check(&file, download.sha256)?;
    if url.ends_with(".tar.xz") {
        // the tar.exe in many Windows 10 and 11 versions can't read .xz ("Unrecognized archive format",
        // issue #2), so the launcher unpacks those itself
        progress_note("Unpacking the download");
        unpack_tar_xz(&file, &dir)?;
    } else {
        run_quiet(Command::new("tar.exe").arg("-xf").arg(&file).arg("-C").arg(&dir), "unpacking the download")?;
    }
    let _ = std::fs::remove_file(&file);
    find_file(&dir, program).ok_or_else(|| format!("{program} wasn't in {url}"))
}

fn unpack_tar_xz(file: &Path, dir: &Path) -> Result<(), String> {
    let input = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut archive = tar::Archive::new(xz2::read::XzDecoder::new_multi_decoder(std::io::BufReader::new(input)));
    let mut links = Vec::new();
    for entry in archive.entries().map_err(|e| format!("unpacking the download: {e}"))? {
        let mut entry = entry.map_err(|e| format!("unpacking the download: {e}"))?;
        let kind = entry.header().entry_type();
        if kind.is_symlink() || kind.is_hard_link() {
            // Windows needs admin rights for links: copy their targets once everything is out
            let path = entry.path().map_err(|e| e.to_string())?.into_owned();
            if let Ok(Some(target)) = entry.link_name() {
                links.push((path, target.into_owned(), kind.is_hard_link()));
            }
            continue;
        }
        entry.unpack_in(dir).map_err(|e| format!("unpacking the download: {e}"))?;
    }
    for (path, target, hard) in links {
        let to = dir.join(&path);
        let from = if hard { dir.join(&target) } else { to.parent().unwrap_or(dir).join(&target) };
        if from.is_file() && !to.exists() {
            let _ = std::fs::copy(&from, &to);
        }
    }
    Ok(())
}

fn progress_note(text: &str) {
    println!("{text}");
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).ok()?.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(name)) {
                return Some(path);
            }
        }
    }
    None
}

/// how many files to compile at once: about 2.5 GB of free memory each, so the PC never runs out
fn build_jobs() -> usize {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let free_gb = free_memory_gb().unwrap_or(4.0);
    ((free_gb / 2.5) as usize).clamp(1, cores.max(1))
}

fn free_memory_gb() -> Option<f64> {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory"])
        .output()
        .ok()?;
    let kb: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some(kb / 1024.0 / 1024.0)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?.filter_map(Result::ok) {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// runs a step, keeping its output for when it fails
fn run_quiet(command: &mut Command, what: &str) -> Result<(), String> {
    let out = command.output().map_err(|e| format!("{what} couldn't start: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text += &String::from_utf8_lossy(&out.stderr);
    let tail: Vec<&str> = text.lines().rev().take(25).collect();
    for line in tail.iter().rev() {
        println!("  {line}");
    }
    Err(format!("{what} failed"))
}

/// runs the build, turning ninja's [done/total] into progress between `from` and `to`
fn run_with_steps(command: &mut Command, from: f32, to: f32) -> Result<(), String> {
    let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let errors = child.stderr.take().map(|err| std::thread::spawn(move || BufReader::new(err).lines().map_while(Result::ok).collect::<Vec<_>>()));
    let mut recent: Vec<String> = Vec::new();
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some((done, total)) = line.strip_prefix('[').and_then(|l| l.split_once(']')).and_then(|(n, _)| n.split_once('/')) {
                if let (Ok(done), Ok(total)) = (done.parse::<f32>(), total.parse::<f32>()) {
                    if total > 0.0 {
                        progress(from + (to - from) * done / total, &format!("Building the game ({done}/{total})"));
                    }
                }
            }
            recent.push(line);
            if recent.len() > 40 {
                recent.remove(0);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        return Ok(());
    }
    for line in recent.iter().chain(errors.and_then(|e| e.join().ok()).unwrap_or_default().iter()).rev().take(30).collect::<Vec<_>>().into_iter().rev() {
        println!("  {line}");
    }
    Err("the build failed".into())
}

fn play(places: &Places) -> Result<(), String> {
    let exe = places.exe();
    if !exe.exists() {
        return Err("the game isn't built yet: run this without --play first".into());
    }
    let user = places.data.join("user");
    let cache = places.data.join("cache").join("shaders");
    let _ = std::fs::create_dir_all(&user);
    let _ = std::fs::create_dir_all(&cache);
    // a log RecompLauncher can show and send with a crash report
    let logs = places.data.join("logs");
    let _ = std::fs::create_dir_all(&logs);
    let ini = places.data.join("BullyRecomp.ini");
    no_unlimited_frame_rate(&ini);
    add_renderer_choice(&ini);
    copy_renderer_files(places);
    // SDL's controller mappings (8BitDo and other pads SDL doesn't know by itself): the game reads them from its
    // working folder
    let db = places.install.join("gamecontrollerdb.txt");
    if db.exists() {
        let _ = std::fs::copy(&db, places.data.join("gamecontrollerdb.txt"));
    }
    let renderer = automatic_renderer(&ini);
    let mut command = Command::new(&exe);
    command
        .arg(format!("--game_data_root={}", places.game().display()))
        .arg(format!("--user_data_root={}", user.display()))
        .arg(format!("--cache_root={}", cache.display()))
        .arg(format!("--bully_ini={}", places.data.join("BullyRecomp.ini").display()))
        .arg(format!("--log_file={}", logs.join("bully.log").display()))
        .current_dir(&places.data);
    let extra: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--game=") && a != "--play" && a != "--prepare").collect();
    // Automatic: a command-line flag wins over the INI, so the game gets the renderer picked for this PC
    if let Some(renderer) = renderer {
        if !extra.iter().any(|a| a.starts_with("--bully_renderer")) {
            command.arg(format!("--bully_renderer={renderer}"));
        }
    }
    if let Some(card) = graphics_card_to_use(&ini) {
        if !extra.iter().any(|a| a.starts_with("--d3d12_adapter")) {
            command.arg(format!("--d3d12_adapter={card}"));
        }
    }
    command.args(extra);
    println!("Starting Bully...");
    let status = command.status().map_err(|e| format!("the game couldn't start: {e}"))?;
    std::process::exit(status.code().unwrap_or(1));
}

/// Bully's game logic needs a frame limit: with `bully_fps_limit = 0` (unlimited) it crashed loading the first
/// cutscene (issue #1). An INI set to 0, by hand or by an older version's "Off" choice, goes back to 60.
fn no_unlimited_frame_rate(ini: &Path) {
    let Ok(text) = std::fs::read_to_string(ini) else { return };
    if let Some(fixed) = with_frame_limit(&text) {
        let tmp = ini.with_extension("ini.tmp");
        if std::fs::write(&tmp, fixed).is_ok() {
            let _ = std::fs::rename(&tmp, ini);
            println!("The frame limit was off, which crashes Bully: set it back to 60.");
        }
    }
}

/// The optional ReGPU renderer (rexgpu-regpu.dll and the shader compiler it uses) goes beside the game, where
/// the game looks for it. Copied on every start, so an update reaches a game that was built before.
fn copy_renderer_files(places: &Places) {
    let from = places.install.join("regpu");
    let Ok(files) = std::fs::read_dir(&from) else { return };
    for file in files.flatten() {
        let path = file.path();
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("dll")) {
            continue;
        }
        let to = places.build().join(file.file_name());
        let same = match (std::fs::metadata(&path), std::fs::metadata(&to)) {
            (Ok(a), Ok(b)) => a.len() == b.len() && a.modified().ok() == b.modified().ok(),
            _ => false,
        };
        if !same && std::fs::copy(&path, &to).is_err() {
            println!("Couldn't copy {} beside the game: the fast renderer may not be there.", path.display());
        }
    }
}

/// An INI from an older version has no renderer line: one is added (Automatic), so the choice is there to
/// change. One that still has v0.1.4's untouched default (standard, under its "(the default)" comment) moves to
/// Automatic once: Bully runs at about 30 fps on handhelds with the standard renderer, and at 60 with ReGPU.
fn add_renderer_choice(ini: &Path) {
    let Ok(text) = std::fs::read_to_string(ini) else { return };
    let renderer = with_renderer_choice(&text).or_else(|| with_old_default_moved(&text));
    let language = with_language_choice(renderer.as_deref().unwrap_or(&text));
    if let Some(added) = language.or(renderer) {
        let tmp = ini.with_extension("ini.tmp");
        if std::fs::write(&tmp, added).is_ok() {
            let _ = std::fs::rename(&tmp, ini);
        }
    }
}

const LANGUAGE: [&str; 5] = [
    "[Game]",
    "; The language of the game's texts and subtitles: 1 = English, 3 = German, 4 = French, 5 = Spanish, 6 = Italian",
    "; (what the console's own language setting was)",
    "user_language = 1",
    "",
];

/// The same for the language: an INI without the line gets it, first in the file in a [Game] part of its own, where
/// RecompLauncher's Language setting looks for it
fn with_language_choice(text: &str) -> Option<String> {
    if ini_value(text, "user_language").is_some() {
        return None;
    }
    let mut lines: Vec<&str> = text.lines().collect();
    // after the comments at the top, before the first part
    let at = lines.iter().position(|line| line.trim_start().starts_with('[')).unwrap_or(lines.len());
    lines.splice(at..at, LANGUAGE);
    Some(lines.join("\n") + "\n")
}

fn with_renderer_choice(text: &str) -> Option<String> {
    let has = text.lines().any(|line| {
        let line = line.split([';', '#']).next().unwrap_or("");
        line.split_once('=').is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("bully_renderer"))
    });
    if has {
        return None;
    }
    // in [Graphics], where RecompLauncher's Renderer setting looks for it (a second copy elsewhere would be
    // the same setting twice, which the game refuses)
    let mut lines: Vec<&str> = text.lines().collect();
    match lines.iter().position(|line| line.trim().eq_ignore_ascii_case("[graphics]")) {
        Some(at) => lines.splice(at + 1..at + 1, CHOICE),
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push("");
            }
            lines.push("[Graphics]");
            lines.splice(lines.len()..lines.len(), CHOICE)
        }
    };
    Some(lines.join("\n") + "\n")
}

const CHOICE: [&str; 4] = [
    "; Renderer: auto (the default: regpu with built-in graphics, such as handhelds, a card with 4 GB or less, or",
    "; a resolution_scale above 1; standard otherwise), standard, or regpu (ReGPU: about twice as fast, experimental). If regpu fails",
    "; to start, the next launch goes back to standard by itself.",
    "bully_renderer = auto",
];

/// v0.1.4 wrote `bully_renderer = standard` under this comment; still that way, it becomes Automatic
fn with_old_default_moved(text: &str) -> Option<String> {
    const OLD: [&str; 3] = [
        "; Renderer: standard (the default) or regpu (ReGPU: experimental, about twice as fast on",
        "; low-power PCs). If regpu fails to start, the next launch goes back to standard by itself.",
        "bully_renderer = standard",
    ];
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.windows(3).position(|w| w.iter().zip(OLD).all(|(line, old)| line.trim() == old))?;
    let mut moved: Vec<&str> = lines[..at].to_vec();
    moved.extend(CHOICE);
    moved.extend(&lines[at + 3..]);
    Some(moved.join("\n") + "\n")
}

/// `bully_renderer = auto` (or none at all) picks for this PC: ReGPU when every graphics adapter is built into
/// the processor (handhelds, thin laptops), where the standard renderer manages about 30 fps; the standard one
/// with a graphics card, unless it is a small one: an RX 6550M ran at 13 to 20 fps with it and 38 to 48 with ReGPU.
/// Above 720p it is ReGPU on every card: the standard renderer's speed falls with the pixels (single digits at
/// 1440p on an RTX 5080, steady at 720p).
/// None when the INI names a renderer itself.
fn automatic_renderer(ini: &Path) -> Option<&'static str> {
    let text = std::fs::read_to_string(ini).unwrap_or_default();
    let chosen = ini_value(&text, "bully_renderer");
    if chosen.as_deref().is_some_and(|c| c != "auto" && !c.is_empty()) {
        return None;
    }
    let names = graphics_adapters();
    let small = dxgi::adapters().iter().find(|a| is_graphics_card(&a.name)).is_some_and(|a| a.memory <= SMALL_CARD);
    let pick = if names.is_empty() || (names.iter().any(|name| is_graphics_card(name)) && !small) && !above_720p(&text) { "standard" } else { "regpu" };
    println!("Renderer: automatic, {pick} for {}", if names.is_empty() { "this PC".to_string() } else { names.join(" + ") });
    Some(pick)
}

/// The value of a setting in the INI, in lower case; the last one counts, as in the game
fn ini_value(text: &str, name: &str) -> Option<String> {
    text.lines().filter_map(|line| {
        let line = line.split([';', '#']).next().unwrap_or("");
        let (key, value) = line.split_once('=')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim().trim_matches('"').to_ascii_lowercase())
    }).last()
}

fn above_720p(ini: &str) -> bool {
    ini_value(ini, "resolution_scale").is_some_and(|v| v == "max" || v.parse::<f32>().is_ok_and(|n| n > 1.0))
}

/// The number of the graphics card for the game's `d3d12_adapter`, when Windows lists built-in graphics before it, as
/// on most laptops with both: the game takes the first one, and Bully ran at 20 fps on it with the card idle beside
/// it. None when the first is right already, there is no card, or the INI chooses one itself.
fn graphics_card_to_use(ini: &Path) -> Option<usize> {
    let text = std::fs::read_to_string(ini).unwrap_or_default();
    let chosen = text.lines().any(|line| {
        let line = line.split([';', '#']).next().unwrap_or("");
        line.split_once('=').is_some_and(|(key, value)| {
            key.trim().eq_ignore_ascii_case("d3d12_adapter") && value.trim().parse::<i32>().is_ok_and(|n| n >= 0)
        })
    });
    if chosen {
        return None;
    }
    let names: Vec<String> = dxgi::adapters().into_iter().map(|a| a.name).collect();
    let card = card_after_built_in(&names)?;
    println!("Graphics card: {}", names[card]);
    Some(card)
}

fn card_after_built_in(names: &[String]) -> Option<usize> {
    names.iter().position(|name| is_graphics_card(name)).filter(|at| *at > 0)
}

/// Windows' graphics adapters in the order the game counts them (IDXGIFactory1::EnumAdapters1)
mod dxgi {
    use std::ffi::c_void;

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    const FACTORY1: Guid = Guid(0x770a_ae78, 0xf26f, 0x4dba, [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87]);

    #[derive(Debug, Default)]
    pub struct Adapter {
        pub name: String,
        pub memory: usize,
    }

    /// DXGI_ADAPTER_DESC1
    #[repr(C)]
    struct Description {
        name: [u16; 128],
        ids: [u32; 4],
        memory: [usize; 3],
        luid: [u32; 2],
        flags: u32,
    }

    #[link(name = "dxgi")]
    extern "system" {
        fn CreateDXGIFactory1(id: *const Guid, factory: *mut *mut c_void) -> i32;
    }

    /// the function at `slot` of a COM object's table
    unsafe fn method(object: *mut c_void, slot: usize) -> *const c_void {
        *(*(object as *const *const *const c_void)).add(slot)
    }

    unsafe fn release(object: *mut c_void) {
        let release: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(method(object, 2));
        release(object);
    }

    pub fn adapters() -> Vec<Adapter> {
        let mut names = Vec::new();
        // SAFETY: the slots and the layout above are DXGI 1.1's, which every Windows 10 and 11 has
        unsafe {
            let mut factory = std::ptr::null_mut();
            if CreateDXGIFactory1(&FACTORY1, &mut factory) < 0 || factory.is_null() {
                return names;
            }
            let next: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = std::mem::transmute(method(factory, 12));
            for at in 0..16 {
                let mut adapter = std::ptr::null_mut();
                if next(factory, at, &mut adapter) < 0 || adapter.is_null() {
                    break;
                }
                let describe: extern "system" fn(*mut c_void, *mut Description) -> i32 = std::mem::transmute(method(adapter, 10));
                let mut about: Description = std::mem::zeroed();
                let known = describe(adapter, &mut about) >= 0;
                release(adapter);
                let end = about.name.iter().position(|c| *c == 0).unwrap_or(about.name.len());
                // one that can't be described still counts, or the numbers after it would be off
                names.push(if known { Adapter { name: String::from_utf16_lossy(&about.name[..end]), memory: about.memory[0] } } else { Adapter::default() });
            }
            release(factory);
        }
        names
    }
}

/// graphics cards with this much memory or less count as small: 4 GB, with some room for how it's reported
const SMALL_CARD: usize = 4400 << 20;

fn graphics_adapters() -> Vec<String> {
    let Ok(out) = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name"])
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.to_ascii_lowercase().contains("basic display"))
        .map(str::to_owned)
        .collect()
}

/// a separate graphics card, by its name: GeForce / RTX / GTX / Quadro, Radeon RX / Pro / VII, Intel Arc A / B
fn is_graphics_card(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty() && *w != "tm" && *w != "r").collect();
    let after = |first: &str, next: &[&str]| {
        words.windows(2).any(|w| w[0] == first && next.iter().any(|n| w[1].starts_with(n)))
    };
    words.iter().any(|w| matches!(*w, "geforce" | "rtx" | "gtx" | "quadro" | "titan" | "tesla"))
        || after("radeon", &["rx", "pro", "vii", "r9", "r7", "hd"])
        || (after("arc", &["a", "b"]) && !name.contains("arc(tm) graphics") && !name.contains("arc graphics"))
}

fn with_frame_limit(text: &str) -> Option<String> {
    let mut changed = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let (key, value) = line.split_once('=').unwrap_or((line, ""));
            let value = value.split(';').next().unwrap_or("").trim();
            if key.trim() == "bully_fps_limit" && value.parse::<i64>().is_ok_and(|v| v <= 0) {
                changed = true;
                "bully_fps_limit = 60".to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    changed.then(|| lines.join("\n") + "\n")
}

fn pause() {
    println!("Press Enter to close.");
    let _ = std::io::stdin().read_line(&mut String::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_choice_added_once() {
        let old = "[Graphics]\nresolution_scale = 1\n\n[Audio]\naudio_mute = false\n";
        let added = with_renderer_choice(old).unwrap();
        assert!(added.starts_with("[Graphics]\n; Renderer"));
        assert!(added.contains("\nbully_renderer = auto\nresolution_scale = 1\n\n[Audio]\naudio_mute = false\n"));
        assert_eq!(with_renderer_choice(&added), None);
        assert_eq!(with_renderer_choice("bully_renderer = regpu ; mine\n"), None);
        // a comment that only mentions it doesn't count; with no [Graphics], one is added
        let bare = with_renderer_choice("; bully_renderer = regpu\n").unwrap();
        assert!(bare.ends_with(&format!("\n[Graphics]\n{}\n", CHOICE.join("\n"))));
    }

    #[test]
    fn language_choice_added_once() {
        let old = "; settings\n\n[Graphics]\nresolution_scale = 1\n";
        let added = with_language_choice(old).unwrap();
        assert_eq!(added, format!("; settings\n\n{}\n[Graphics]\nresolution_scale = 1\n", LANGUAGE.join("\n")));
        assert_eq!(with_language_choice(&added), None);
        assert_eq!(with_language_choice("[Mine]\nuser_language = 4\n"), None);
    }

    #[test]
    fn old_default_becomes_automatic_once() {
        let old = "[Graphics]\n; Renderer: standard (the default) or regpu (ReGPU: experimental, about twice as fast on\n; low-power PCs). If regpu fails to start, the next launch goes back to standard by itself.\nbully_renderer = standard\nresolution_scale = 1\n";
        let moved = with_old_default_moved(old).unwrap();
        assert_eq!(moved, format!("[Graphics]\n{}\nresolution_scale = 1\n", CHOICE.join("\n")));
        assert_eq!(with_old_default_moved(&moved), None);
        assert_eq!(with_renderer_choice(&moved), None);
        // a standard chosen without the old comment above it stays
        assert_eq!(with_old_default_moved("[Graphics]\nbully_renderer = standard\n"), None);
    }

    #[test]
    fn above_720p_is_read_from_the_ini() {
        assert!(above_720p("[Graphics]\nresolution_scale = 2 ; mine\n"));
        assert!(above_720p("resolution_scale = \"max\"\n"));
        assert!(above_720p("resolution_scale = 1\nresolution_scale = 3\n"));
        assert!(!above_720p("resolution_scale = 1\n; resolution_scale = 2\n"));
        assert!(!above_720p(""));
    }

    #[test]
    fn graphics_cards_by_name() {
        for card in ["NVIDIA GeForce RTX 4060 Ti", "AMD Radeon(TM) RX 6550M", "AMD Radeon RX 7900 XTX", "Intel(R) Arc(TM) A770 Graphics", "NVIDIA RTX A2000", "AMD Radeon Pro W6800"] {
            assert!(is_graphics_card(card), "{card}");
        }
        for built_in in ["AMD Radeon(TM) Graphics", "AMD Radeon 890M Graphics", "AMD Radeon 780M Graphics", "Intel(R) UHD Graphics", "Intel(R) Iris(R) Xe Graphics", "Intel(R) Arc(TM) Graphics", "AMD Custom GPU 0405", "AMD Radeon(TM) 8060S Graphics"] {
            assert!(!is_graphics_card(built_in), "{built_in}");
        }
    }

    #[test]
    fn the_card_behind_built_in_graphics_is_used() {
        let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(card_after_built_in(&names(&["AMD Radeon(TM) Graphics", "AMD Radeon RX 6550M", "Microsoft Basic Render Driver"])), Some(1));
        assert_eq!(card_after_built_in(&names(&["NVIDIA GeForce RTX 4080", "Intel(R) UHD Graphics 770"])), None);
        assert_eq!(card_after_built_in(&names(&["AMD Radeon(TM) Graphics", "Microsoft Basic Render Driver"])), None);
        assert_eq!(card_after_built_in(&[]), None);
        println!("this PC: {:?}", dxgi::adapters());
    }

    #[test]
    fn frame_limit_off_goes_back_to_60() {
        let ini = "[Performance]\n; comment\nbully_fps_limit = 0\nvsync = true\n";
        assert_eq!(with_frame_limit(ini).unwrap(), "[Performance]\n; comment\nbully_fps_limit = 60\nvsync = true\n");
        assert!(with_frame_limit("bully_fps_limit = 60\n").is_none());
        assert!(with_frame_limit("bully_fps_limit = 30 ; half\n").is_none());
        assert!(with_frame_limit("bully_fps_limit_other = 0\n").is_none());
    }

    #[test]
    fn reads_the_title_id() {
        let mut xex = vec![0u8; 0x200];
        xex[0..4].copy_from_slice(b"XEX2");
        xex[0x14..0x18].copy_from_slice(&2u32.to_be_bytes());
        xex[0x18..0x1C].copy_from_slice(&0x0001_0001u32.to_be_bytes());
        xex[0x20..0x24].copy_from_slice(&0x0004_0006u32.to_be_bytes());
        xex[0x24..0x28].copy_from_slice(&0x100u32.to_be_bytes());
        xex[0x10C..0x110].copy_from_slice(&TITLE_ID.to_be_bytes());
        assert_eq!(title_id(&xex), Some(TITLE_ID));
        assert_eq!(title_id(b"nope"), None);
    }

    #[test]
    fn a_download_that_is_not_the_published_file_is_deleted() {
        let file = std::env::temp_dir().join("bully-pc-check-test.bin");
        std::fs::write(&file, b"abc").unwrap();
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(check(&file, abc).is_ok() && file.is_file());
        std::fs::write(&file, b"abd").unwrap();
        assert!(check(&file, abc).unwrap_err().contains("not the official file"));
        assert!(!file.exists());
    }

    /// the real downloads against their pins, by hand (needs the network): cargo test -- --ignored
    #[test]
    #[ignore]
    fn the_small_tools_match_their_pins() {
        let tools = std::env::temp_dir().join("bully-pc-fetch-test");
        let _ = std::fs::remove_dir_all(&tools);
        std::fs::create_dir_all(&tools).unwrap();
        for (name, download, program) in [("cmake", &CMAKE, "cmake.exe"), ("ninja", &NINJA, "ninja.exe"), ("xwin", &XWIN, "xwin.exe")] {
            fetch(&tools, name, download, program).unwrap();
        }
        assert!(fetch(&tools, "bad", &Download { url: NINJA.url, sha256: XWIN.sha256 }, "ninja.exe").is_err());
        let _ = std::fs::remove_dir_all(&tools);
    }

    #[test]
    fn tells_the_regions_apart() {
        let disc = |regions: u32| {
            let mut xex = vec![0u8; 0x300];
            xex[0..4].copy_from_slice(b"XEX2");
            xex[0x10..0x14].copy_from_slice(&0x88u32.to_be_bytes());
            xex[0x88 + 0x178..0x88 + 0x17C].copy_from_slice(&regions.to_be_bytes());
            xex
        };
        assert_eq!(region_name(&disc(0x0000_00FF)), None); // the USA disc
        assert_eq!(region_name(&disc(0xFFFF_FFFF)), None); // region free
        assert_eq!(region_name(&disc(0x00FE_0000)), Some("European (PAL)"));
        assert_eq!(region_name(&disc(0x0000_FF00)), Some("Japanese / Asian (NTSC-J)"));
        assert_eq!(region_name(b"XEX2"), None); // too short to tell: the title id check decides
    }
}
