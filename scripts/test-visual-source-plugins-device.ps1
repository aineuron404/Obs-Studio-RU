# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Serial, [string]$SdkRoot,
      [string]$ApkPath)
. (Join-Path $PSScriptRoot 'common.ps1')
$SdkRoot = Resolve-AndroidSdk $SdkRoot
$adb = Join-Path $SdkRoot 'platform-tools/adb.exe'
New-Item -ItemType Directory -Force -Path (Join-Path $ProjectRoot 'out/visual-source-plugins') | Out-Null
if (-not $ApkPath) { $ApkPath = Join-Path $ProjectRoot 'out/visual-source-plugins/visual-plugins-test.apk' }
$badging = & (Join-Path $SdkRoot 'build-tools/36.0.0/aapt2.exe') dump badging $ApkPath
if ($LASTEXITCODE -or -not ($badging -match "package: name='org.obsandroid.port.egmtest'")) {
    throw 'This test only accepts the isolated regression APK.'
}
& $adb -s $Serial install -r $ApkPath
if ($LASTEXITCODE) { throw 'Could not install plugin test APK.' }
& $adb -s $Serial shell am force-stop org.obsandroid.port.egmtest
if ($LASTEXITCODE) { throw 'Could not stop the previous isolated test process.' }
& $adb -s $Serial shell run-as org.obsandroid.port.egmtest rm -f files/visual-source-test.json
if ($LASTEXITCODE) { throw 'Could not remove the previous test report.' }
& $adb -s $Serial shell am start -W -n org.obsandroid.port.egmtest/org.obsandroid.port.VisualSourcePluginTestActivity
if ($LASTEXITCODE) { throw 'Could not start isolated plugin test.' }
$deadline = [DateTime]::UtcNow.AddSeconds(55)
do {
    Start-Sleep -Milliseconds 400
    $raw = @(& $adb -s $Serial shell run-as org.obsandroid.port.egmtest cat files/visual-source-test.json 2>$null) -join "`n"
    $report = $null
    try { $report = $raw | ConvertFrom-Json } catch {}
    if ($report) {
        $raw | Set-Content -LiteralPath (Join-Path $ProjectRoot 'out/visual-source-plugins/device-report.json') -Encoding utf8
        if (-not $report.pass) { throw "Plugin regression failed: $raw" }
        Write-Host "VISUAL_SOURCE_PLUGINS_PASS $raw"
        return
    }
} while ([DateTime]::UtcNow -lt $deadline)
throw 'Plugin test timed out; inspect the isolated :visualplugins process.'
