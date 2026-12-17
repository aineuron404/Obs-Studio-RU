# SPDX-License-Identifier: GPL-2.0-or-later
"""Host regression tests for the device endurance sampler."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from mobile_telemetry import MobileTelemetry, counters


def adb_reading(second, ticks, gpu='250 1000', pid=12):
    fields = ['S'] + ['0'] * 10 + [str(ticks), '0']
    return ['100', f'{second}.00 0.0', f'{pid} (OBS app) ' + ' '.join(fields), gpu, '  temperature: 374']


class TelemetryTest(unittest.TestCase):
    def test_counter_support(self):
        self.assertIsNone(counters([]))
        self.assertIsNone(counters(adb_reading(1, 5, '0 0'))['gpu_device_pct'])
        row = counters(adb_reading(15, 750, 'Permission denied'))
        self.assertEqual((row['cpu_seconds'], row['battery_c']), (7.5, 37.4))
        self.assertIsNone(row['gpu_device_pct'])

    def test_aborted_run_preserves_samples(self):
        with TemporaryDirectory() as directory:
            recorder = MobileTelemetry(directory, 'org.obsandroid.port.egmtest')
            for second in [12, 15, 18, 18, 21]:
                def command(*args, **kwargs):
                    raw = '\n'.join(adb_reading(second, second * 50))
                    return SimpleNamespace(stdout=raw.encode())
                recorder.sample(command, dict(count=second, run_id=1,
                    last=dict(fps=30, health=dict(process_pss_mb=412, thermal=1))))
            summary = recorder.finish(900, False)
            self.assertFalse(summary['media_validated'])
            self.assertEqual(summary['samples'], 4)
            self.assertEqual(summary['cpu_core_pct'], 50)
            self.assertEqual(summary['gpu_device_pct'], 25)
            rows = (Path(directory) / 'telemetry.ndjson').read_text().splitlines()
            self.assertEqual(json.loads(rows[-1])['second'], 21)

    def test_restarted_process_and_usb_gap(self):
        with TemporaryDirectory() as directory:
            recorder = MobileTelemetry(directory, 'org.obsandroid.port.egmtest')
            for second,pid in [(10,12), (20,13), (45,13)]:
                recorder.sample(lambda *a,**kw: SimpleNamespace(
                    stdout='\n'.join(adb_reading(second, second * 50, pid=pid)).encode()),
                    dict(count=second,run_id=1,last=dict(health={})))
            self.assertIsNone(recorder.finish(1800, False)['cpu_core_pct'])


if __name__ == '__main__':
    unittest.main()
