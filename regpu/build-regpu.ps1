# Builds rexgpu-regpu.dll, Bully's optional ReGPU renderer, against an installed ReXGlue SDK (the one the
# release zip carries in rexglue\). Adapted from ssx-recomp's scripts/build-regpu.ps1 (MIT).
# Needs Visual Studio's C++ tools (with the Windows SDK's fxc.exe), LLVM's clang, CMake, Ninja and Python 3.
# Downloads ReGPU at the pinned commit and AMD's FSR1 shader headers, applies patches\regpu-*.patch,
# and puts the DLL, Microsoft's d3dcompiler_47.dll and the licences in -Out. Contains no game code.
#   powershell -ExecutionPolicy Bypass -File regpu\build-regpu.ps1 -Sdk <rexglue install> -Out <folder>
param([Parameter(Mandatory)][string]$Sdk, [Parameter(Mandatory)][string]$Out, [string]$Work)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
if (-not $Work) { $Work = Join-Path $here 'work' }
$ReGpuCommit = '9171c2f7a0942f2fef963bcd6c69fe7e61054495'      # rexglue-driver branch, as ssx-recomp
$FfxCommit = '7539ae8b6568ad29ed78a753404351daf3b5cca7'        # AMD FSR SDK 2.4.0
$FfxFiles = @('api/internal/gpu/ffx_common_types.h', 'api/internal/gpu/ffx_core.h', 'api/internal/gpu/ffx_core_cpu.h',
              'api/internal/gpu/ffx_core_gpu_common.h', 'api/internal/gpu/ffx_core_gpu_common_half.h',
              'api/internal/gpu/ffx_core_hlsl.h', 'api/internal/gpu/ffx_core_portability.h',
              'upscalers/fsr3/include/gpu/fsr1/ffx_fsr1.h')

$Sdk = (Resolve-Path $Sdk).Path
if (-not (Test-Path "$Sdk\include\rex\ppc\context.h")) { throw "No ReXGlue SDK in $Sdk." }
New-Item -ItemType Directory -Force $Work, $Out | Out-Null
# full paths: git's GIT_CEILING_DIRECTORIES ignores a relative one, and git apply run inside another
# repository (this one, on GitHub) skips every change it thinks is outside it, without an error
$Work = (Resolve-Path $Work).Path
$Out = (Resolve-Path $Out).Path
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

# ReGPU at the pinned commit with the patches applied (fetched again when they change)
$regpu = "$Work\regpu-$($ReGpuCommit.Substring(0, 7))"
$patches = @(Get-ChildItem "$here\patches\regpu-*.patch" | Sort-Object Name)
$stamp = ($patches | ForEach-Object { "$($_.Name) $((Get-FileHash $_.FullName).Hash)" }) -join "`n"
if ((Test-Path "$regpu\.bully-patches") -and ((Get-Content "$regpu\.bully-patches" -Raw).Trim() -ne $stamp.Trim())) {
    Remove-Item $regpu -Recurse -Force
}
if (-not (Test-Path "$regpu\.bully-patches")) {
    Write-Host "==> Downloading ReGPU $($ReGpuCommit.Substring(0, 7))"
    Remove-Item $regpu -Recurse -Force -ErrorAction SilentlyContinue
    $zip = "$Work\regpu.zip"
    Invoke-WebRequest "https://github.com/zer0ducksgiven/ReGPU/archive/$ReGpuCommit.zip" -OutFile $zip -UseBasicParsing
    Remove-Item "$Work\ReGPU-$ReGpuCommit" -Recurse -Force -ErrorAction SilentlyContinue
    Expand-Archive $zip $Work -Force
    Move-Item "$Work\ReGPU-$ReGpuCommit" $regpu
    Remove-Item $zip
    $env:GIT_CEILING_DIRECTORIES = $Work
    foreach ($p in $patches) {
        # --verbose names every file; a "Skipped patch" means git left a change out
        $ErrorActionPreference = 'Continue'  # (git writes its progress to stderr)
        $said = (git -C $regpu apply --verbose --whitespace=nowarn $p.FullName 2>&1 | ForEach-Object { "$_" }) -join "`n"
        $ErrorActionPreference = 'Stop'
        if ($LASTEXITCODE) { throw "Applying $($p.Name) failed:`n$said" }
        if ($said -match 'Skipped patch' -or $said -notmatch 'Applied patch') { throw "$($p.Name) wasn't applied:`n$said" }
    }
    Set-Content "$regpu\.bully-patches" $stamp
}

# the FidelityFX FSR 1 shader headers (MIT), the only part of the FidelityFX SDK ReGPU needs
$ffx = "$Work\fidelityfx-$($FfxCommit.Substring(0, 7))\Kits\FidelityFX"
foreach ($f in $FfxFiles) {
    $file = "$ffx\$($f -replace '/', '\')"
    if (Test-Path $file) { continue }
    New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null
    Invoke-WebRequest "https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/$FfxCommit/Kits/FidelityFX/$f" -OutFile $file -UseBasicParsing
}
$ffxLicence = "$Work\LICENSE-FidelityFX.txt"
if (-not (Test-Path $ffxLicence)) {
    # the SDK has no licence file of its own at this commit: the MIT notice at the top of its FSR1 header
    $notice = (Get-Content "$ffx\upscalers\fsr3\include\gpu\fsr1\ffx_fsr1.h" -TotalCount 21) -replace '^// ?', ''
    Set-Content $ffxLicence $notice
}
$regpuLicence = "$Work\LICENSE-ReGPU.txt"
if (-not (Test-Path $regpuLicence)) { Copy-Item "$regpu\LICENSE" $regpuLicence }

# the compiler environment: MSVC libraries and the Windows SDK (fxc), LLVM's clang
if (-not $env:VSCMD_VER) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    cmd /c "`"$vsPath\VC\Auxiliary\Build\vcvars64.bat`" >nul 2>&1 && set" | ForEach-Object {
        if ($_ -match '^([^=]+)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2] }
    }
}
if (Test-Path "$env:ProgramFiles\LLVM\bin\clang++.exe") { $env:PATH = "$env:ProgramFiles\LLVM\bin;$env:PATH" }
if (-not (Get-Command fxc.exe -ErrorAction SilentlyContinue)) { throw "fxc.exe (Windows SDK) not found." }

Write-Host "==> Building rexgpu-regpu.dll"
$ErrorActionPreference = 'Continue'  # CMake writes warnings to stderr
$build = "$Work\build"
cmake -S $here -B $build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_CXX_COMPILER=clang++ `
    "-DCMAKE_CXX_FLAGS=-march=x86-64-v2" "-DCMAKE_PREFIX_PATH=$Sdk" "-DBULLY_REGPU_SOURCE=$regpu" `
    "-DBULLY_REXGLUE_SDK=$Sdk" "-DREGPU_FFX=$ffx"
if ($LASTEXITCODE) { throw "CMake configure failed." }
cmake --build $build
if ($LASTEXITCODE) { throw "Build failed." }

Copy-Item "$build\rexgpu-regpu.dll" $Out
Copy-Item "${env:ProgramFiles(x86)}\Windows Kits\10\Redist\D3D\x64\d3dcompiler_47.dll" $Out
Copy-Item $regpuLicence, $ffxLicence, "$here\LICENSE-Glue2GPU.txt", "$here\LICENSE-ssx-recomp.txt" $Out
Write-Host "==> Done: $Out\rexgpu-regpu.dll"
