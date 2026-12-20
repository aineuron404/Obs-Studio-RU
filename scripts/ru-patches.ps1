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
Edit-Java 'QtObsActivity' @(
    @('Cerrar', 'Закрыть'),
    @('Copiar enlace', 'Копировать ссылку'),
    @('Enlace copiado', 'Ссылка скопирована')
)
Edit-Java 'PtzControlManager' @( ,@((U 'C\u00e1mara PTZ'), 'Камера PTZ') )

# Веб-пульт (QR)
Edit-Java 'WebRemoteServer' @(
    @('No se pudo iniciar el control remoto', 'Не удалось запустить веб-пульт'),
    @((U 'Escanea el c\u00f3digo QR desde otro tel\u00e9fono, tablet o PC en la misma red Wi-Fi para controlar escenas, transmisi\u00f3n, grabaci\u00f3n y audio en vivo.\\nUsa solo una red Wi-Fi de confianza (HTTP local).'), 'Отсканируйте QR-код с другого телефона, планшета или ПК в той же сети Wi-Fi, чтобы управлять сценами, трансляцией, записью и звуком в реальном времени.\nИспользуйте только доверенную сеть Wi-Fi (локальный HTTP).'),
    @((U 'C\u00f3digo QR de Control Remoto Web'), 'QR-код веб-пульта'),
    @('Servidor detenido', 'Сервер остановлен'),
    @((U 'Sin conexi\u00f3n Wi-Fi/LAN detectada.\\nConecta el tel\u00e9fono a una red Wi-Fi y pulsa ''Nuevo QR''.'), 'Не обнаружено подключение Wi-Fi/LAN.\nПодключите телефон к сети Wi-Fi и нажмите «Новый QR».'),
    @('Copiar enlace', 'Копировать ссылку'),
    @('Enlace copiado al portapapeles', 'Ссылка скопирована в буфер обмена'),
    @('Enviar enlace', 'Отправить ссылку'),
    @('Controla OBS Studio desde tu navegador:\n', 'Управляйте OBS Studio из браузера:\n'),
    @('Control Remoto OBS Studio', 'Пульт управления OBS Studio'),
    @('Enviar enlace de Control Remoto OBS', 'Отправить ссылку на пульт управления OBS'),
    @('Nuevo QR / Actualizar IP', 'Новый QR / обновить IP'),
    @('Clave y QR actualizados', 'Ключ и QR обновлены'),
    @('Control Remoto Web (QR)', 'Веб-пульт (QR)'),
    @('Cerrar', 'Закрыть'),
    @('Desactivar LAN', 'Отключить LAN'),
    @('Acceso LAN desactivado (solo modo local)', 'Доступ по LAN отключён (только локальный режим)')
)

# C++: Cámara -> Камера
Edit-File 'android/app/src/main/cpp/android-ptp.cpp' {
    param($t)
    $t.Replace((U 'C\u00e1mara'), 'Камера')
}

# Графика в эфире: тексты по умолчанию
function Edit-JavaSub([string]$name, [object[]]$pairs) {
    Edit-File "$j$name.java" {
        param($t)
        foreach ($p in $pairs) { $t = $t.Replace($p[0], (J $p[1])) }
        $t
    }
}

Edit-Java 'LiveGraphicsManager' @(
    @('EN VIVO', 'В ЭФИРЕ'),
    @((U 'T\u00cdTULO PRINCIPAL DEL PROGRAMA'), 'ОСНОВНОЙ ЗАГОЛОВОК ПРОГРАММЫ'),
    @((U 'Subt\u00edtulo o descripci\u00f3n en pantalla'), 'Подзаголовок или описание на экране')
)
Edit-JavaSub 'LiveGraphicsManager' @(
    @((U '\u00daLTIMO MOMENTO'), 'ПОСЛЕДНИЕ НОВОСТИ'),
    @((U 'TRANSMISI\u00d3N EN DIRECTO'), 'ПРЯМАЯ ТРАНСЛЯЦИЯ'),
    @((U 'S\u00cdGUENOS EN REDES SOCIALES'), 'ПОДПИШИТЕСЬ НА НАС В СОЦСЕТЯХ')
)
Edit-File 'android/app/src/main/cpp/android-graphics.cpp' {
    param($t)
    $t = $t.Replace('"EN VIVO"', '"В ЭФИРЕ"')
    $t = $t.Replace((U '"T\u00cdTULO PRINCIPAL DEL PROGRAMA"'), '"ОСНОВНОЙ ЗАГОЛОВОК ПРОГРАММЫ"')
    $t = $t.Replace((U '"Subt\u00edtulo o descripci\u00f3n en pantalla"'), '"Подзаголовок или описание на экране"')
    $t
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
