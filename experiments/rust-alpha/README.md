# Transparencia de fuentes web en Android ARM64

Prueba local sobre 763145e, Samsung SM-S931B, 15 de diciembre de 2026. Se compara el procesamiento de AndroidRgbaFrame::submitBitmap con implementaciones experimentales propias. No se incorporó código de obs-rust.

Desde la raíz del proyecto, con ADB conectado a un único dispositivo, NDK 29.0.14206865, Python 3 y rustc con destino aarch64-linux-android instalado, ejecutar

```powershell
python experiments/rust-alpha/run.py
python experiments/rust-alpha/run.py --neon
python experiments/rust-alpha/run.py --rust-neon
```

Se usó rustc 1.100.1 en out/rust-ab/tool. Los CSV de muestras y resúmenes quedan en out/rust-ab. Cada ejecución extrae el código C++ de la app y lo compila con Clang a -O3. Rust usa opt-level 3. Las variantes NEON trabajan con varios píxeles por instrucción. El ejecutable temporal se elimina del teléfono al terminar.

Se usó el núcleo 2, con 6 rondas de calentamiento y 40 comparaciones por caso alternando el orden. Se comprueban los bytes de toda la imagen, incluido el relleno de fila. Las dimensiones pequeñas de prueba ejercitan los píxeles sobrantes. Las entradas son sintéticas y la carga del teléfono puede variar. No se mide Firefox, el compositor completo, la codificación ni el gasto energético.

## Resultados a 1080 × 1920

Medianas en milisegundos por imagen. Cada fila tiene su propia medición de referencia.

| Variante | C++ original, página | Variante, página | C++ original, HTML doble | Variante, HTML doble |
|---|---:|---:|---:|---:|
| Rust | 4,325 | 4,357 | 4,259 | 3,852 |
| C++ NEON | 4,360 | 0,380 | 3,999 | 1,054 |
| Rust NEON | 4,318 | 0,392 | 3,941 | 1,679 |

La página simple elimina un color de fondo y el HTML doble reconstruye alfa con dos fondos. Para esta operación conviene probar C++ NEON dentro de la app antes de añadir una dependencia de Rust. El siguiente ensayo debería medir tiempos de fotograma, consumo y temperatura en sesiones equivalentes con fuentes transparentes activas.
