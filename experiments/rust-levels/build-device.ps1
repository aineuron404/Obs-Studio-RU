$ErrorActionPreference='Stop'
$cc="$env:LOCALAPPDATA/Android/Sdk/ndk/29.0.14206865/toolchains/llvm/prebuilt/windows-x86_64/bin/clang++.exe"
$src='android/app/src/main/cpp'
$out='out/rust-ab'
$opts=@('--target=aarch64-linux-android29','-O3','-std=c++17',"-I$src")
& "$out/tool/bin/rustc.exe" --target=aarch64-linux-android --crate-type=lib --cfg media --emit=obj -Cpanic=abort -Copt-level=3 -Crelocation-model=pic "$src/audio-levels.rs" -o "$out/kernels.o"
if($LASTEXITCODE){throw 'rustc'}
& $cc @opts -DOBS_RUST_MEDIA -DOBS_RUST_LEVELS -Dandroid_mix_peak=rust_peak -Dandroid_camera_rgba=rust_rgba -Dandroid_mix_mono=cpp_mono_control -Dandroid_audio_levels=rust_levels -Dandroid_monitor_read=rust_read -Dandroid_monitor_write=rust_write -c "$src/android-audio-simd.cpp" -o "$out/wrapper.o"
if($LASTEXITCODE){throw 'wrapper'}
& $cc @opts -static-libstdc++ experiments/rust-levels/device.cpp "$src/android-audio-simd.cpp" "$out/wrapper.o" "$out/kernels.o" -o "$out/device"
if($LASTEXITCODE){throw 'benchmark'}
