# OBS Android · Pruebas multimedia del 18 de diciembre de 2026

## Cambios locales

- El parche `0050` lee la matriz de visualización de FFmpeg y admite 0°, 90°, 180° y 270°. El renderizador OES aplica el giro al muestrear el recorte de la GPU. Las otras rutas usan la rotación asíncrona de OBS. Se conserva el contexto de la fuente durante la decodificación completa en caché.
- Una vista auxiliar como el editor vertical puede mostrar el primer fotograma de un archivo local con reinicio al activar. No activa Programa ni inicia la reproducción del audio. Si la vista abrió el archivo porque se había cerrado al quedar inactivo, lo libera al ocultarse. También se corrigieron la búsqueda en pausa y el procesamiento de órdenes durante el reposo.
- El parche `0051` conserva el alfa de WebM de 8 bits en la ruta nativa VP8/VP9 cuando FFmpeg no incluye libvpx. El decodificador asocia el bloque adicional de transparencia con el cuadro de color. La prueba física usó VP9.

## Resultados en el Samsung SM-S931B

La variante temporal fue `org.obsandroid.port.egmtest`. Se usaron medios sintéticos, datos ficticios y direcciones de bucle local. Se retiraron la variante y los reenvíos ADB. La aplicación principal permaneció intacta durante estas pruebas. La [etapa siguiente](HANDOFF-GEMINI-2026-12-18.md) incluye la instalación y la medición de diez minutos.

| Comprobación | Resultado |
|---|---|
| Prueba multimedia final | 56 de 56 verificaciones correctas. Se leyeron píxeles de las cuatro esquinas, dimensiones y estados de las fuentes. |
| Vista 9:16 | Escena de 180 × 320 a partir de video de 320 × 180 con matriz de rotación. Se verificaron la vista previa, la activación, la vuelta a vista previa y el cierre. |
| Otras rutas | ByteBuffer, caché, reemplazo en reposo, pausa, salto, reanudación, corrección de color, croma y recorte. |
| WebM VP9 con indicador de stinger | El valor de transparencia leído pasó de 255 a 127 sobre 255, igual al archivo de referencia. Se probó la fuente, sin ejecutar una transición completa. |
| Entradas RTMP y RTSP | Ambos receptores mostraron el patrón H.264. El primer intento de red intermitente coincidió con el bloqueo de la app aislada por Android App Standby. Se repitió con la variante activa. La última pasada usó ADB inalámbrico tras desconectarse el USB. |
| Teclado Flutter | El formulario local recibió nueve caracteres de usuario y diez de contraseña. El teclado siguió abierto y los campos conservaron sus valores. |
| Paneles de Qt | Se creó LocalFlutter desde Flutter y se abrió en Qt con el otro panel disponible. Las áreas comparadas del formulario y las pestañas se mantuvieron idénticas al iniciar, emitir y detener. Sin superposición observada. |
| Emisión Qt | Receptor local H.264 de 1280 × 720. Se recibieron 246 cuadros en unos 8,2 s, con separación máxima de 34 ms. La cámara y el micrófono estaban sin permiso. Esta pasada verifica la disposición y el arranque, con el lienzo negro previsto. |
| Verificaciones del proyecto | 25 pruebas Flutter, análisis Dart limpio, 51 parches aplicados sobre la revisión fijada y 171 entradas del manifiesto comprobadas. |

Las pruebas de interfaz se realizaron antes del ajuste final de la ruta en caché. No se repitió el ensayo térmico de diez minutos ni se midieron ahorros adicionales. Quedan fuera de esta prueba las matrices con reflejo o ángulo arbitrario, las cámaras de red reales y el rendimiento prolongado de WebM con alfa.

## Reproducción

Usar una instalación de regresión libre en el dispositivo, con ADB, Python y FFmpeg en el PATH. El script no instala ni desinstala aplicaciones. Para las pruebas de red, abrir una vez la variante de prueba si Android indica que está inactiva. El script comprueba el paquete aislado y no reemplaza reenvíos existentes.

```powershell
$env:JAVA_HOME = 'C:\Program Files\Android\Android Studio\jbr'
python scripts/verify-patch-manifest.py --local-source upstream/obs-studio --check-local-tree out/src/obs-studio
# Con las bibliotecas del árbol parcheado ya compiladas y sincronizadas
Push-Location android
.\gradlew.bat :app:assembleDebug -PegmRegressionApp=true
Pop-Location
$serial = Read-Host 'Transporte ADB del Samsung'
$dir = Join-Path out ('media-' + (Get-Date -Format yyyyMMdd-HHmmss))
python scripts/test-media-preview-device.py --serial $serial --out $dir --rtmp --rtsp
```

## Archivos locales

- Evidencia en `out/handoff-codex-20261218/`. El detalle de resultados está en `trial-09/result.json`, `qt-layout.json`, `qt-rtmp.csv` y `login.log`.
- APK principal de depuración ARM64 preparada en `out/artifacts/OBS-Android-Vertical-OES-Rotacion-20261218-arm64.apk`. La firma coincide con la APK OES anterior. Las bibliotecas de Flutter, libobs y obs-ffmpeg coinciden con las de la última variante de prueba.
- SHA-256 de la APK principal `7DBC3DAF0C72C0897C9F2E6AC71D2682E77A22B28F603EA7F8FEF7DDB5123077`.
