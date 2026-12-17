# SPDX-License-Identifier: GPL-2.0-or-later
"""Check the moving marker in the 720p30 smoke fixture, independently of encoder FPS."""
import argparse
import json
from pathlib import Path
import re
import subprocess


def measure(video, seconds):
    # performance-browser.html places a lime square at 90% width over blue.
    # Decode the actual RTMP payload. Ignore subpixel jitter at compressed edges.
    command = ['ffmpeg', '-hide_banner', '-nostats', '-xerror', '-i', str(video),
               '-t', str(seconds), '-vf', 'crop=200:720:1080:0,extractplanes=y,bbox=min_val=108',
               '-an', '-f', 'null', '-']
    frames = visible = changes = 0
    previous = None
    with subprocess.Popen(command, stderr=subprocess.PIPE, stdout=subprocess.DEVNULL) as process:
        for line in process.stderr:
            if b'Parsed_bbox' not in line:
                continue
            pts = re.search(rb'\bpts_time:([0-9.]+)', line)
            if not pts or float(pts[1]) >= seconds:
                continue
            marker = re.search(rb'\by1:(\d+)', line)
            y = int(marker[1]) if marker else None
            frames += 1
            visible += y is not None
            if previous is not None and y is not None and abs(previous - y) > 3:
                changes += 1
            previous = y
        if process.wait():
            raise RuntimeError('FFmpeg could not decode the marker region')
    expected = 30 * seconds
    covered = frames >= 0.99 * expected
    return dict(seconds=seconds, frames=frames, expected_frames=expected, covered=covered,
                visible=visible, changes=changes,
                changes_per_second=round(changes / seconds, 3),
                smooth_30fps=covered and visible == frames and changes >= 0.99 * (expected - 1))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path, help='smoke run folder from test-performance-device.py')
    parser.add_argument('--seconds', type=int, default=90)
    args = parser.parse_args()
    videos = list((args.run / 'received').glob('perf_b-*.flv'))
    if not args.run.name.startswith('smoke-') or len(videos) != 1 or not 1 <= args.seconds <= 3600:
        parser.error('Expected one uninterrupted smoke stream and 1 to 3600 seconds')
    result = measure(videos[0], args.seconds)
    print(json.dumps(result))
    (args.run / 'browser-motion.json').write_text(json.dumps(result, indent=2), encoding='utf-8')
    raise SystemExit(0 if result['smooth_30fps'] else 1)
