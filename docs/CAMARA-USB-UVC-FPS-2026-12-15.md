# Fluidez de cámara USB UVC

## Corrección

El analizador nativo leía `dwDefaultFrameInterval` en el desplazamiento usado por MJPEG y vídeo sin compresión también para descriptores `FRAME_BASED`. En ese formato el intervalo predeterminado comienza en el desplazamiento 17 y el tipo de intervalos está en 21. La lectura anterior podía proponer al dispositivo una frecuencia incorrecta. Ahora se interpreta el formato según sus offsets y se elige un intervalo anunciado que se acerque a 30 FPS sin pedir una cadencia más alta cuando la cámara ofrece una alternativa compatible. Los intervalos continuos respetan mínimo, máximo y paso.

La corrección no cambia la resolución de salida ni el FPS del codificador. La selección ahora penaliza modos inferiores a 30 FPS, de modo que una fuente YUY2 de 1080p5 no gane a MJPEG 1080p30 por evitar la decodificación. El log UVC registra el intervalo negociado y la tasa real de cuadros entregados cada dos segundos.

Mientras UVC está activa, el modo de ahorro no limita su vista previa a 15 FPS ni StudioIdle la reduce a 5 FPS; se conserva el presupuesto térmico normal. Los niveles térmicos severos siguen aplicando el límite de seguridad previsto.

## Verificación local

- La prueba C++ de 10 casos pasa: selección de intervalo más cuatro casos de penalización de modos lentos.
- La prueba física con la compilación anterior encontró el fallo: YUY2 720p10 y 1080p5, cuadros incompletos y reinicios del watchdog. Esta evidencia motivó la penalización por FPS.
- APK ARM64 v0.7.0 compilada con RustMedia y NDI: `versionCode=2026121501`, `versionName=0.7.0+uvc-fluidity-20261215`, SHA-256 `6B7A95DFF4703EF2CAB0194F0683DAA417E37CE37E303373E9743A4F7D8F9984`. Firma Android Debug.
- La compilación r2 anterior se instaló por ADB y abrió correctamente. v0.7.0 aún no se instala en el teléfono para no interrumpir la prueba de cámara en curso.
- Aún falta validar la fluidez, el modo negociado y los FPS reales de v0.7.0 con la BRIO conectada. La prueba requiere desconectarla para volver a ADB por USB.
