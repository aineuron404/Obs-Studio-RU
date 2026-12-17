# SPDX-License-Identifier: GPL-2.0-or-later
# Cross-compiles LuaJIT 2.1 for Android arm64-v8a (shared libluajit-5.1.so) and stages SWIG 4.
# Host codegen tools (minilua/buildvm) are built with the portable w64devkit GCC.
[CmdletBinding()]
param([string]$SdkRoot)
. (Join-Path $PSScriptRoot 'common.ps1')
$SdkRoot = Resolve-AndroidSdk $SdkRoot
$ErrorActionPreference = 'Stop'

$tools = Join-Path $ProjectRoot 'tools'
$downloads = Join-Path $tools 'downloads'
$devkit = Join-Path $tools 'w64devkit'
$swigRoot = Join-Path $tools 'swig'
$lock = Get-Content -LiteralPath (Join-Path $ProjectRoot 'dependencies-lock.json') -Raw | ConvertFrom-Json
$w64Lock = $lock.hostTools.w64devkit
$swigLock = $lock.hostTools.swigwin
if (-not $w64Lock -or -not $w64Lock.sha256 -or -not $swigLock -or -not $swigLock.sha256) {
    throw 'dependencies-lock.json must pin hostTools.w64devkit and hostTools.swigwin SHA-256 digests.'
}
function Assert-ToolHash([string]$Path, [string]$Expected) {
    $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $Expected.ToLowerInvariant()) {
        Remove-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
        throw "SHA-256 mismatch for $(Split-Path -Leaf $Path): expected $Expected, got $actual"
    }
}
$hostGcc = Join-Path $devkit 'bin/gcc.exe'
if (-not (Test-Path -LiteralPath $hostGcc)) {
    $sfx = Join-Path $downloads 'w64devkit-x64-2.12.0.7z.exe'
    if (-not (Test-Path -LiteralPath $sfx)) {
        New-Item -ItemType Directory -Force -Path $downloads | Out-Null
        & curl.exe -fSL -o $sfx $w64Lock.url
        if ($LASTEXITCODE) { throw 'w64devkit download failed' }
    }
    Assert-ToolHash $sfx $w64Lock.sha256
    $p = Start-Process -FilePath $sfx -ArgumentList @("-o`"$tools`"", '-y') -Wait -PassThru -WindowStyle Hidden
    if ($p.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $hostGcc)) { throw "w64devkit extraction failed ($($p.ExitCode))" }
}
$swigExe = Join-Path $swigRoot 'swigwin-4.3.0/swig.exe'
if (-not (Test-Path -LiteralPath $swigExe)) {
    $zip = Join-Path $downloads 'swigwin-4.3.0.zip'
    if (-not (Test-Path -LiteralPath $zip)) {
        New-Item -ItemType Directory -Force -Path $downloads | Out-Null
        & curl.exe -fSL -o $zip $swigLock.url
        if ($LASTEXITCODE) { throw 'SWIG download failed' }
    }
    Assert-ToolHash $zip $swigLock.sha256
    New-Item -ItemType Directory -Force -Path $swigRoot | Out-Null
    Expand-Archive -LiteralPath $zip -DestinationPath $swigRoot -Force
    if (-not (Test-Path -LiteralPath $swigExe)) { throw 'SWIG extraction failed' }
}

$upstream = Join-Path $ProjectRoot 'upstream/deps/luajit'
if (-not (Test-Path -LiteralPath (Join-Path $upstream 'src/lj_api.c'))) { throw "LuaJIT source missing at $upstream" }
$work = Join-Path $ProjectRoot 'out/deps/build-luajit'
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
New-Item -ItemType Directory -Force -Path $work | Out-Null
Copy-Item -Path (Join-Path $upstream 'src') -Destination $work -Recurse
Copy-Item -Path (Join-Path $upstream 'dynasm') -Destination $work -Recurse
$src = Join-Path $work 'src'

$ndkBin = "$SdkRoot/ndk/29.0.14206865/toolchains/llvm/prebuilt/windows-x86_64/bin"
$clang = Join-Path $ndkBin 'clang.exe'
$ar = Join-Path $ndkBin 'llvm-ar.exe'
$targetFlags = @('--target=aarch64-linux-android29', '-fPIC')

function Run([string]$exe, [string[]]$argv) {
    & $exe @argv
    if ($LASTEXITCODE) { throw "$([IO.Path]::GetFileName($exe)) failed ($LASTEXITCODE): $($argv -join ' ')" }
}

Push-Location $src
try {
    $env:PATH = (Join-Path $devkit 'bin') + ';' + $env:PATH
    # 1. Target architecture probe (same as LuaJIT Makefile TARGET_TESTARCH)
    $testArch = (& $clang @targetFlags -E -dM lj_arch.h) -join "`n"
    if ($LASTEXITCODE) { throw 'lj_arch.h probe failed' }
    $def = @{}
    foreach ($m in [regex]::Matches($testArch, '(?m)^#define\s+(LJ_\w+)\s*(.*)$')) { $def[$m.Groups[1].Value] = $m.Groups[2].Value.Trim() }
    if (-not $def.ContainsKey('LJ_TARGET_ARM64')) { throw 'Probe did not detect LJ_TARGET_ARM64' }
    $dasm = @('-D', 'ENDIAN_LE', '-D', 'P64')
    if ($def['LJ_HASJIT'] -eq '1') { $dasm += @('-D', 'JIT') }
    if ($def['LJ_HASFFI'] -eq '1') { $dasm += @('-D', 'FFI') }
    if ($def['LJ_DUALNUM'] -eq '1') { $dasm += @('-D', 'DUALNUM') }
    $tarch = @('-DLUAJIT_TARGET=LUAJIT_ARCH_arm64')
    if ($def['LJ_ARCH_HASFPU'] -eq '1') { $dasm += @('-D', 'FPU'); $tarch += '-DLJ_ARCH_HASFPU=1' } else { $tarch += '-DLJ_ARCH_HASFPU=0' }
    if ($def['LJ_ABI_SOFTFP'] -ne '1') { $dasm += @('-D', 'HFABI'); $tarch += '-DLJ_ABI_SOFTFP=0' } else { $tarch += '-DLJ_ABI_SOFTFP=1' }
    if ($def['LJ_ABI_PAUTH'] -eq '1') { $dasm += @('-D', 'PAUTH'); $tarch += '-DLJ_ABI_PAUTH=1' }
    if ($def['LJ_ABI_BRANCH_TRACK'] -eq '1') { $dasm += @('-D', 'BRANCH_TRACK'); $tarch += '-DLJ_ABI_BRANCH_TRACK=1' }
    $ver = $def['LJ_ARCH_VERSION']; if (-not $ver) { $ver = '80' }
    $dasm += @('-D', "VER=$ver")

    # 2. Host tools
    Run $hostGcc @('-O2', '-o', 'host/minilua.exe', 'host/minilua.c', '-lm')
    Run (Join-Path $src 'host/minilua.exe') (@('../dynasm/dynasm.lua', '-LN') + $dasm + @('-o', 'host/buildvm_arch.h', 'vm_arm64.dasc'))
    $relver = (& git -C $upstream show -s --format=%ct 2>$null)
    if (-not $relver) { $relver = (Get-Content -LiteralPath (Join-Path $upstream '.relver') -Raw).Trim() }
    Set-Content -LiteralPath 'luajit_relver.txt' -Value $relver -Encoding ascii
    Run (Join-Path $src 'host/minilua.exe') @('host/genversion.lua')
    $buildvmSrc = @('host/buildvm.c', 'host/buildvm_asm.c', 'host/buildvm_peobj.c', 'host/buildvm_lib.c', 'host/buildvm_fold.c')
    Run $hostGcc (@('-O2', '-I.', '-I../dynasm', '-DLUAJIT_OS=LUAJIT_OS_LINUX') + $tarch + $buildvmSrc + @('-o', 'host/buildvm.exe'))
    $buildvm = Join-Path $src 'host/buildvm.exe'
    $allLib = @('lib_base.c', 'lib_math.c', 'lib_bit.c', 'lib_string.c', 'lib_table.c', 'lib_io.c', 'lib_os.c', 'lib_package.c', 'lib_debug.c', 'lib_jit.c', 'lib_ffi.c', 'lib_buffer.c')
    Run $buildvm @('-m', 'elfasm', '-o', 'lj_vm.S')
    Run $buildvm (@('-m', 'bcdef', '-o', 'lj_bcdef.h') + $allLib)
    Run $buildvm (@('-m', 'ffdef', '-o', 'lj_ffdef.h') + $allLib)
    Run $buildvm (@('-m', 'libdef', '-o', 'lj_libdef.h') + $allLib)
    Run $buildvm (@('-m', 'recdef', '-o', 'lj_recdef.h') + $allLib)
    New-Item -ItemType Directory -Force -Path 'jit' | Out-Null
    Run $buildvm (@('-m', 'vmdef', '-o', 'jit/vmdef.lua') + $allLib)
    Run $buildvm @('-m', 'folddef', '-o', 'lj_folddef.h', 'lj_opt_fold.c')

    # 3. Target build (arm64 Android, shared object -> single VM shared by obs-scripting + obslua)
    $core = @('lj_assert', 'lj_gc', 'lj_err', 'lj_char', 'lj_bc', 'lj_obj', 'lj_buf', 'lj_str', 'lj_tab', 'lj_func', 'lj_udata',
        'lj_meta', 'lj_debug', 'lj_prng', 'lj_state', 'lj_dispatch', 'lj_vmevent', 'lj_vmmath', 'lj_strscan', 'lj_strfmt',
        'lj_strfmt_num', 'lj_serialize', 'lj_api', 'lj_profile', 'lj_lex', 'lj_parse', 'lj_bcread', 'lj_bcwrite', 'lj_load',
        'lj_ir', 'lj_opt_mem', 'lj_opt_fold', 'lj_opt_narrow', 'lj_opt_dce', 'lj_opt_loop', 'lj_opt_split', 'lj_opt_sink',
        'lj_mcode', 'lj_snap', 'lj_record', 'lj_crecord', 'lj_ffrecord', 'lj_asm', 'lj_trace', 'lj_gdbjit', 'lj_ctype',
        'lj_cdata', 'lj_cconv', 'lj_ccall', 'lj_ccallback', 'lj_carith', 'lj_clib', 'lj_cparse', 'lj_lib', 'lj_alloc',
        'lib_aux', 'lib_base', 'lib_math', 'lib_bit', 'lib_string', 'lib_table', 'lib_io', 'lib_os', 'lib_package',
        'lib_debug', 'lib_jit', 'lib_ffi', 'lib_buffer', 'lib_init')
    $cflags = $targetFlags + @('-O2', '-fomit-frame-pointer', '-Wall', '-Wno-unused-function', '-D_FILE_OFFSET_BITS=64',
        '-D_LARGEFILE_SOURCE', '-U_FORTIFY_SOURCE', '-DLUAJIT_UNWIND_EXTERNAL', '-I.') + $tarch
    $objs = @()
    Run $clang ($cflags + @('-c', 'lj_vm.S', '-o', 'lj_vm.o')); $objs += 'lj_vm.o'
    foreach ($c in $core) {
        Run $clang ($cflags + @('-c', "$c.c", '-o', "$c.o"))
        $objs += "$c.o"
    }
    Run $ar (@('rcs', 'libluajit-5.1.a') + $objs)
    Run $clang ($targetFlags + @('-shared', '-o', 'libluajit-5.1.so', '-Wl,-soname,libluajit-5.1.so', '-Wl,-z,max-page-size=16384',
        '-Wl,--no-undefined') + $objs + @('-lm', '-ldl'))
} finally {
    Pop-Location
}

$prefix = Join-Path $ProjectRoot 'out/deps/arm64-v8a'
$inc = Join-Path $prefix 'include/luajit-2.1'
$lib = Join-Path $prefix 'lib'
New-Item -ItemType Directory -Force -Path $inc, $lib | Out-Null
foreach ($h in @('lua.h', 'lualib.h', 'lauxlib.h', 'luaconf.h', 'lua.hpp', 'luajit.h')) {
    Copy-Item -LiteralPath (Join-Path $src $h) -Destination (Join-Path $inc $h) -Force
}
Copy-Item -LiteralPath (Join-Path $src 'libluajit-5.1.so') -Destination (Join-Path $lib 'libluajit-5.1.so') -Force
Copy-Item -LiteralPath (Join-Path $src 'libluajit-5.1.a') -Destination (Join-Path $lib 'libluajit-5.1-static.a') -Force
$jitLua = Join-Path $prefix 'share/luajit-2.1/jit'
New-Item -ItemType Directory -Force -Path $jitLua | Out-Null
Copy-Item -Path (Join-Path $src 'jit/*.lua') -Destination $jitLua -Force
Write-Host "LuaJIT arm64 installed: $(Join-Path $lib 'libluajit-5.1.so')"
Write-Host "SWIG: $swigExe"
