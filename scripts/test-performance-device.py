# SPDX-License-Identifier: GPL-2.0-or-later
"""Debug APK only. Private fixtures, loopback RTMP and app-private MP4; no public stream keys."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import time
import urllib.request
from mobile_telemetry import MobileTelemetry

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--serial', required=True)
    parser.add_argument('--package', default='org.obsandroid.port')
    parser.add_argument('--mode', choices=['smoke', 'resize', 'adaptive', 'codecs', 'vtuber', 'vertical', 'real', 'camera', 'screen_camera', 'browser'], default='smoke')
    duration = parser.add_mutually_exclusive_group()
    duration.add_argument('--seconds', type=int, default=20)
    duration.add_argument('--minutes', type=int, choices=(15, 30, 60),
                          help='Isolated endurance run with CPU/GPU/PSS, thermal sampling and host decode')
    parser.add_argument('--telemetry', action='store_true', help='Write incremental device counters every 3 seconds')
    parser.add_argument('--sdk-root', default=os.environ.get('ANDROID_SDK_ROOT', str(Path(os.environ['LOCALAPPDATA']) / 'Android/Sdk')))
    parser.add_argument('--interrupt-at', type=int, default=0, help='Close only the local test RTMP connections at this second')
    parser.add_argument('--usb-reconnect-at', type=int, default=0,
                        help='Force only the selected ADB transport to reconnect at this sample')
    parser.add_argument('--keep-studio', action='store_true', help='Use the open OBS session and keep its screen permission')
    parser.add_argument('--host-decode', action='store_true', help='Decode received files on the PC without pushing them back to the device')
    args = parser.parse_args()
    if args.minutes:
        args.seconds = args.minutes * 60
        args.package = 'org.obsandroid.port.egmtest'
        args.telemetry = args.host_decode = True
    if args.package not in ('org.obsandroid.port', 'org.obsandroid.port.egmtest'):
        parser.error('--package must be an OBS production or isolated regression package')
    if not 12 <= args.seconds <= 3600:
        parser.error('--seconds must be between 12 and 3600')
    if args.mode == 'adaptive' and args.seconds < 30:
        parser.error('--mode adaptive requires at least 30 seconds')
    if args.usb_reconnect_at and not 3 <= args.usb_reconnect_at <= args.seconds - 30:
        parser.error('--usb-reconnect-at requires at least 30 seconds after the reset')
    if args.usb_reconnect_at and args.interrupt_at:
        parser.error('Select one controlled interruption per run')
    run = ROOT / 'out/performance-checks' / (args.mode + '-' + time.strftime('%Y%m%d-%H%M%S'))
    run.mkdir(parents=True)
    adb = Path(args.sdk_root) / 'platform-tools/adb.exe'
    base = [str(adb), '-s', args.serial]
    telemetry = MobileTelemetry(run, args.package) if args.telemetry else None
    media_validated = False

    def command(*words, check=True):
        result = subprocess.run(base + list(words), stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if check and result.returncode:
            raise RuntimeError('ADB operation failed: ' + result.stderr.decode(errors='replace'))
        return result

    def read_report(name):
        result = command('shell', 'run-as', args.package, 'cat', 'files/' + name, check=False)
        try:
            return json.loads(result.stdout) if result.returncode == 0 else None
        except (ValueError, UnicodeError):
            return None

    def report_stamp(name):
        # finishTrace atomically replaces the file. Avoid copying the previous
        # hour's entire report over USB every three seconds during the next run.
        result = command('shell', 'run-as', args.package, 'stat', '-c', '%i-%s-%Y',
                         'files/' + name, check=False)
        return result.stdout.strip() if result.returncode == 0 else None

    def restore_transport_if_needed(second):
        listed = command('reverse', '--list', check=False)
        if listed.returncode:
            return
        present = {line.split()[1] for line in listed.stdout.decode().splitlines() if len(line.split()) == 3}
        restored = []
        for port in ('tcp:1935', 'tcp:18081'):
            if port not in present and command('reverse', port, port, check=False).returncode == 0:
                restored.append(port)
        if restored:
            with (run / 'usb-tunnel-restorations.ndjson').open('a', encoding='utf-8') as trace:
                trace.write(json.dumps({'after_sample': second, 'restored': restored}) + '\n')
            print('LOCAL_USB_TUNNEL_RESTORED ' + str(second), flush=True)

    def retrieve_recording():
        recording = run / ('recording-' + args.mode + '.mp4')
        with recording.open('wb') as destination:
            result = subprocess.run(base + ['exec-out', 'run-as', args.package, 'cat',
                'files/performance-' + args.mode + '.mp4'], stdout=destination, stderr=subprocess.PIPE)
        if result.returncode or recording.stat().st_size == 0:
            recording.unlink(missing_ok=True)
            raise RuntimeError('Could not retrieve the recorded test file')
        return recording

    if args.minutes:
        if not command('shell', 'pm', 'path', args.package, check=False).stdout.startswith(b'package:'):
            parser.error('Install the isolated -RegressionApp build on this device first')
        if not shutil.which('ffmpeg') or not shutil.which('ffprobe'):
            parser.error('Endurance validation needs FFmpeg and FFprobe')
        existing = command('reverse', '--list').stdout.decode().splitlines()
        if any(len(line.split()) >= 2 and line.split()[1] in ('tcp:1935','tcp:18081') for line in existing):
            parser.error('Existing ADB tunnels on the test ports must remain undisturbed')
    node = shutil.which('node')
    if not node:
        raise RuntimeError('Node.js is required for the loopback RTMP receiver')
    receiver_log = (run / 'receiver.log').open('wb')
    receiver_error = (run / 'receiver-errors.log').open('wb')
    receiver = subprocess.Popen([node, str(ROOT / 'scripts/rtmp-receiver/performance.cjs'), str(run / 'received')],
        cwd=ROOT, stdout=receiver_log, stderr=receiver_error,
        creationflags=subprocess.CREATE_NO_WINDOW if os.name == 'nt' else 0)
    result_name = 'performance-' + args.mode + '.json'
    progress_name = 'performance-' + args.mode + '-progress.json'
    previous_stamp = report_stamp(result_name)
    previous_ids = {(read_report(name) or {}).get('run_id') for name in (result_name, progress_name)}
    interrupted = False
    usb_reset = None
    started = time.monotonic()
    report = None
    try:
        time.sleep(.5)
        if receiver.poll() is not None:
            raise RuntimeError('Loopback receiver could not start; check ports 1935 and 18081 and receiver-errors.log')
        fixture = ROOT / 'android/test-assets/performance-browser.html'
        command('push', str(fixture), '/data/local/tmp/performance-browser.html')
        command('shell', 'run-as', args.package, 'mkdir', '-p', 'files')
        command('shell', 'run-as', args.package, 'cp', '/data/local/tmp/performance-browser.html', 'files/performance-browser.html')
        command('reverse', 'tcp:1935', 'tcp:1935')
        command('reverse', 'tcp:18081', 'tcp:18081')
        if not args.keep_studio:
            command('shell', 'am', 'start', '-W', '-n', args.package + '/org.obsandroid.port.LauncherActivity')
            time.sleep(5)
        command('shell', 'am', 'start', '-W', '-n', args.package + '/org.obsandroid.port.PerformanceProbeActivity',
                '--es', 'mode', args.mode, '--ei', 'seconds', str(args.seconds), '--es', 'fixture_url',
                'http://127.0.0.1:18081/' + ('static-fixture.html' if args.mode == 'adaptive' else 'fixture.html'))
        print('LOCAL_PERFORMANCE_STARTED ' + str(run), flush=True)
        deadline = time.monotonic() + args.seconds + max(90, args.seconds * .15)
        while time.monotonic() < deadline:
            time.sleep(3)
            progress = read_report(progress_name)
            if progress and progress.get('run_id') not in previous_ids:
                (run / 'progress.json').write_text(json.dumps(progress, indent=2), encoding='utf-8')
                second = progress.get('count', 0)
                if second > 0:
                    restore_transport_if_needed(second)
                    if telemetry:
                        telemetry.sample(command, progress)
                if args.usb_reconnect_at and second >= args.usb_reconnect_at and usb_reset is None:
                    detail = subprocess.check_output([str(adb), 'devices', '-l'], text=True)
                    selected = next((line for line in detail.splitlines() if line.split()[:2] == [args.serial, 'device']), '')
                    if 'transport_id:' not in selected:
                        raise RuntimeError('USB reset requires the selected device to be online')
                    # Reset ADB on this serial, leaving OBS and its recording active on the phone.
                    reset = command('reconnect', check=False)
                    usb_reset = {'after_sample': second, 'original_transport': selected.split('transport_id:', 1)[1].strip(),
                                 'command_exit': reset.returncode}
                    (run / 'usb-reset.json').write_text(json.dumps(usb_reset, indent=2), encoding='utf-8')
                    print('LOCAL_USB_RESET ' + str(second), flush=True)
                if args.interrupt_at and second >= args.interrupt_at and not interrupted:
                    request = urllib.request.Request('http://127.0.0.1:18081/drop', data=b'', method='POST')
                    with urllib.request.urlopen(request, timeout=3) as response:
                        response.read()
                    interrupted = True
                    (run / 'interruption.json').write_text(json.dumps({'after_second': second}), encoding='utf-8')
                    print('LOCAL_RTMP_INTERRUPTION ' + str(second), flush=True)
            stamp = report_stamp(result_name) if previous_stamp else None
            candidate = None if stamp and stamp == previous_stamp else read_report(result_name)
            if candidate and candidate.get('run_id') not in previous_ids and ('completed' in candidate or 'error' in candidate):
                report = candidate
                break
            if receiver.poll() is not None:
                raise RuntimeError('Loopback receiver stopped unexpectedly')
        if report is None:
            raise RuntimeError('Probe timed out; unlock the phone and check the app/runtime logs')
        (run / 'report.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
        if not report.get('completed') or report.get('error'):
            if report.get('begin', {}).get('ok'):
                try:
                    retrieve_recording()
                except RuntimeError as error:
                    print('PARTIAL_RECORDING_UNAVAILABLE ' + str(error), flush=True)
            if report.get('cancelled'):
                print('LOCAL_PERFORMANCE_CANCELLED ' + str(run), flush=True)
                return
            raise RuntimeError('Device probe failed: ' + str(report.get('error')))
        samples = report['samples']
        assert len(samples) == args.seconds
        assert all(s['recording_active'] for s in samples[2:]), 'Recording stopped during the test'
        assert samples[-1]['recording_frames'] > args.seconds * 20, 'Insufficient recorded frames'
        assert all(s['encoders']['active_cpu_video_codecs'] == 0 for s in samples), 'CPU video encoding was used'
        assert all(s['fps'] >= 27 for s in samples[2:]), 'Engine did not maintain 30 FPS'
        if args.mode == 'codecs':
            assert max(s['encoders']['active_surface_codecs'] for s in samples) == 2
            assert samples[-1]['encoders']['active_surface_codecs'] == 1
        elif args.mode == 'vertical':
            assert report['begin']['vertical_shared'] and report['begin']['incompatible_canvas_rejected']
            assert samples[-1]['__perf_d']['active'] and samples[-1]['__perf_e']['active']
            assert samples[-1]['__perf_d']['video_encoder'] == samples[-1]['__perf_e']['video_encoder']
            assert samples[-1]['encoders']['active_surface_codecs'] == 2
        else:
            assert all(s['encoders']['active_surface_codecs'] == 1 for s in samples[2:])
        if args.mode in ('smoke', 'resize', 'codecs'):
            pixels = samples[-1]['pixels']
            rgb = lambda p: ((p >> 16) & 255, (p >> 8) & 255, p & 255)
            red, purple, blue = map(rgb, pixels)
            assert red[0] > 230 and red[1] < 15 and red[2] < 15
            assert 160 < purple[0] < 205 and purple[1] < 15 and 160 < purple[2] < 205
            assert blue[0] < 15 and blue[1] < 15 and blue[2] > 230
            assert max(s['browser_audio_peak_db'] for s in samples) > -30, 'No browser tone reached its mixer channel'
        if args.mode == 'vtuber':
            assert any(s['pixels'][1] != s['pixels'][2] for s in samples[3:]), 'No avatar pixels reached Program'
        if args.mode == 'adaptive':
            work = lambda index: samples[index]['health']['browser_work'][0]
            width, height = report['begin']['base_width'], report['begin']['base_height']
            if work(6).get('path') == 'hardware_buffer':
                # AHB retains the full source texture. Verify the scene scale
                # through the output pixels instead of PixelCopy dimensions.
                for i in (6, 12, 20):
                    entry = work(i)
                    assert entry['path'] == 'hardware_buffer' and entry['scale'] == 1
                    assert (entry['capture_width'], entry['capture_height']) == (width, height)
                    assert entry['frames'] > 0, 'No GPU image delivered'
                def rgb(pixel):
                    return ((pixel >> 16) & 255, (pixel >> 8) & 255, pixel & 255)
                def blue_background(pixel):
                    red, green, blue = rgb(pixel)
                    return red < 15 and green < 15 and blue > 230
                for i in (6, 20):
                    assert len(samples[i]['pixels']) == 3 and all(
                        blue_background(p) for p in samples[i]['pixels']), 'Scene item did not shrink'
                red, purple, blue = samples[12]['pixels']
                r, g, b = rgb(red)
                assert r > 230 and g < 15 and b < 15, 'Enlarged browser is not visible'
                r, g, b = rgb(purple)
                assert 160 < r < 205 and g < 15 and 160 < b < 205, 'Browser alpha was lost'
                assert blue_background(blue), 'Transparent background was lost'
            else:
                assert work(6)['capture_width'] == width // 2 and work(6)['capture_height'] == height // 2, 'Capture did not shrink'
                assert work(12)['capture_width'] == width, 'Static page did not refresh after enlarging'
                assert work(20)['capture_width'] == width // 2, 'Capture did not shrink again'
            assert not samples[24]['health']['browser_work'], 'Hidden browser continued capturing'
            if args.seconds >= 42:
                assert not samples[34]['health']['browser_work'], 'Paused source captured while hidden'
                assert samples[40]['health']['browser_work'], 'Browser did not resume after the long pause'
                assert work(40)['frames'] > work(20)['frames'], 'Browser did not deliver fresh frames'
                if work(6).get('path') == 'hardware_buffer':
                    assert work(40)['path'] == 'hardware_buffer', 'GPU capture did not resume'
                    assert samples[40]['health']['gpu_transfers']['wait_timeouts'] == 0
                    assert samples[40]['health']['gpu_transfers']['export_failures'] == 0
            else:
                assert samples[28]['health']['browser_work'], 'Browser did not resume'
            warmup = report['prepared_health']['production_work']['warmup']
            if report['prepare'].get('thermal_tier', 0) > 0 and report['begin'].get('thermal_tier', 0) > 0:
                # android-scene-warmup.cpp defers pending sources while the tier is positive.
                assert warmup['pending'] > 0, 'No warmup queued under thermal limits'
                final_warmup = samples[-1]['health']['production_work']['warmup']
                assert final_warmup['prepared'] == warmup['prepared'], 'Unexpected warmup during output'
                print('LOCAL_WARMUP_DEFERRED_THERMAL', flush=True)
            else:
                assert warmup['prepared'] > 0, 'Resources were not warmed'
            assert samples[20]['health']['production_work']['audio_monitor']['callbacks'] > 0, 'AAudio did not run'
        if args.usb_reconnect_at:
            assert usb_reset is not None, 'The requested ADB reset did not run'
            restored = run / 'usb-tunnel-restorations.ndjson'
            assert restored.exists(), 'The ADB reset did not exercise tunnel restoration'
            events = [json.loads(line) for line in restored.read_text(encoding='utf-8').splitlines()]
            after_sample = usb_reset['after_sample']
            repairs = [e for e in events if e['after_sample'] >= after_sample]
            assert any('tcp:1935' in e['restored'] for e in repairs), 'RTMP tunnel was not restored'
            assert any('tcp:18081' in e['restored'] for e in repairs), 'Fixture tunnel was not restored'
            offline = next((s['second'] for s in samples if s['second'] >= after_sample and
                            any(s.get(t, {}).get('reconnecting') for t in ('__perf_a', '__perf_b'))), None)
            assert offline is not None, 'The receiver cut was not observed'
            recovered = next((s['second'] for s in samples if s['second'] > offline and
                              all(s.get(t, {}).get('active') and not s[t].get('reconnecting')
                                  for t in ('__perf_a', '__perf_b'))), None)
            assert recovered is not None, 'Both destinations must resume after restoring the tunnel'
            usb_reset.update(first_offline_sample=offline, recovered_sample=recovered,
                             first_restoration_sample=repairs[0]['after_sample'])
            (run / 'usb-reset.json').write_text(json.dumps(usb_reset, indent=2), encoding='utf-8')
        if interrupted:
            assert any(s.get('__perf_b', {}).get('reconnecting') for s in samples), 'Reconnect state was not observed'
            assert samples[-1]['__perf_b']['active'] and samples[-1]['__perf_b']['bytes'] > 100000
        recording = retrieve_recording()
        if args.host_decode:
            subprocess.run([os.sys.executable, str(ROOT / 'scripts/validate-performance-media.py'), str(run)], check=True)
            media_validated = True
            return
        # Decode both the recorded file and the actual RTMP packets at the receiver.
        decoder = ROOT / 'out/libobs-arm64/android-native-tests/obs-android-media-probe'
        command('push', str(decoder), '/data/local/tmp/obs-android-media-probe')
        command('shell', 'chmod', '755', '/data/local/tmp/obs-android-media-probe')
        decoded = []
        files = [recording] + list((run / 'received').glob('*.flv'))
        for index, media in enumerate(files):
            if media.stat().st_size < 1000:
                raise RuntimeError('Empty receiver segment: ' + media.name)
            remote = '/data/local/tmp/obs-performance-decode'
            command('push', str(media), remote)
            portrait = media.name.startswith(('perf_d-', 'perf_e-'))
            width, height = (720, 1280) if portrait else (report['begin'].get('output_width', 1920), report['begin'].get('output_height', 1080))
            result = command('shell', '/data/local/tmp/obs-android-media-probe', remote, '--generic', str(width), str(height), '1', check=False)
            data = json.loads(result.stdout)
            data['file'] = media.name
            decoded.append(data)
            if result.returncode or not data.get('pass'):
                raise RuntimeError('Media decoding failed: ' + json.dumps(data))
            if args.mode in ('smoke', 'resize', 'vertical') and not args.interrupt_at and not args.usb_reconnect_at:
                if not data.get('audio_rms', 0) > 0.001:
                    raise RuntimeError('Decoded browser tone is silent: ' + media.name)
        expected_streams = {'perf_a', 'perf_b'}
        if args.mode == 'vertical':
            expected_streams.update(('perf_d', 'perf_e'))
        received_streams = {
            Path(item['file']).name.split('-', 1)[0]
            for item in decoded[1:]
        }
        missing_streams = expected_streams - received_streams
        if missing_streams:
            raise RuntimeError('No decoded RTMP media for: ' + ', '.join(sorted(missing_streams)))
        (run / 'decoded.json').write_text(json.dumps(decoded, indent=2), encoding='utf-8')
        # Keep startup peaks separate from the second half of each run.
        pss = [s['health'].get('process_pss_mb', 0) for s in samples]
        late_pss = [value for value in pss[len(pss)//2:] if value > 0]
        summary = {'pass': True, 'mode': args.mode, 'seconds': len(samples), 'network_interrupted': interrupted,
            'app_version': samples[-1]['health'].get('app_version'),
            'process_pss_peak_mb': max(pss) if max(pss) > 0 else None,
            'process_pss_second_half_median_mb': statistics.median(late_pss) if late_pss else None,
            'fps_min': min(s['fps'] for s in samples[2:]),
            'render_ms_max': max(s['render_ms'] for s in samples),
            'battery_temp_start': samples[0]['health']['temp_c'], 'battery_temp_end': samples[-1]['health']['temp_c'],
            'thermal_max': max(s['health']['thermal'] for s in samples),
            'native_heap_start_mb': samples[0]['health']['native_heap_mb'], 'native_heap_end_mb': samples[-1]['health']['native_heap_mb'],
            'decoded_files': len(decoded), 'wall_seconds': round(time.monotonic() - started, 1)}
        (run / 'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf-8')
        media_validated = True
        print('LOCAL_PERFORMANCE_PASS ' + json.dumps(summary), flush=True)
    finally:
        receiver.terminate()
        try:
            receiver.wait(timeout=5)
        except subprocess.TimeoutExpired:
            receiver.kill()
        receiver_log.close()
        receiver_error.close()
        command('reverse', '--remove', 'tcp:1935', check=False)
        command('reverse', '--remove', 'tcp:18081', check=False)
        if telemetry:
            telemetry.finish(args.seconds, media_validated)


if __name__ == '__main__':
    main()
