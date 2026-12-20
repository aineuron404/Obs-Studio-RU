$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding($false)

function Edit-File([string]$rel, [scriptblock]$edit) {
    $path = Join-Path $root $rel
    if (-not (Test-Path -LiteralPath $path)) { throw "File not found: $rel" }
    $old = [IO.File]::ReadAllText($path, $utf8)
    $new = & $edit $old
    if ($new -ne $old) {
        [IO.File]::WriteAllText($path, $new, $utf8)
        Write-Host "patched: $rel"
    } else {
        Write-Host "unchanged: $rel"
    }
}

$j = 'android/app/src/main/java/org/obsandroid/port/'
$camU = [regex]::Unescape('C\u00e1mara')
$ruCamJava = '\u041a\u0430\u043c\u0435\u0440\u0430'
$ruCamCpp = [regex]::Unescape($ruCamJava)
$close = '"\u0417\u0430\u043a\u0440\u044b\u0442\u044c"'

# Cerrar -> Закрыть
foreach ($f in 'GraphicsPerformanceSettings','GraphicsDriverSelector','GraphicsDiagnostics','QtObsActivity') {
    Edit-File "$j$f.java" { param($t) $t.Replace('"Cerrar"', $close) }
}

# Cámara -> Камера
Edit-File 'android/app/src/main/cpp/android-ptp.cpp' { param($t) $t.Replace($camU, $ruCamCpp) }
Edit-File "${j}PtzControlManager.java" { param($t) $t.Replace('"' + $camU + ' PTZ"', '"' + $ruCamJava + ' PTZ"') }

# Форматы 20:9 и 9:20
$extra = @'
      (2400, 1080, '20:9 \u0433\u043e\u0440\u0438\u0437\u043e\u043d\u0442\u0430\u043b\u044c\u043d\u043e (2400\u00d71080)'),
      (1600, 720, '20:9 \u0433\u043e\u0440\u0438\u0437\u043e\u043d\u0442\u0430\u043b\u044c\u043d\u043e (1600\u00d7720)'),
      (1080, 2400, '9:20 \u0432\u0435\u0440\u0442\u0438\u043a\u0430\u043b\u044c\u043d\u043e (1080\u00d72400)'),
      (720, 1600, '9:20 \u0432\u0435\u0440\u0442\u0438\u043a\u0430\u043b\u044c\u043d\u043e (720\u00d71600)'),
'@
Edit-File 'flutter_ui/lib/main.dart' {
    param($t)
    if ($t.Contains('(2400, 1080,')) { return $t }
    $a = $t.IndexOf('Widget _buildVideoTab()')
    if ($a -lt 0) { throw '_buildVideoTab not found' }
    $b = $t.IndexOf('const resolutions = [', $a)
    if ($b -lt 0) { throw 'resolutions list not found' }
    $c = $t.IndexOf('];', $b)
    return $t.Substring(0, $c).TrimEnd() + "`n" + $extra.TrimEnd() + "`n    " + $t.Substring($c)
}
