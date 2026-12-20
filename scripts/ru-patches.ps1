$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding($false)

function U([string]$s) { [regex]::Unescape($s) }

function J([string]$s) {
    $sb = New-Object System.Text.StringBuilder
    foreach ($ch in $s.ToCharArray()) {
        if ([int]$ch -gt 127) { [void]$sb.AppendFormat('\u{0:x4}', [int]$ch) }
        else { [void]$sb.Append($ch) }
    }
    $sb.ToString()
}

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

function Edit-Java([string]$name, [object[]]$pairs) {
    Edit-File "$j$name.java" {
        param($t)
        foreach ($p in $pairs) {
            $t = $t.Replace('"' + $p[0] + '"', '"' + (J $p[1]) + '"')
        }
        $t
    }
}

# Java: диалоги и кнопки
Edit-Java 'GraphicsDriverSelector' @(
    @('Cerrar', 'Закрыть'),
    @((U 'Gr\u00e1ficos y rendimiento'), 'Графика и производительность'),
    @((U 'Controlador gr\u00e1fico'), 'Графический драйвер'),
    @('Comprobar compatibilidad', 'Проверить совместимость'),
    @('Rendimiento adaptativo (ADPF)', 'Адаптивная производительность (ADPF)')
)
Edit-Java 'GraphicsPerformanceSettings' @(
    @('Cerrar', 'Закрыть'),
    @('Rendimiento adaptativo (ADPF)', 'Адаптивная производительность (ADPF)'),
    @('Rendimiento adaptativo', 'Адаптивная производительность')
)
Edit-Java 'GraphicsDiagnostics' @( ,@('Cerrar', 'Закрыть') )
Edit-Java 'QtObsActivity' @( ,@('Cerrar', 'Закрыть') )
Edit-Java 'PtzControlManager' @( ,@((U 'C\u00e1mara PTZ'), 'Камера PTZ') )

# C++: Cámara -> Камера
Edit-File 'android/app/src/main/cpp/android-ptp.cpp' {
    param($t)
    $t.Replace((U 'C\u00e1mara'), 'Камера')
}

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

# Имена источников по умолчанию
$names = @(
    @('C\u00e1mara (Android)', 'Камера (Android)'),
    @('Micr\u00f3fono (Android)', 'Микрофон (Android)'),
    @('Pantalla (Android)', 'Экран (Android)'),
    @('Audio interno (Android)', 'Внутренний звук (Android)'),
    @('Perspectiva 3D (Android)', 'Перспектива 3D (Android)')
)
foreach ($f in 'android-sources.cpp', 'obs-flutter-engine.cpp', 'android-graphics.cpp') {
    Edit-File "android/app/src/main/cpp/$f" {
        param($t)
        foreach ($n in $names) { $t = $t.Replace((U $n[0]), $n[1]) }
        $t
    }
}

# Имя сцены по умолчанию
Edit-File 'android/app/src/main/cpp/obs-flutter-engine.cpp' {
    param($t)
    $t.Replace('"Escena 1"', '"Сцена 1"')
}
