$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding($false)

$raw = @(
    @('"Modo M\u00f3vil"', '"Мобильный режим"'),
    @('"Cambiar a la interfaz m\u00f3vil t\u00e1ctil (Flutter)"', '"Переключить на мобильный сенсорный интерфейс (Flutter)"'),
    @('"Bloquear"', '"Заблокировать"'),
    @('"Desbloquear"', '"Разблокировать"'),
    @('"Moscas"', '"Логотипы"'),
    @('Mostrar las moscas de Programa en vertical', 'Показывать логотипы программы в вертикальном режиме'),
    @('Modo Directo Seguro (Bloquear toques)', 'Безопасный режим эфира (блокировка касаний)'),
    @('Mantener pulsado 1.2 s para desbloquear', 'Удерживайте 1,2 с для разблокировки'),
    @('"Deshacer"', '"Отменить"'),
    @('Bloquear exposicion automatica (AE Lock)', 'Блокировка автоэкспозиции (AE Lock)'),
    @('g_scene_collection_name = "Sin t\u00edtulo"', 'g_scene_collection_name = "Без названия"')
)
$pairs = @()
foreach ($p in $raw) { $pairs += ,@([regex]::Unescape($p[0]), $p[1]) }

$bases = New-Object System.Collections.Generic.List[string]
$up = Join-Path $root 'upstream'
if (Test-Path -LiteralPath $up) {
    foreach ($d in Get-ChildItem -LiteralPath $up -Directory -ErrorAction SilentlyContinue) {
        if ($d.Name -ne 'deps') { $bases.Add($d.FullName) }
    }
}
$os = Join-Path $root 'out/src'
if (Test-Path -LiteralPath $os) { $bases.Add($os) }
$bases.Add((Join-Path $root 'android/app/src/main/cpp'))

$changed = 0
foreach ($base in $bases) {
    if (-not (Test-Path -LiteralPath $base)) { continue }
    $files = Get-ChildItem -LiteralPath $base -Recurse -File -Include *.cpp, *.hpp, *.h, *.c, *.cc, *.cxx -ErrorAction SilentlyContinue
    foreach ($f in $files) {
        try {
            if ($f.Length -gt 8MB) { continue }
            $old = [IO.File]::ReadAllText($f.FullName, $utf8)
            $new = $old
            foreach ($p in $pairs) { $new = $new.Replace($p[0], $p[1]) }
            if ($new -ne $old) {
                [IO.File]::WriteAllText($f.FullName, $new, $utf8)
                Write-Host "patched: $($f.FullName)"
                $changed++
            }
        } catch {
            Write-Host "skipped: $($f.FullName)"
        }
    }
}
Write-Host "ru-qt-strings: files patched = $changed"
