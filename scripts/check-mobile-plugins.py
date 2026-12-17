# SPDX-License-Identifier: GPL-2.0-or-later
"""Exercise the installed regression APK with local audio. Run after building with -WithMobilePlugins."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / 'out/mobile-plugins'
PKG = 'org.obsandroid.port.egmtest'
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--serial', required=True)
parser.add_argument('--sdk-root', default=os.environ.get('ANDROID_SDK_ROOT',str(Path(os.environ['LOCALAPPDATA'])/'Android/Sdk')))
args = parser.parse_args()
adb = [str(Path(args.sdk_root)/'platform-tools/adb.exe'),'-s',args.serial]

def shell(*cmd, payload=None, check=True):
    return subprocess.run(adb+['shell','-T',*cmd], input=payload, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, check=check, timeout=25).stdout.decode(errors='replace')

def read_report():
    try:
        return json.loads(shell('run-as',PKG,'cat','files/mobile-plugins.json',check=False))
    except ValueError:
        return {}

before=read_report().get('run_id')
audio = subprocess.check_output(['ffmpeg','-loglevel','error','-ss','4.1','-i',
    str(WORK/'whisper/samples/jfk.wav'),'-t','3','-ar','48000','-ac','1','-f','f32le','-'])
if len(audio)!=576000:
    raise RuntimeError('Expected three seconds of mono 48k PCM')
shell('am','start','-W','-n',PKG+'/org.obsandroid.port.LauncherActivity')
time.sleep(7)
if PKG+'/org.obsandroid.port.FlutterStudioActivity' not in shell('dumpsys window | grep mCurrentFocus'):
    raise RuntimeError('Open the unlocked Flutter regression studio')
shell("run-as "+PKG+" sh -c 'base64 -d > files/voice-test.pcm'",payload=base64.b64encode(audio))
try:
    if not shell('run-as',PKG,'sha256sum','files/voice-test.pcm').startswith(hashlib.sha256(audio).hexdigest()):
        raise RuntimeError('Incomplete PCM transfer over ADB')
    shell('am','start','-W','-n',PKG+'/org.obsandroid.port.PerformanceProbeActivity','--es','mode','mobile_plugins')
    for _ in range(40):
        time.sleep(1)
        report=read_report()
        if report.get('run_id') and report['run_id']!=before:
            (WORK/'device-report.json').write_text(json.dumps(report, indent=2),encoding='utf-8')
            print(json.dumps(report),flush=True)
            raise SystemExit(0 if report.get('ok') else 1)
    raise RuntimeError('No fresh plugin test report')
finally:
    shell('run-as',PKG,'rm','-f','files/voice-test.pcm',check=False)
