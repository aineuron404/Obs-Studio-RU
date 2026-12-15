# Fluidez de cámara USB UVC

## Corrección

El analizador nativo leía `dwDefaultFrameInterval` en el desplazamiento usado por MJPEG y vídeo sin compresión también para descriptores `FRAME_BASED`. En ese formato el intervalo predeterminado comienza en el desplazamiento 17 y el tipo de intervalos está en 21. La lectura anterior podía proponer al dispositivo una frecuencia incorrecta. Ahora se interpreta el formato según sus offsets y se elige un intervalo anunciado que se acerque a 30 FPS sin pedir una cadencia más alta cuando la cámara ofrece una alternativa compatible. Los intervalos continuos respetan mínimo, máximo y paso.

La corrección no cambia la resolución de salida ni el FPS del codificador. La selección ahora penaliza modos inferiores a 30 FPS, de modo que una fuente YUY2 de 1080p5 no gane a MJPEG 1080p30 por evitar la decodificación. El log UVC registra el intervalo negociado y la tasa real de cuadros entregados cada dos segundos.

Mientras UVC está activa, el modo de ahorro no limita su vista previa a 15 FPS ni StudioIdle la reduce a 5 FPS; se conserva el presupuesto térmico normal. Los niveles térmicos severos siguen aplicando el límite de seguridad previsto.

## Verificación local

- La prueba C++ de 10 casos pasa: selección de intervalo más cuatro casos de penalización de modos lentos.
- La prueba física con la compilación anterior encontró el fallo: YUY2 720p10 y 1080p5, cuadros incompletos y reinicios del watchdog. Esta evidencia motivó la penalización por FPS.
- APK ARM64 r2 compilada con RustMedia y NDI: `0.6.0+uvc-fluidity-r2-20261215`, SHA-256 `D62322DF8666132CD69E27424516714DE9FF25FF2CB3C4AE0AE77933E64D017F`.
- Instalación ADB sobre la app existente: PASS; `versionName=0.6.0+uvc-fluidity-r2-20261215`. El nivel de batería se conservó y estaba en 39,8 °C al consultar después de instalar.
- Aún falta validar la fluidez, el modo negociado y los FPS reales de r2 con la BRIO conectada. La prueba requiere desconectarla para volver a ADB por USB.
