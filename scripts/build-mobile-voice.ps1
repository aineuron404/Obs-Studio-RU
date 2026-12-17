# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param([string]$SdkRoot)
. (Join-Path $PSScriptRoot 'common.ps1')
$ErrorActionPreference = 'Stop'
$sdk = (Resolve-AndroidSdk $SdkRoot).Replace('\','/')
$ndk = "$sdk/ndk/29.0.14206865"
$root = "$ProjectRoot/out/mobile-plugins"
$cmake = "$ProjectRoot/tools/cmake-3.30.8-windows-x86_64/bin/cmake.exe"
$ninja = "$sdk/cmake/3.22.1/bin/ninja.exe"
New-Item -ItemType Directory -Force -Path $root | Out-Null
if (!(Test-Path "$root/whisper")) { git clone --depth 1 --branch v1.7.6 https://github.com/ggml-org/whisper.cpp.git "$root/whisper" }
if ((git -C "$root/whisper" rev-parse HEAD) -ne 'a8d002cfd879315632a579e73f0148d06959de36') { throw 'Unexpected whisper.cpp revision' }
if (!(Test-Path "$root/tiny.bin")) {
    curl.exe -fsSL --retry 2 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny-q5_1.bin' -o "$root/tiny.bin.part"
    if ($LASTEXITCODE) { throw 'Model download failed' }
    Move-Item -LiteralPath "$root/tiny.bin.part" -Destination "$root/tiny.bin"
}
if ((Get-FileHash "$root/tiny.bin").Hash -ne '818710568DA3CA15689E31A743197B520007872FF9576237BDA97BD1B469C3D7') { throw 'Unexpected Whisper model hash' }
& $cmake -G Ninja -S "$ProjectRoot/android/cmake/voice" -B "$root/arm" "-DWHISPER_SRC=$root/whisper" "-DCMAKE_MAKE_PROGRAM=$ninja" "-DCMAKE_TOOLCHAIN_FILE=$ndk/build/cmake/android.toolchain.cmake" -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-29 -DANDROID_STL=c++_shared -DCMAKE_BUILD_TYPE=Release
if ($LASTEXITCODE) { throw 'Voice configure failed' }
& $cmake --build "$root/arm" --target obs-voice -j 4
if ($LASTEXITCODE) { throw 'Voice build failed' }
$dest = "$root/stage"
New-Item -ItemType Directory -Force -Path "$dest/jniLibs/arm64-v8a","$dest/assets/libobs/voice","$dest/assets/licenses/voice" | Out-Null
Copy-Item -LiteralPath "$root/arm/libobs-voice.so" -Destination "$dest/jniLibs/arm64-v8a" -Force
Copy-Item -LiteralPath "$root/tiny.bin" -Destination "$dest/assets/libobs/voice" -Force
Copy-Item -LiteralPath "$root/whisper/LICENSE" -Destination "$dest/assets/licenses/voice/whisper.cpp.txt" -Force
Copy-Item -LiteralPath "$root/whisper/models/README.md" -Destination "$dest/assets/licenses/voice/models.md" -Force
Copy-Item -LiteralPath "$ProjectRoot/android/cmake/voice/Whisper-LICENSE.txt" -Destination "$dest/assets/licenses/voice" -Force
