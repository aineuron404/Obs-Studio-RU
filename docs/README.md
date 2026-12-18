# Índice de Documentación — OBS Android Port

## 1. Documentación Troncal Vigente
- [README principal](../README.md) — Resumen del port, capacidades y flujo rápido de compilación.
- [Arquitectura actual y glosario](ARQUITECTURA.md) — Frontends (`FlutterStudioActivity` por defecto + `QtObsActivity`), backend EGL/GLES 3.2, capa JNI y seguridad.
- [Dependencias y comandos de compilación](DEPENDENCIAS.md) — Toolchains fijados, tabla de dependencias, flags de `build-apk.ps1` y secuencia completa.
- [Licencias y distribución](LICENCIAS.md) — Licenciamiento `GPL-3.0-or-later` de la obra combinada, inventario completo y exclusiones Release.
- [Base común Android/iOS](PLATAFORMAS-MOVILES.md) — Contrato de medios (`mobile-media-contract.h`) y hoja de ruta multiplataforma.

## 2. Guías de Funciones e Informes Recientes
- [Zero-Copy OES, rotación, WebM alfa y prueba térmica de 10 min (18/12/2026)](HANDOFF-GEMINI-2026-12-18.md) — Resumen de parches `0048`–`0051`, perfil de hilos y resultados térmicos en doble salida.
- [Verificación multimedia 56/56 (18/12/2026)](VERIFICACION-MULTIMEDIA-2026-12-18.md) — Rotación `0°/90°/180°/270°`, vista previa 9:16 antes de emitir, alfa WebM VP8/VP9, RTMP/RTSP, teclado Flutter y Qt.
- [Handoff técnico OES y lienzo vertical Flutter (18/12/2026)](HANDOFF-CODEX-2026-12-18.md) y [Plan térmico inicial (18/12/2026)](PLAN-GEMINI-NEON-2026-12-18.md).
- [Plugins móviles y automatización](PLUGINS-MOVILES-2026-12-17.md) — Director, subtítulos locales, MIDI, shader, monitor de audio, OMT, SRTLA y pantalla negra.
- [Captura web y consumo en Samsung](OPTIMIZACION-WEB-2026-12-16.md) — Medición conjunta de procesos y comprobación del movimiento recibido por RTMP.
- [Perfiles móviles y pruebas de rendimiento](PERFILES-MOVILES-2026-12-16.md) — Vista previa, diagnóstico por fuente, controles de una mano y pruebas aisladas.
- [Waveform y HTML Source](PLUGINS-WAVEFORM-HTML-SOURCE.md) — Visualizador de espectro y fuente HTML sobre Firefox GeckoView.
- [Multichat](MULTICHAT.md) — Combinación de hasta 6 canales YouTube, Twitch y Kick.
- [Captura por sesión](CAPTURA-POR-SESION.md) — Permisos y ciclo de vida de capturas.
- [Plantillas de escenas](PLANTILLAS-DE-ESCENAS.md) — Catálogo de plantillas prearmadas.
- [Estudio vertical 9:16](ESTUDIO-VERTICAL-2026-12-04.md) — Lienzo vertical independiente y backtrack.
- [Cámara USB UVC y FPS](CAMARA-USB-UVC-FPS-2026-12-15.md) — Capturadoras y cámaras USB UVC.
- [Firefox GeckoView y reposo](FIREFOX-Y-REPOSO.md) / [Ahorro en directo](AHORRO-EN-DIRECTO-2026-12-16.md) / [Ajustes de ciclos Android](AJUSTES-CICLOS-ANDROID-2026-12-16.md).

## 3. Plataformas Experimentales
- [Spike de viabilidad iOS (`ios/`)](../ios/README.md) — Prueba nativa AVFoundation + VideoToolbox (requiere macOS/Xcode; no integra `libobs`).

## 4. Documentación Histórica y Verificaciones por Hito
- [Plan original Android](PLAN-ANDROID.md) y [Clasificación de plugins upstream](plugins.csv).
- [Plan de consolidación móvil](PLAN-CONSOLIDACION-MOVIL-2026-12-04.md) y [Verificación de consolidación](VERIFICACION-CONSOLIDACION-MOVIL-2026-12-04.md).
- Informes históricos de fases: `VERIFICACION-FASE1.md` a `VERIFICACION-FASE12.md`, `VERIFICACION-FASES2-3.md`.
- Informes técnicos puntuales: [Rendimiento](VERIFICACION-RENDIMIENTO-2026-11-25.md), [Gráficos y ADPF](VERIFICACION-GRAFICOS-ADPF-2026-12-01.md), [Mejoras juegos/PGO](VERIFICACION-MEJORAS-JUEGOS-2026-12-03.md), [Recorte táctil](VERIFICACION-RECORTE-TACTIL-2026-12-04.md), [Ahorro térmico](VERIFICACION-AHORRO-TERMICO.md), [Move & Stinger](VERIFICACION-MOVE-STINGER.md), [Director automático](VERIFICACION-DIRECTOR-AUTOMATICO.md), [Navegador VDO.Ninja](VERIFICACION-NAVEGADOR-VDO-NINJA.md).
