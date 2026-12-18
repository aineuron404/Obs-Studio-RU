# Continuación para Gemini · OBS Android en el Samsung

> **Plan inicial.** El [informe para Gemini](HANDOFF-GEMINI-2026-12-18.md) contiene el estado posterior a esta propuesta.

## Encargo para pegar en Gemini

> Continuá el trabajo local de OBS Android en Windows. Leé este plan y revisá el árbol de trabajo completo, incluidos los archivos nuevos sin seguimiento. La prioridad es reducir el calentamiento con Flutter, el panel de navegador abierto y las salidas horizontal y vertical simultáneas. Conservá la calidad de emisión, los vínculos, el teclado y la compatibilidad con Qt. Empezá por comparar el panel oculto y visible bajo condiciones equivalentes. Medí qué componente consume recursos y probá una optimización por vez. Evaluá ARM NEON si el perfil muestra trabajo relevante de CPU en código nativo. Usá una instalación aislada y receptores RTMP locales. Preservá la instalación, las escenas, las cuentas y la configuración del usuario. No publiques ni subas el proyecto. Informá qué mediste, qué cambiaste y qué sigue pendiente.

## Punto de partida del 18 de diciembre de 2026

- Carpeta de trabajo en Windows: `%USERPROFILE%\Downloads\obs port`. Terminal PowerShell. Rama `main`, HEAD observado `ee11784665ef776506ae621c01c7c2f025d56c20`.
- **El trabajo reciente está en el disco.** Al preparar este plan había 91 entradas modificadas o nuevas antes de agregar el documento. Un clon del repositorio o un diff de archivos rastreados por sí solos omiten trabajo. Revisar `git status --short` y `git ls-files --others --exclude-standard`. Evitar `reset --hard`, `clean`, restauraciones masivas o reemplazar el directorio.
- Samsung SM-S931B, ARM64. La aplicación de uso diario es `org.obsandroid.port`, versión instalada al cierre `0.7.0+9d967c5f09ed`. APK de referencia en `out/artifacts/OBS-Android-Estudio-Vertical-20261218-arm64.apk`, firmado en modo debug. SHA-256 `8F3490F06A7804E438F594D695962B3389A46B4B9EC7AA1CF2DBD7E00BA6A1E8`.
- La prueba usó `org.obsandroid.port.egmtest` con telemetría temporal. Se retiraron esa instalación y los dos reenvíos de puertos. Se verificaron sin cambios los 44 archivos originales de escenas, perfiles y preferencias. No asumir que el APK de la carpeta de compilación genérica sea el principal. Comprobar siempre el identificador.

## Qué ya funciona y debe conservarse

1. **Flutter → Vertical**, junto a Gráficos. Escenas independientes 9:16, copiar Programa, duplicar, editar capas, perspectiva 3D, vínculos por escena y controles de salida. La posición, el recorte y la visibilidad son propios de la capa. Las propiedades de una fuente reutilizada se comparten. En modo Estudio la salida vertical sigue a Programa al hacer la transición.
2. **Intercambio con Qt.** Se abrió en Qt una colección editada en Flutter y se comprobó el encuadre vertical. Se trabajó también en el teclado del panel, los paneles personalizados creados desde Flutter y la disposición de Qt al empezar a emitir. Repetir esas pruebas tras tocar el navegador o el ciclo de vida de las vistas.
3. **Prueba de vínculos.** Seis cambios de seis correctos. Rojo horizontal → azul vertical y verde horizontal → amarillo vertical. Dos señales RTMP de 1280 × 720 y 720 × 1280 a 30 FPS con fundido. Los archivos empezaron a tiempos distintos, por lo que la comparación por sí sola no mide la latencia absoluta.
4. **Validación previa.** 23 pruebas Flutter correctas y análisis de Dart limpio. La prueba nativa aislada verificó copia, aislamiento de capas, Previa frente a Programa, mantener o seguir, orden, cambios de nombre y recarga de colección.

## Referencia térmica real

Se midieron 600 segundos con una copia del perfil y la colección del usuario. Las escenas vinculadas activas reproducían videos locales en bucle. Se mantuvo visible la página de inicio de sesión de Facebook, sin copiar credenciales ni iniciar sesión. Dos receptores FFmpeg locales por USB registraron marcas de tiempo y contadores. No se conservaron los videos ni el audio de esta prueba.

| Medida | Inicio | Al minuto 10 | Variación |
|---|---:|---:|---:|
| Batería de Android | 36,9 °C | 40,0 °C | +3,1 °C |
| Superficie, sensor SKIN | 38,0 °C | 40,6 °C | +2,6 °C |
| Procesador, sensor AP | 43,0 °C | 48,1 °C | +5,1 °C |

| Salida | Configuración | Cuadros recibidos en 600 s | Mayor intervalo | Descartados por OBS |
|---|---|---:|---:|---:|
| Horizontal | 1920 × 1080, 30 FPS, 6000 kbps | 18.000 | 34 ms | 0 |
| Vertical | 720 × 1280, 30 FPS, 3500 kbps | 18.000 | 34 ms | 0 |

- Renderizado medio de 6,52 ms. Cero cuadros con retraso de renderizado y cero omitidos en la codificación principal. El nivel térmico de Android pasó de 0 a 1, leve, cerca de 6 min 58 s. El panel y las dos salidas estuvieron activos en las 300 muestras de OBS.
- Durante los segundos adicionales de cierre, la última lectura con emisión activa fue de 40,2 °C de batería, 41,0 °C de superficie y 48,4 °C de procesador. Separar esos datos de los primeros 600 s.
- **Límite de la comparación.** El Samsung estaba cargando por USB y la aplicación original, ya abierta, siguió consumiendo CPU en segundo plano. El panel mostraba un formulario estático. Aún falta aislar cuánto calor añade el navegador y probar una página con movimiento o chat. La cadencia de salida tampoco demuestra que cada cuadro de origen sea distinto.

## Próxima sesión, en orden

### 1. Reproducir la medición de forma segura

- Comprobar el dispositivo con `adb devices -l`. USB y depuración inalámbrica pueden mostrar el mismo Samsung dos veces. Elegir un solo transporte con `adb -s`. Comprobar si el usuario está emitiendo o grabando antes de usar la pantalla. No cerrar la aplicación principal a la fuerza.
- Crear una variante de prueba con `-RegressionApp -WithMobilePlugins`. Confirmar que el identificador es exactamente `org.obsandroid.port.egmtest`. No instalar sobre la app principal ni borrar datos. Si ya existe una variante de prueba ajena, preservarla.
- Reutilizar el perfil y los medios autorizados en una copia privada. Adaptar en la copia las rutas internas al paquete de prueba. No copiar sesiones del navegador, cookies, contraseñas, claves de emisión o tokens. Sustituir el servicio principal y la salida vertical por destinos locales y desactivar cualquier otro destino en la copia antes de abrirla. Verificar las dos direcciones en la interfaz.
- La prueba anterior usó `rtmp://127.0.0.1:19743/live` y `rtmp://127.0.0.1:19744/live` con claves ficticias `horizontal` y `vertical`. Usar puertos libres, escuchas exclusivas en 127.0.0.1 y `adb reverse --no-rebind`. Para recoger tiempos sin grabar el contenido, usar FFmpeg con `-listen 1`, `-map 0:v:0 -c:v copy -an -f framecrc`. Leer la base temporal del encabezado de cada receptor.
- **Primera tarea técnica.** Convertir el muestreo anterior en una prueba reproducible y opcional para la variante aislada. La instrumentación temporal de `FlutterStudioActivity.java` se retiró al terminar. Aprovechar las métricas existentes de `flutterGetStateCompact()` y el objeto `vertical.stats` de `flutterGetMultistream()`. Registrar solo números y estados, nunca los JSON completos de configuración. Los scripts existentes de rendimiento sirven como base y requieren adaptación para dos salidas y el panel visible.
- Cada 2 s recoger FPS, tiempo medio de render, cuadros procesados, retrasados, omitidos y descartados, reconexiones, visibilidad del panel y contadores de las dos salidas. Cada 5 s tomar batería con `dumpsys battery` y SKIN, AP y estado térmico de `dumpsys thermalservice`. Usar la sección actual del HAL, evitando las lecturas en caché. Sincronizar con el tiempo monotónico del teléfono. Detener la prueba si Android indica nivel severo o superior.

### 2. Aislar el costo del navegador

| Ensayo | Mantener ambas salidas activas | Pregunta |
|---|---|---|
| A | Panel oculto, mismas escenas en bucle | ¿Cuánto consume el resto de OBS? |
| B | Panel visible con el mismo formulario de Facebook | ¿Qué añade la página estática? |
| C | Panel visible con chat o movimiento sintético local | ¿Qué cambia al actualizar el contenido? |
| D | Repetir el caso más costoso con un único cambio de código | ¿Hay una mejora repetible sin perder funciones? |

Hacer rondas de 10 minutos. Mantener brillo, orientación, tamaño de panel, temperatura ambiente, carga USB, otras aplicaciones y perfil de salida comparables. Dejar enfriar entre rondas, procurando temperaturas iniciales a menos de 0,5 °C entre sí. Alternar el orden A/B y B/A. Registrar por separado el proceso principal, los procesos Gecko y la instalación original. Si la aplicación original está inactiva al comenzar, dejarla cerrada durante las rondas.

### 3. Optimizar el componente que indiquen los datos

- Si pesa el panel oculto, revisar visibilidad, temporizadores, sesiones de Gecko y reanudación. Confirmar que ocultar la vista no corta servicios de chat necesarios. Si pesa el formulario estático, buscar repintados y cambios de tamaño redundantes. Probar que el teclado conserve el foco al escribir usuario y contraseña ficticios.
- Si el costo también aparece en A, separar decodificación de video, previsualizaciones, composición 9:16 y codificación simultánea. Revisar además el consumo de la instancia en segundo plano y su suspensión en reposo.
- Para **ARM NEON**, ya hay código en `android-alpha.cpp` y `android-audio-simd.cpp`. La prueba de transparencia anterior midió una operación concreta. Comprobar primero que la ruta costosa realmente pasa por ese código. Si corresponde, comparar la ruta escalar y SIMD con los mismos datos, validar píxeles, anchos impares, filas con relleno y medir otra vez la transmisión completa.
- Proteger la resolución, los FPS y el bitrate de emisión. No aceptar un ahorro conseguido a costa de una salida congelada, vínculos rotos o un navegador inutilizable.

### 4. Comprobar y entregar

1. Comparar el aumento y el pico de temperatura de batería y superficie, el tiempo hasta el aviso térmico, los FPS por minuto, los intervalos y los contadores de OBS. Exigir resultados repetibles antes de atribuir ahorro al cambio.
2. Repetir la prueba de seis cambios de escena, el modo Estudio, la escritura con teclado y la apertura de los paneles en Qt. Revisar el arranque de la transmisión en Qt por posibles desplazamientos.
3. Detener las salidas. Retirar únicamente los reenvíos y la instalación temporal creados para la prueba. Comparar localmente las huellas de escenas, perfiles y preferencias de la instalación original, sin divulgar sus contenidos.
4. Entregar un resumen antes/después, pruebas pendientes, rutas de archivos y APK de prueba si se compiló. Conservar el APK de referencia. No publicar ni actualizar la instalación principal sin que lo pida el usuario.

## Mapa del código

| Área | Archivos desde la raíz |
|---|---|
| Flutter | `flutter_ui/lib/main.dart`, `services/obs_bridge.dart` y `widgets/{vertical_studio,vertical_editor,studio_sheets,touch_crop_editor}.dart` bajo `flutter_ui/lib/` |
| Android Java | En `android/app/src/main/java/org/obsandroid/port/`, revisar `FlutterStudioActivity.java`, `CustomBrowserDockManager.java`, `BrowserSourceManager.java`, `BrowserFrameGate.java`, `CaptureService.java` y `ThermalController.java`. Distinguir el panel de navegador de una fuente web en escena. |
| Motor | En `android/app/src/main/cpp/`, revisar `obs-flutter-vertical.cpp` y su cabecera, `obs-flutter-engine.cpp`, `obs-flutter-studio-ops.cpp`, `android-multistream.cpp` y `CMakeLists.txt`. |
| Qt | `patches/obs-studio/0047-android-flutter-browser-docks-and-stream-layout.patch` y `android/source-manifest.json`. El árbol `out/src/obs-studio` es generado. Mantener reproducibles los cambios mediante los parches. |
| Pruebas | `flutter_ui/test/vertical_studio_test.dart`, `flutter_ui/test/vertical_browser_test.dart`, `android/app/src/debug/cpp/egm-regression.cpp`, `scripts/test-egm-device.ps1`, `scripts/mobile_telemetry.py`, `scripts/test-performance-device.py`. |
| Documentación | `docs/ESTUDIO-VERTICAL-2026-12-04.md`, `docs/REPOSO-ECO-ADB.md`, `docs/NEON-LOCAL-2026-12-15.md`, `docs/REPOSO-Y-NEON-2026-12-15.md`. |

## Comandos de partida en PowerShell

```powershell
# Ejecutar desde la raíz del repositorio.
git status --short --branch
git ls-files --others --exclude-standard
git diff --check
adb devices -l
Push-Location flutter_ui
try {
    dart analyze lib test
    flutter test --no-pub -r expanded
} finally {
    Pop-Location
}
& ./scripts/build-apk.ps1 -RegressionApp -WithMobilePlugins
$meta = Get-Content -Raw android/app/build/outputs/apk/debug/output-metadata.json | ConvertFrom-Json
if ($meta.applicationId -ne 'org.obsandroid.port.egmtest') { throw 'Paquete incorrecto' }
$meta.elements | Select-Object versionName, outputFile
```

Si se modifican los parches de Qt, verificar la serie con `python scripts/verify-patch-manifest.py --check-local-tree out/src/obs-studio`. Revisar antes las dependencias locales y los permisos de uso de los componentes incluidos en la compilación.

## Evidencia local

- `out/thermal-local-20261218/Informe-Samsung.html` y `Por-minuto.csv` contienen la curva y los resultados. En esa carpeta están también `thermal.csv`, `obs.jsonl`, `cpu.csv`, `horizontal.csv` y `vertical.csv`. Los dos últimos son registros de FFmpeg en formato framecrc.
- `out/vertical-local-20261218/simultanea/measures.json` y `out/vertical-local-20261218/Samsung-escenas-vinculadas.mp4` documentan la prueba independiente con colores sintéticos.
- El paquete de traspaso contiene el plan, el informe, los datos por minuto y las mediciones sintéticas. El código fuente permanece en el equipo del usuario. Si Gemini trabaja fuera del equipo, usar los archivos necesarios del árbol local con autorización del usuario y excluir secretos, medios personales y binarios privados.
