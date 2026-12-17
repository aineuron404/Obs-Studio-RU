# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param([string]$SdkRoot)
. (Join-Path $PSScriptRoot 'common.ps1')
$SdkRoot = Resolve-AndroidSdk $SdkRoot
$taskJava = Resolve-JavaHome
$taskResults = Join-Path $ProjectRoot 'out/thermal-checks'
$taskClasses = Join-Path $taskResults 'classes'
New-Item -ItemType Directory -Force -Path $taskClasses | Out-Null
$taskSources = @(
    'android/app/src/main/java/org/obsandroid/port/ThermalBudget.java',
    'android/app/src/main/java/org/obsandroid/port/MobilePolicy.java',
    'android/app/src/main/java/org/obsandroid/port/BrowserFrameGate.java',
    'android/app/src/main/java/org/obsandroid/port/FrameCadence.java',
    'android/app/src/main/java/org/obsandroid/port/LatestImagePump.java',
    'android/native-tests/cadence/Handler.java',
    'android/native-tests/cadence/Looper.java',
    'android/native-tests/cadence/CadenceTest.java',
    'android/native-tests/ThermalBudgetTest.java'
) | ForEach-Object { Join-Path $ProjectRoot $_ }
& "$taskJava/bin/javac.exe" -d $taskClasses @taskSources
if ($LASTEXITCODE) { throw 'Thermal policy test compilation failed' }
& "$taskJava/bin/java.exe" -cp $taskClasses org.obsandroid.port.ThermalBudgetTest
if ($LASTEXITCODE) { throw 'Thermal policy/notification regression test failed' }
& "$taskJava/bin/java.exe" -cp $taskClasses org.obsandroid.port.CadenceTest
if ($LASTEXITCODE) { throw 'Mobile cadence regression test failed' }
$taskLlvm = Join-Path $SdkRoot 'ndk/29.0.14206865/toolchains/llvm/prebuilt/windows-x86_64/bin'
$taskObject = Join-Path $taskResults 'preview-pacing-test.obj'
$taskExe = Join-Path $taskResults 'preview-pacing-test.exe'
$taskNativeSource = Join-Path $ProjectRoot 'android/native-tests/preview-pacing-test.cpp'
& "$taskLlvm/clang++.exe" --target=x86_64-pc-windows-msvc -O2 -c $taskNativeSource -o $taskObject
if ($LASTEXITCODE) { throw 'Preview pacing test compilation failed' }
& "$taskLlvm/ld.lld.exe" -flavor link /entry:main /subsystem:console /nodefaultlib "/out:$taskExe" $taskObject
if ($LASTEXITCODE) { throw 'Preview pacing test linking failed' }
& $taskExe
if ($LASTEXITCODE) { throw "Preview pacing test failed at line $LASTEXITCODE" }
Write-Host 'PREVIEW_PACING_PASS: 30/60 Hz engine, 5/6/10/12/15/24/30 Hz preview, jitter, resize and idle recovery'

$poolObject = Join-Path $taskResults 'encoder-pool-test.obj'
$poolExe = Join-Path $taskResults 'encoder-pool-test.exe'
& "$taskLlvm/clang++.exe" --target=x86_64-pc-windows-msvc -O2 -c (Join-Path $ProjectRoot 'android/native-tests/encoder-pool-test.cpp') -o $poolObject
if ($LASTEXITCODE) { throw 'Encoder pool test compilation failed' }
& "$taskLlvm/ld.lld.exe" -flavor link /entry:main /subsystem:console /nodefaultlib "/out:$poolExe" $poolObject
if ($LASTEXITCODE) { throw 'Encoder pool test linking failed' }
& $poolExe
if ($LASTEXITCODE) { throw "Encoder pool test failed at line $LASTEXITCODE" }
Write-Host 'ENCODER_POOL_PASS: growth, capacity, allocation failure, texture ownership and fallback copies'

# Compile the production control flow against deterministic connection and output doubles.
$core = Join-Path $ProjectRoot 'out/src/obs-studio/libobs'
$functions = foreach ($entry in @(
    'obs-encoder.c|static bool add_connection',
    'obs-encoder.c|static inline bool obs_encoder_start_internal',
    'obs-output.c|static inline bool start_video_encoders',
    'obs-video-gpu-encode.c|static void android_stop_failed_gpu'
)) {
    $file, $name = $entry.Split('|')
    $source = Get-Content -Raw -LiteralPath (Join-Path $core $file)
    $match = [regex]::Match($source, '(?ms)^' + [regex]::Escape($name) + '\(.*?^\}')
    if (!$match.Success) { throw "Missing production function $name" }
    $match.Value
}
Set-Content -Path (Join-Path $taskResults 'encoder-failure-functions.h') -Value $functions -Encoding ascii
$failureObject = Join-Path $taskResults 'encoder-failure-test.obj'
$failureExe = Join-Path $taskResults 'encoder-failure-test.exe'
& "$taskLlvm/clang.exe" --target=x86_64-pc-windows-msvc -O2 -I $taskResults -c (Join-Path $ProjectRoot 'android/native-tests/encoder-failure-test.c') -o $failureObject
if ($LASTEXITCODE) { throw 'Encoder failure test compilation failed' }
& "$taskLlvm/ld.lld.exe" -flavor link /entry:main /subsystem:console /nodefaultlib "/out:$failureExe" $failureObject
if ($LASTEXITCODE) { throw 'Encoder failure test linking failed' }
& $failureExe
if ($LASTEXITCODE) { throw "Encoder failure test failed at line $LASTEXITCODE" }
Write-Host 'ENCODER_FAILURE_PASS: startup rollback, shared encoder, retry and deferred output stops'

$taskBitrateObject = Join-Path $taskResults 'bitrate-policy-test.obj'
$taskBitrateExe = Join-Path $taskResults 'bitrate-policy-test.exe'
& "$taskLlvm/clang++.exe" --target=x86_64-pc-windows-msvc -O2 -c (Join-Path $ProjectRoot 'android/native-tests/bitrate-policy-test.cpp') -o $taskBitrateObject
if ($LASTEXITCODE) { throw 'Bitrate policy test compilation failed' }
& "$taskLlvm/ld.lld.exe" -flavor link /entry:main /subsystem:console /nodefaultlib "/out:$taskBitrateExe" $taskBitrateObject
if ($LASTEXITCODE) { throw 'Bitrate policy test linking failed' }
& $taskBitrateExe
if ($LASTEXITCODE) { throw "Bitrate policy test failed at case $LASTEXITCODE" }
Write-Host 'BITRATE_POLICY_PASS: configured bitrate, network ceiling, thermal limits and recovery'
