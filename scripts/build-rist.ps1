# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param([string]$SdkRoot)
. (Join-Path $PSScriptRoot 'common.ps1')
$SdkRoot = Resolve-AndroidSdk $SdkRoot
$cmake = Join-Path $ProjectRoot 'tools/cmake-3.30.8-windows-x86_64/bin/cmake.exe'
$ninja = "$SdkRoot/cmake/3.22.1/bin/ninja.exe"
$toolchain = "$SdkRoot/ndk/29.0.14206865/build/cmake/android.toolchain.cmake"
$prefix = (Join-Path $ProjectRoot 'out/deps/arm64-v8a').Replace('\', '/')
$srcRoot = (Join-Path $ProjectRoot 'upstream/deps/librist').Replace('\', '/')
$stageDir = Join-Path $ProjectRoot 'out/deps/build-rist'
$genInc = Join-Path $stageDir 'gen_include'
$genRistInc = Join-Path $genInc 'librist'
$buildDir = Join-Path $stageDir 'build'
$logs = Join-Path $ProjectRoot 'out/phase5/logs'
New-Item -ItemType Directory -Force -Path $genRistInc, $buildDir, $logs | Out-Null

if (-not (Test-Path -LiteralPath (Join-Path $srcRoot 'src/rist.c'))) {
    throw "librist source not found at $srcRoot. Clone https://code.videolan.org/rist/librist.git (v0.2.9) first."
}

@"
#pragma once
#define ALLOW_INSECURE_IV_FALLBACK 0
#define HAVE_CLOCK_GETTIME 1
#define HAVE_PTHREADS 1
#define HAVE_SOCK_UN_H 1
#define HAVE_LIBMICROHTTPD 0
#define MICROHTTPD_HAS_RESULT_ENUM 0
#define HAVE_PROMETHEUS_SUPPORT 0
#define HAVE_MBEDTLS 0
#define HAVE_NETTLE 0
"@ | Set-Content -LiteralPath (Join-Path $genInc 'config.h') -Encoding ascii

@"
#ifndef LIBRIST_CONFIG_H
#define LIBRIST_CONFIG_H
#define HAVE_SRP_SUPPORT 0
#endif
"@ | Set-Content -LiteralPath (Join-Path $genRistInc 'librist_config.h') -Encoding ascii

@"
#ifndef LIBRIST_VERSION_H
#define LIBRIST_VERSION_H
#define LIBRIST_API_VERSION_MAJOR 4
#define LIBRIST_API_VERSION_MINOR 3
#define LIBRIST_API_VERSION_PATCH 0
#define LIBRIST_API_VERSION 0x040300
#define LIBRIST_MAKE_API_VERSION(major, minor, patch) ((patch) + ((minor) * 0x100) + ((major) * 0x10000))
#endif
"@ | Set-Content -LiteralPath (Join-Path $genRistInc 'version.h') -Encoding ascii

@"
#define LIBRIST_VERSION "v0.2.9"
"@ | Set-Content -LiteralPath (Join-Path $genInc 'vcs_version.h') -Encoding ascii

$genIncFwd = $genInc.Replace('\', '/')
$cmakeBody = @'
cmake_minimum_required(VERSION 3.22)
project(librist_android C)
set(CMAKE_C_STANDARD 99)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

set(RIST_SRC "@SRC_ROOT@")
set(RIST_GEN "@GEN_INC@")

add_library(rist STATIC
    "${RIST_SRC}/src/crypto/crypto.c"
    "${RIST_SRC}/src/crypto/psk.c"
    "${RIST_SRC}/src/proto/gre.c"
    "${RIST_SRC}/src/proto/rtp.c"
    "${RIST_SRC}/src/proto/rist_time.c"
    "${RIST_SRC}/src/flow.c"
    "${RIST_SRC}/src/logging.c"
    "${RIST_SRC}/src/network.c"
    "${RIST_SRC}/src/rist.c"
    "${RIST_SRC}/src/rist-common.c"
    "${RIST_SRC}/src/rist_ref.c"
    "${RIST_SRC}/src/rist-thread.c"
    "${RIST_SRC}/src/mpegts.c"
    "${RIST_SRC}/src/peer.c"
    "${RIST_SRC}/src/udp.c"
    "${RIST_SRC}/src/stats.c"
    "${RIST_SRC}/src/udpsocket.c"
    "${RIST_SRC}/src/libevsocket.c"
    "${RIST_SRC}/contrib/stdio-shim.c"
    "${RIST_SRC}/contrib/time-shim.c"
    "${RIST_SRC}/contrib/pthread-shim.c"
    "${RIST_SRC}/contrib/aes.c"
    "${RIST_SRC}/contrib/sha256.c"
    "${RIST_SRC}/contrib/fastpbkdf2.c"
    "${RIST_SRC}/contrib/contrib_cJSON/cjson/cJSON.c"
)

target_include_directories(rist PRIVATE
    "${RIST_GEN}"
    "${RIST_GEN}/librist"
    "${RIST_SRC}"
    "${RIST_SRC}/src"
    "${RIST_SRC}/include"
    "${RIST_SRC}/include/librist"
    "${RIST_SRC}/contrib"
    "${RIST_SRC}/contrib/contrib_cJSON"
)

target_compile_definitions(rist PRIVATE _GNU_SOURCE CJSON_HIDE_SYMBOLS)
target_compile_options(rist PRIVATE -fPIC -O2 -Wno-unused-parameter -Wno-missing-field-initializers -Wno-deprecated-declarations)
'@
$cmakeBody.Replace('@SRC_ROOT@', $srcRoot).Replace('@GEN_INC@', $genIncFwd) | Set-Content -LiteralPath (Join-Path $stageDir 'CMakeLists.txt') -Encoding ascii

$cfgArgs = @(
    '-S', $stageDir, '-B', $buildDir, '-G', 'Ninja',
    "-DCMAKE_MAKE_PROGRAM=$ninja",
    "-DCMAKE_TOOLCHAIN_FILE=$toolchain",
    '-DCMAKE_SYSTEM_NAME=Android', '-DANDROID_ABI=arm64-v8a', '-DANDROID_PLATFORM=android-29',
    '-DCMAKE_BUILD_TYPE=Release'
)
$res = Invoke-Recorded $cmake $cfgArgs (Join-Path $logs 'librist-configure.log')
if ($res.exitCode) { throw "librist configure failed: $($res.log)" }

$res = Invoke-Recorded $cmake @('--build', $buildDir, '--parallel', '6') (Join-Path $logs 'librist-build.log')
if ($res.exitCode) { throw "librist build failed: $($res.log)" }

$dstLib = Join-Path $ProjectRoot 'out/deps/arm64-v8a/lib'
$dstIncRist = Join-Path $ProjectRoot 'out/deps/arm64-v8a/include/librist'
$dstIncCommon = Join-Path $ProjectRoot 'out/deps/arm64-v8a/include/common'
New-Item -ItemType Directory -Force -Path $dstLib, $dstIncRist, $dstIncCommon | Out-Null
Copy-Item -LiteralPath (Join-Path $buildDir 'librist.a') -Destination (Join-Path $dstLib 'librist.a') -Force
Copy-Item -Path (Join-Path $srcRoot 'include/librist/*.h') -Destination $dstIncRist -Force
Copy-Item -LiteralPath (Join-Path $genRistInc 'librist_config.h') -Destination (Join-Path $dstIncRist 'librist_config.h') -Force
Copy-Item -LiteralPath (Join-Path $genRistInc 'version.h') -Destination (Join-Path $dstIncRist 'version.h') -Force
Copy-Item -LiteralPath (Join-Path $srcRoot 'include/common/attributes.h') -Destination (Join-Path $dstIncCommon 'attributes.h') -Force
Write-Host "Installed librist.a and headers into $prefix"
