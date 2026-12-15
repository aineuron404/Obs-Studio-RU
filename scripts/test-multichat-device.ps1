# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Serial, [switch]$Live, [switch]$VerifyEmotes,
      [string]$YoutubeUrl, [string]$KickUrl, [string]$SourceName, [string]$SdkRoot, [switch]$VerifyVertical)
. (Join-Path $PSScriptRoot 'common.ps1')
$SdkRoot = Resolve-AndroidSdk $SdkRoot
$adb = Join-Path $SdkRoot 'platform-tools/adb.exe'
$results = Join-Path $ProjectRoot 'out/multichat'
New-Item -ItemType Directory -Force -Path $results | Out-Null
$package = if ($Live) { 'org.obsandroid.port' } else { 'org.obsandroid.port.egmtest' }
$reportName = if ($Live) { 'multichat-live.json' } else { 'multichat-test.json' }
$component = "$package/org.obsandroid.port.MultichatRegressionActivity"
function ConvertTo-AdbArgument([string]$Value) { return "'" + $Value.Replace("'", "'\''") + "'" }
if (-not $Live) {
    $apk = Join-Path $results 'multichat-test.apk'
    $badging = & (Join-Path $SdkRoot 'build-tools/36.0.0/aapt2.exe') dump badging $apk
    if ($LASTEXITCODE -or -not ($badging -match "package: name='org.obsandroid.port.egmtest'")) { throw 'Fixture tests require the isolated regression APK.' }
    & $adb -s $Serial install -r $apk
    if ($LASTEXITCODE) { throw 'Could not install Multichat test APK.' }
    & $adb -s $Serial shell am force-stop $package
} elseif (-not $YoutubeUrl -or -not $KickUrl) { throw 'Live checks require both URLs.' }
& $adb -s $Serial shell run-as $package rm -f "files/$reportName"
if ($LASTEXITCODE) { throw 'Could not remove the previous Multichat report.' }
& {
    $start = @('-s', $Serial, 'shell', 'am', 'start', '-W', '-n', $component)
    if ($VerifyEmotes) { $start += @('--ez', 'verify_emotes', 'true') }
    if ($VerifyVertical -and -not $Live) { $start += @('--ez', 'verify_vertical', 'true') }
    if ($Live) { $start += @('--ez', 'live', 'true', '--es', 'youtube_url', (ConvertTo-AdbArgument $YoutubeUrl), '--es', 'kick_url', (ConvertTo-AdbArgument $KickUrl)) }
    if ($Live -and $SourceName) { $start += @('--es', 'configure_source', (ConvertTo-AdbArgument $SourceName)) }
    & $adb @start
    if ($LASTEXITCODE) { throw 'Multichat test launch failed.' }
    $deadline = [DateTime]::UtcNow.AddSeconds(90)
    do {
        Start-Sleep -Milliseconds 500
        $raw = @(& $adb -s $Serial shell run-as $package cat "files/$reportName" 2>$null) -join "`n"
        $report = $null
        try {
            $report = if ($PSVersionTable.PSVersion.Major -ge 6) { $raw | ConvertFrom-Json -AsHashtable }
                      else { $raw | ConvertFrom-Json }
        } catch {}
        if ($report) {
            $raw | Set-Content -LiteralPath (Join-Path $results $reportName) -Encoding utf8
            if (-not $report.pass) { throw "Multichat check failed: $raw" }
            Write-Host "MULTICHAT_PASS $raw"
            return
        }
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'Multichat test timed out; inspect its process log.'
}
