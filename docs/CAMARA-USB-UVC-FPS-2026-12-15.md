# Fluidez de cámara USB UVC

## Corrección

El analizador nativo leía `dwDefaultFrameInterval` en el desplazamiento usado por MJPEG y vídeo sin compresión también para descriptores `FRAME_BASED`. En ese formato el intervalo predeterminado comienza en el desplazamiento 17 y el tipo de intervalos está en 21. La lectura anterior podía proponer al dispositivo una frecuencia incorrecta. Ahora se interpreta el formato según sus offsets y se elige un intervalo anunciado que se acerque a 30 FPS sin pedir una cadencia más alta cuando la cámara ofrece una alternativa compatible. Los intervalos continuos respetan mínimo, máximo y paso.

La corrección no cambia la resolución de salida ni el FPS del codificador. El log UVC ahora incluye el FPS solicitado, útil para comparar la negociación con los cuadros que entrega la cámara.

## Verificación local

- Prueba C++ con seis descriptores sintéticos: PASS para intervalos discretos de MJPEG, frame-based, cámara limitada a 15 FPS, cámara que solo admite más de 30 FPS, rango continuo y descriptor truncado.
- APK ARM64 compilada con RustMedia y NDI: `0.6.0+uvc-fluidity-20261215`, SHA-256 `C4D336886B416FE2506F78CECEF4984360F0325A185C36F5D936F0D47A1E7E00`.
- Instalación ADB sobre la app existente: PASS; `firstInstallTime` se conservó y no había proyección ni cliente de cámara activo.
- La cámara UVC estaba desconectada durante la conexión ADB. Por eso todavía falta verificar la fluidez y el FPS real con el dispositivo USB conectado. La batería marcaba 41,8 °C y nivel térmico 2 al instalar, así que no se ejecutó una prueba de carga adicional.
