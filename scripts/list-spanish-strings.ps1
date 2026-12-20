$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding($false)
New-Item -ItemType Directory -Force -Path (Join-Path $root 'out') | Out-Null
$outFile = Join-Path $root 'out/spanish-strings.log'

$targets = @(
    @{ Dir = 'android/app/src/main/java';   Ext = @('*.java', '*.kt');                    Single = $false },
    @{ Dir = 'android/app/src/main/cpp';    Ext = @('*.cpp', '*.h', '*.hpp', '*.cc');     Single = $false },
    @{ Dir = 'android/app/src/main/assets'; Ext = @('*.html', '*.js');                    Single = $true  },
    @{ Dir = 'android/app/src/main/res';    Ext = @('*.xml');                             Single = $false },
    @{ Dir = 'flutter_ui/lib';              Ext = @('*.dart');                            Single = $true  },
    @{ Dir = 'patches/obs-studio';          Ext = @('*.patch');                           Single = $false }
)

$litDq = [regex]'"((?:[^"\\\r\n]|\\.)*)"'
$litSq = [regex]"'((?:[^'\\\r\n]|\\.)*)'"
$htmlText = [regex]'>([^<>]+)<'
$cyr = [regex]'[\u0400-\u04FF]|\\u04[0-9a-fA-F]{2}'

function Test-Keep([string]$s) {
    if ($s.Length -lt 3 -or $s.Length -gt 400) { return $false }
    if ($s -notmatch '[A-Za-z\u00c0-\u00ff]') { return $false }
    if ($cyr.IsMatch($s)) { return $false }
    if ($s -match '^(https?:|/|\.|#|%|@|\$|\{|<|\[)') { return $false }
    if ($s -cmatch '^[a-z0-9_.\-:/]+$') { return $false }
    if ($s -cmatch '^[A-Z0-9]+_[A-Z0-9_]+$') { return $false }
    return ($s -match '\s') -or ($s -cmatch '^[A-Z\u00c0-\u00dd]') -or ($s -match '[^\x00-\x7f]')
}

$seen = [System.Collections.Generic.Dictionary[string, object]]::new()
$summary = New-Object System.Collections.Generic.List[string]

function Add-Literal([string]$s, [string]$loc) {
    if (-not (Test-Keep $s)) { return }
    if ($seen.ContainsKey($s)) {
        $e = $seen[$s]
        $e.Count++
        if ($e.Locs.Count -lt 3) { $e.Locs.Add($loc) }
    } else {
        $e = [pscustomobject]@{ Count = 1; Locs = [System.Collections.Generic.List[string]]::new() }
        $e.Locs.Add($loc)
        $seen[$s] = $e
    }
}

foreach ($t in $targets) {
    $dir = Join-Path $root $t.Dir
    if (-not (Test-Path -LiteralPath $dir)) { $summary.Add("missing dir: $($t.Dir)"); continue }
    $files = Get-ChildItem -LiteralPath $dir -Recurse -File -Include $t.Ext -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -notmatch '[\\/](licenses|androidTest|test)[\\/]' }
    $summary.Add("$($t.Dir): $(@($files).Count) files")
    foreach ($f in $files) {
        $rel = $f.FullName.Substring($root.Length + 1)
        $isPatch = $f.Extension -eq '.patch'
        $isHtml = $f.Extension -eq '.html'
        $lines = [IO.File]::ReadAllLines($f.FullName, $utf8)
        for ($i = 0; $i -lt $lines.Length; $i++) {
            $line = $lines[$i]
            if ($isPatch) {
                if (-not $line.StartsWith('+') -or $line.StartsWith('+++')) { continue }
                $line = $line.Substring(1)
            }
            $trim = $line.TrimStart()
            if ($trim.StartsWith('//') -or $trim.StartsWith('*') -or $trim.StartsWith('/*') -or $trim.StartsWith('#include')) { continue }
            $loc = "${rel}:$($i + 1)"
            foreach ($m in $litDq.Matches($line)) { Add-Literal $m.Groups[1].Value $loc }
            if ($t.Single) { foreach ($m in $litSq.Matches($line)) { Add-Literal $m.Groups[1].Value $loc } }
            if ($isHtml) { foreach ($m in $htmlText.Matches($line)) { Add-Literal $m.Groups[1].Value.Trim() $loc } }
        }
    }
}

# Compose / Kotlin
$all = Get-ChildItem -Path $root -Recurse -File -Include *.kt, *.kts, *.gradle, *.toml, *.java -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -notmatch '[\\/](\.git|upstream|out|tools|node_modules)[\\/]' }
$ktCount = @($all | Where-Object { $_.Extension -eq '.kt' }).Count
$composeFiles = @($all | Select-String -SimpleMatch 'androidx.compose' -List).Count
$summary.Add("kotlin files: $ktCount; files mentioning androidx.compose: $composeFiles")

$sb = New-Object System.Text.StringBuilder
foreach ($s in $summary) { [void]$sb.AppendLine("# $s") }
[void]$sb.AppendLine("# unique strings: $($seen.Count)")
[void]$sb.AppendLine("# count<TAB>string<TAB>locations")
foreach ($k in $seen.Keys) {
    $e = $seen[$k]
    [void]$sb.AppendLine(("{0}`t{1}`t{2}" -f $e.Count, $k, ($e.Locs -join ' | ')))
}
[IO.File]::WriteAllText($outFile, $sb.ToString(), $utf8)
Write-Host "Written: $outFile ($($seen.Count) strings)"
