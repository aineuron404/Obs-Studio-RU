# SPDX-License-Identifier: GPL-2.0-or-later
"""Incremental OBS process and device counters. No raw logcat or scene contents."""
import json
import statistics
from pathlib import Path


def counters(lines):
    """Parse one shell read, retaining CPU data on phones without Adreno."""
    try:
        hz = int(lines[0])
        uptime = float(lines[1].split()[0])
        pid = int(lines[2].split()[0])
        fields = lines[2].rsplit(')', 1)[1].split()
        ticks = int(fields[11]) + int(fields[12])
        if hz <= 0:
            return None
    except (ValueError, IndexError):
        return None
    gpu = None
    temperature = None
    for line in lines[3:]:
        try:
            if line.strip().startswith('temperature:'):
                temperature = int(line.split(':')[1]) / 10
            elif len(line.split()) == 2:
                busy, total = map(int, line.split())
                if total > 0 and 0 <= busy <= total:
                    gpu = busy * 100 / total
        except ValueError:
            continue
    return dict(pid=pid, uptime=uptime, cpu_seconds=ticks / hz,
                gpu_device_pct=gpu, battery_c=temperature)


class MobileTelemetry:
    def __init__(self, folder, package):
        self.folder = Path(folder)
        self.package = package
        self.rows = []
        self.run_id = None

    def sample(self, command, progress):
        second = progress.get('count', 0)
        if second <= 0 or (self.rows and second <= self.rows[-1]['second']):
            return
        if self.run_id is None:
            self.run_id = progress['run_id']
        if self.run_id != progress.get('run_id'):
            return
        # Package is allowlisted by the caller. Only read the main process.
        query = (f'p=$(pidof {self.package}); test -n "$p" || exit 1; '
                 'getconf CLK_TCK; cat /proc/uptime /proc/$p/stat; '
                 'cat /sys/class/kgsl/kgsl-3d0/gpubusy 2>/dev/null; '
                 'dumpsys battery | grep "^  temperature:"')
        raw = command('shell', query, check=False)
        rec = counters(raw.stdout.decode(errors='replace').splitlines())
        if rec is None:
            return
        last = progress['last']
        health = last['health']
        rec.update(second=second, pss_mb=health.get('process_pss_mb'), thermal=health.get('thermal'),
                   fps=last.get('fps'), render_ms=last.get('render_ms'), cpu_core_pct=None,
                   interval=0, version=health.get('app_version'))
        if self.rows:
            prev = self.rows[-1]
            dt = rec['uptime'] - prev['uptime']
            dc = rec['cpu_seconds'] - prev['cpu_seconds']
            if rec['pid'] == prev['pid'] and 0 < dt < 15 and dc >= 0:
                rec.update(cpu_core_pct=dc * 100 / dt, interval=dt)
        self.rows.append(rec)
        with (self.folder / 'telemetry.ndjson').open('a', encoding='utf-8') as output:
            output.write(json.dumps(rec) + '\n')

    def finish(self, requested, validated):
        rows = self.rows
        stable = [r for r in rows if r['second'] > 15]
        def values(source, key):
            return [r[key] for r in source if r[key] is not None]
        def avg(key):
            series = values(stable, key)
            return round(statistics.mean(series), 2) if series else None
        dt = sum(r['interval'] for r in stable)
        cpu = sum((r['cpu_core_pct'] or 0) * r['interval'] for r in stable)
        temps = values(rows, 'battery_c')
        mem = values(rows, 'pss_mb')
        summary = dict(seconds_requested=requested, samples=len(rows),
                       last_second=rows[-1]['second'] if rows else None,
                       version=rows[-1]['version'] if rows else None,
                       media_validated=validated, cpu_seconds_covered=round(dt, 2),
                       cpu_core_pct=round(cpu / dt, 2) if dt else None,
                       gpu_device_pct=avg('gpu_device_pct'), gpu_samples=len(values(stable, 'gpu_device_pct')),
                       pss_mb=avg('pss_mb'), pss_peak_mb=max(mem, default=None),
                       battery_start_c=temps[0] if temps else None, battery_end_c=temps[-1] if temps else None,
                       battery_peak_c=max(temps, default=None), thermal_peak=max(values(rows, 'thermal'), default=None),
                       render_ms=avg('render_ms'), fps_min=min(values(stable, 'fps'), default=None))
        (self.folder / 'telemetry-summary.json').write_text(json.dumps(summary, indent=2), encoding='utf-8')
        print('MOBILE_TELEMETRY ' + json.dumps(summary), flush=True)
        return summary
