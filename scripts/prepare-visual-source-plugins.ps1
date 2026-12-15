# SPDX-License-Identifier: GPL-2.0-or-later
[CmdletBinding()]
param()
. (Join-Path $PSScriptRoot 'common.ps1')
$dependencies = Get-Content -LiteralPath (Join-Path $ProjectRoot 'dependencies-lock.json') -Raw | ConvertFrom-Json
foreach ($plugin in @(
    @{ Name = 'waveform'; Directory = 'waveform-src' },
    @{ Name = 'html-source'; Directory = 'html-source-src' }
)) {
    $pin = $dependencies.sources | Where-Object name -EQ $plugin.Name
    if (-not $pin) { throw "Missing source pin: $($plugin.Name)" }
    $source = Join-Path $ProjectRoot "out/$($plugin.Directory)"
    if (-not (Test-Path -LiteralPath (Join-Path $source '.git'))) {
        & git clone --no-checkout $pin.url $source
        if ($LASTEXITCODE) { throw "Cannot clone $($plugin.Name)" }
        & git -C $source checkout --detach $pin.commit
        if ($LASTEXITCODE) { throw "Cannot check out $($plugin.Name)" }
    }
    if ((Invoke-GitChecked @('-C', $source, 'rev-parse', 'HEAD')) -ne $pin.commit) {
        throw "Unexpected $($plugin.Name) source revision; preserving checkout."
    }
    $patch = Join-Path $ProjectRoot "patches/$($plugin.Name)/0001-android-support.patch"
    & git -C $source apply --reverse --check $patch 2>$null
    if ($LASTEXITCODE) {
        & git -C $source apply --check $patch
        if ($LASTEXITCODE) { throw "Android patch cannot apply to $($plugin.Name); preserving source." }
        & git -C $source apply $patch
        if ($LASTEXITCODE) { throw "Cannot patch $($plugin.Name)" }
    }
}
