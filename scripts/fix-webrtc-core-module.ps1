$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding($false)
$needle = 'target_enable(obs-webrtc)'
$guarded = "if(NOT DEFINED ENABLE_WEBRTC OR ENABLE_WEBRTC)`n          target_enable(obs-webrtc)`n        endif()"
$found = 0

foreach ($dir in 'upstream', 'out/src') {
    $base = Join-Path $root $dir
    if (-not (Test-Path -LiteralPath $base)) { continue }
    foreach ($f in Get-ChildItem -LiteralPath $base -Recurse -File -Filter CMakeLists.txt -ErrorAction SilentlyContinue) {
        $text = [IO.File]::ReadAllText($f.FullName, $utf8)
        if ($text.Contains($needle) -and -not $text.Contains('NOT DEFINED ENABLE_WEBRTC')) {
            [IO.File]::WriteAllText($f.FullName, $text.Replace($needle, $guarded), $utf8)
            Write-Host "patched: $($f.FullName)"
            $found++
        }
    }
}
if ($found -eq 0) { Write-Host 'target_enable(obs-webrtc) not found (already patched or other layout)' }
