// SPDX-License-Identifier: GPL-2.0-or-later
// Modelo aislado de los filtros de entrada. No invoca OBS, Android ni una GPU.
import assert from 'node:assert/strict'

const second = 1_000_000_000
const seconds = 60

function simulate(sourceHz, num, den, route) {
  // obs-jni.cpp, targetVideoFps. Eco desactivado.
  const fps = Math.floor(num / den)
  const screenMin = Math.max(15_500_000, Math.floor(second / fps) - 1_500_000)
  // ThermalBudget.captureIntervalMs con una fuente web y sin límite térmico menor.
  const webMinMs = Math.ceil(1000 / fps)
  let lastScreen = -second, nextWeb = 0, current = 0, proposed = 0, nextSlot = 0
  for (let i = 0; i < sourceHz * seconds; i++) {
    const ns = Math.floor(i * second / sourceHz)
    const ms = Math.floor(ns / 1_000_000)
    if (route === 'pantalla' && ns - lastScreen >= screenMin) {
      lastScreen = ns
      current++
    }
    if (route === 'web' && ms >= nextWeb) {
      nextWeb = ms + webMinMs
      current++
    }
    // Referencia de fase fija, sin deriva acumulada ni recuperación en ráfaga.
    // Aquí solo se simulan llegadas periódicas, sin retener imágenes.
    if (ns >= Math.floor(nextSlot * second * den / num)) {
      proposed++
      nextSlot = Math.max(nextSlot + 1, Math.floor(ns * num / (second * den)) + 1)
    }
  }
  return [current / seconds, proposed / seconds]
}

const cases = [
  ['pantalla', 60, 30, 1], ['pantalla', 90, 60, 1], ['pantalla', 120, 60, 1],
  ['pantalla', 60, 24, 1], ['pantalla', 60, 30000, 1001],
  ['web', 60, 30, 1], ['web', 60, 60, 1], ['web', 120, 30, 1],
]
for (const [route, hz, num, den] of cases) {
  const [current, proposed] = simulate(hz, num, den, route)
  assert.ok(Math.abs(proposed - num / den) <= 1 / seconds)
  console.log(route, hz, 'Hz ->', num / den, 'FPS | actual', current, '| referencia', proposed)
}
assert.deepEqual(simulate(90, 60, 1, 'pantalla'), [45, 60])
assert.deepEqual(simulate(60, 24, 1, 'pantalla'), [20, 24])
assert.deepEqual(simulate(120, 60, 1, 'pantalla'), [60, 60])
