$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding($false)

# 1. Словари: scripts/ru-dict*.json  (e = испанская строка как в исходнике, r = русская)
$dictFiles = @(Get-ChildItem -LiteralPath $PSScriptRoot -Filter 'ru-dict*.json' -File | Sort-Object Name)
if ($dictFiles.Count -eq 0) { throw 'scripts/ru-dict*.json not found' }
$map = New-Object 'System.Collections.Generic.Dictionary[string,string]'
foreach ($df in $dictFiles) {
    $items = [IO.File]::ReadAllText($df.FullName, $utf8) | ConvertFrom-Json
    foreach ($it in $items) { $map[[string]$it.e] = [string]$it.r }
    Write-Host "dictionary: $($df.Name)"
}
Write-Host "entries: $($map.Count)"

# 2. Для Java русские буквы пишем как \uXXXX (не зависит от кодировки компилятора)
function J([string]$s) {
    $sb = New-Object System.Text.StringBuilder
    foreach ($ch in $s.ToCharArray()) {
        if ([int]$ch -gt 127) { [void]$sb.AppendFormat('\u{0:x4}', [int]$ch) }
        else { [void]$sb.Append($ch) }
    }
    $sb.ToString()
}

# 3. Какие файлы обрабатываем
$targets = New-Object System.Collections.Generic.List[object]
$skipRe = '[\\/](vtuber[\\/]lib|licenses|androidTest|test)[\\/]'

function Add-Dir([string]$rel, [string[]]$exts, [string]$kind) {
    $d = Join-Path $root $rel
    if (-not (Test-Path -LiteralPath $d)) { return }
    $files = Get-ChildItem -LiteralPath $d -Recurse -File -Include $exts -ErrorAction SilentlyContinue
    foreach ($f in $files) {
        if ($f.FullName -match $skipRe) { continue }
        $targets.Add([pscustomobject]@{ Path = $f.FullName; Kind = $kind })
    }
}
Add-Dir 'android/app/src/main/java' @('*.java') 'java'
Add-Dir 'android/app/src/main/cpp' @('*.cpp', '*.h', '*.hpp', '*.cc') 'cpp'
Add-Dir 'android/app/src/main/assets' @('*.html') 'html'
Add-Dir 'flutter_ui/lib' @('*.dart') 'dart'

# Подготовленное дерево OBS: только файлы, которые трогают наши патчи
$rels = New-Object 'System.Collections.Generic.HashSet[string]'
$patchDir = Join-Path $root 'patches/obs-studio'
if (Test-Path -LiteralPath $patchDir) {
    foreach ($pf in Get-ChildItem -LiteralPath $patchDir -Filter '*.patch' -File) {
        foreach ($line in [IO.File]::ReadLines($pf.FullName, $utf8)) {
            if ($line.StartsWith('+++ b/')) { [void]$rels.Add($line.Substring(6).Trim()) }
        }
    }
}
$bases = New-Object System.Collections.Generic.List[string]
$up = Join-Path $root 'upstream'
if (Test-Path -LiteralPath $up) {
    $bases.Add($up)
    foreach ($d in Get-ChildItem -LiteralPath $up -Directory -ErrorAction SilentlyContinue) {
        if ($d.Name -ne 'deps') { $bases.Add($d.FullName) }
    }
}
$os = Join-Path $root 'out/src'
if (Test-Path -LiteralPath $os) {
    $bases.Add($os)
    foreach ($d in Get-ChildItem -LiteralPath $os -Directory -ErrorAction SilentlyContinue) { $bases.Add($d.FullName) }
}
$seen = New-Object 'System.Collections.Generic.HashSet[string]'
foreach ($b in $bases) {
    foreach ($rel in $rels) {
        if ($rel -notmatch '\.(cpp|hpp|h|c|cc|cxx|mm)$') { continue }
        $p = Join-Path $b $rel
        if ((Test-Path -LiteralPath $p -PathType Leaf) -and $seen.Add($p)) {
            $targets.Add([pscustomobject]@{ Path = $p; Kind = 'cpp' })
        }
    }
}
Write-Host "files to scan: $($targets.Count)"

# 4. Замены
$changed = 0
foreach ($t in $targets) {
    try {
        $old = [IO.File]::ReadAllText($t.Path, $utf8)
        $new = $old
        foreach ($kv in $map.GetEnumerator()) {
            $e = $kv.Key
            if (-not $new.Contains($e)) { continue }
            $r = $kv.Value
            if ($t.Kind -eq 'java') { $r = J $r }
            $new = $new.Replace('"' + $e + '"', '"' + $r + '"')
            if ($t.Kind -eq 'dart' -or $t.Kind -eq 'html') {
                $new = $new.Replace("'" + $e + "'", "'" + $r + "'")
            }
            if ($t.Kind -eq 'html') {
                $pat = '(>\s*)' + [regex]::Escape($e) + '(\s*<)'
                $rep = '${1}' + $r.Replace('$', '$$') + '${2}'
                $new = [regex]::Replace($new, $pat, $rep)
            }
        }
        if ($new -ne $old) {
            [IO.File]::WriteAllText($t.Path, $new, $utf8)
            Write-Host "patched: $($t.Path)"
            $changed++
        }
    } catch {
        Write-Host "skipped: $($t.Path)"
    }
}
Write-Host "apply-ru-dict: files patched = $changed"
