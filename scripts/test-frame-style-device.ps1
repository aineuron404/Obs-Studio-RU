# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Serial, [string]$SdkRoot)
. (Join-Path $PSScriptRoot 'common.ps1')
$SdkRoot = Resolve-AndroidSdk $SdkRoot
$adb = Join-Path $SdkRoot 'platform-tools/adb.exe'
$logs = Join-Path $ProjectRoot 'out/frame-style-checks'
$remote = "/data/local/tmp/obs-frame-style-$([guid]::NewGuid().ToString('N'))"
$build = Join-Path $ProjectRoot 'out/libobs-arm64'
$source = Join-Path $ProjectRoot 'out/src/obs-studio'
$pushes = @(
    @("$build/libobs/libobs.so", "$remote/libobs.so"),
    @("$build/libobs-opengl/libobs-opengl.so", "$remote/libobs-opengl.so"),
    @("$build/plugins/image-source/libimage-source.so", "$remote/libimage-source.so"),
    @("$SdkRoot/ndk/29.0.14206865/toolchains/llvm/prebuilt/windows-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so", "$remote/libc++_shared.so"),
    @("$build/android-native-tests/obs-android-frame-style-test", "$remote/test"),
    @("$source/libobs/data/.", "$remote/data"),
    @("$source/plugins/image-source/data/.", "$remote/files/obs-modules/core/image-source")
)
$result = Invoke-Recorded $adb @('-s', $Serial, 'shell', 'mkdir', '-p', "$remote/data", "$remote/files/obs-modules/core/image-source") (Join-Path $logs 'mkdir.log')
if ($result.exitCode) { throw 'Cannot prepare filter test directory.' }
$index = 0
foreach ($push in $pushes) {
    $result = Invoke-Recorded $adb @('-s', $Serial, 'push', $push[0], $push[1]) (Join-Path $logs "push-$index.log")
    if ($result.exitCode) { throw "Cannot push test input: $($push[0])" }
    $index++
}
$result = Invoke-Recorded $adb @('-s', $Serial, 'shell', 'chmod', '755', "$remote/test") (Join-Path $logs 'chmod.log')
if ($result.exitCode) { throw 'Cannot make filter test executable.' }
$result = Invoke-Recorded $adb @('-s', $Serial, 'shell', "LD_LIBRARY_PATH=$remote timeout 40 $remote/test $remote/files $remote/data $remote >$remote/runtime.log 2>&1") (Join-Path $logs 'command.log')
$testExit = $result.exitCode
$pull = Invoke-Recorded $adb @('-s', $Serial, 'pull', "$remote/runtime.log", (Join-Path $logs 'runtime.log')) (Join-Path $logs 'pull.log')
if ($pull.exitCode) { throw "Cannot retrieve filter test log from $remote" }
$output = Get-Content -LiteralPath (Join-Path $logs 'runtime.log') -Raw
Write-Host $output
if ($testExit -or $output -notmatch 'FRAME_STYLE_PASS' -or $output -match 'FRAME_STYLE_FAIL|Double destroy') {
    throw "Filter pixel test failed. Remote evidence preserved at $remote"
}
if ($remote -notmatch '^/data/local/tmp/obs-frame-style-[0-9a-f]{32}$') { throw 'Unexpected test directory; refusing cleanup.' }
$cleanup = Invoke-Recorded $adb @('-s', $Serial, 'shell', 'rm', '-rf', $remote) (Join-Path $logs 'cleanup.log')
if ($cleanup.exitCode) { throw 'Cannot clean up filter test files.' }
