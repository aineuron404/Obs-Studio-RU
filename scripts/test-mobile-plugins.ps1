# SPDX-License-Identifier: GPL-2.0-or-later
. (Join-Path $PSScriptRoot 'common.ps1')
$java = Resolve-JavaHome
$classes = "$ProjectRoot/out/mobile-plugins/tests"
$src = "$ProjectRoot/android/app/src/main/java/org/obsandroid/port"
New-Item -ItemType Directory -Force $classes | Out-Null
& "$java/bin/javac.exe" -encoding UTF-8 -d $classes "$src/DirectorPolicy.java" "$src/SrtlaSession.java" "$ProjectRoot/android/native-tests/MobilePluginsTest.java"
if ($LASTEXITCODE) { throw 'Mobile test compilation failed' }
& "$java/bin/java.exe" -cp $classes org.obsandroid.port.MobilePluginsTest
if ($LASTEXITCODE) { throw 'Mobile plugin test failed' }
