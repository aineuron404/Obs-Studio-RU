# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param([string]$SdkRoot)
. (Join-Path $PSScriptRoot 'common.ps1')
$SdkRoot = Resolve-AndroidSdk $SdkRoot
$lock = Get-Content (Join-Path $ProjectRoot 'dependencies-lock.json') -Raw | ConvertFrom-Json
$source = Join-Path $ProjectRoot 'upstream/deps/libdatachannel'
if (-not (Test-Path -LiteralPath $source)) {
    Invoke-GitChecked @('clone', '--depth', '1', '--branch', 'v0.22.6', '--recurse-submodules', '--shallow-submodules',
        'https://github.com/paullouisageneau/libdatachannel.git', $source) | Out-Host
}
$cmake = Join-Path $ProjectRoot 'tools/cmake-3.30.8-windows-x86_64/bin/cmake.exe'
$build = Join-Path $ProjectRoot 'out/build/libdatachannel-arm64'
$prefix = Join-Path $ProjectRoot 'out/deps/arm64-v8a'
$logs = Join-Path $ProjectRoot 'out/phase7/logs'
New-Item -ItemType Directory -Force -Path $build, $logs | Out-Null

$configure = @(
    '-S', $source, '-B', $build, '-G', 'Ninja',
    "-DCMAKE_MAKE_PROGRAM=$SdkRoot/cmake/3.22.1/bin/ninja.exe",
    "-DCMAKE_TOOLCHAIN_FILE=$SdkRoot/ndk/$($lock.ndk)/build/cmake/android.toolchain.cmake",
    '-DANDROID_ABI=arm64-v8a', '-DANDROID_PLATFORM=android-29', '-DANDROID_STL=c++_shared',
    '-DCMAKE_BUILD_TYPE=Release', '-DCMAKE_POSITION_INDEPENDENT_CODE=ON',
    "-DCMAKE_PREFIX_PATH=$prefix", "-DCMAKE_FIND_ROOT_PATH=$prefix",
    '-DCMAKE_FIND_ROOT_PATH_MODE_PACKAGE=ONLY', '-DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY',
    '-DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY', '-DCMAKE_FIND_ROOT_PATH_MODE_PROGRAM=NEVER',
    "-DCMAKE_INSTALL_PREFIX=$prefix",
    '-DBUILD_SHARED_LIBS=OFF',
    '-DUSE_MBEDTLS=ON',
    '-DUSE_GNUTLS=OFF',
    '-DUSE_NICE=OFF',
    '-DNO_WEBSOCKET=ON',
    '-DNO_EXAMPLES=ON',
    '-DNO_TESTS=ON',
    '-DWARNINGS_AS_ERRORS=OFF',
    '-DCMAKE_C_FLAGS=-O2 -fPIC',
    '-DCMAKE_CXX_FLAGS=-O2 -fPIC'
)

foreach ($step in @(
    @{ args = $configure; log = 'configure' },
    @{ args = @('--build', $build, '--parallel', '6'); log = 'build' },
    @{ args = @('--install', $build); log = 'install' }
)) {
    $result = Invoke-Recorded $cmake $step.args (Join-Path $logs "libdatachannel-$($step.log).log")
    if ($result.exitCode) { throw "libdatachannel $($step.log) failed: $($result.log)" }
}
Write-Host "libdatachannel installed to $prefix"
