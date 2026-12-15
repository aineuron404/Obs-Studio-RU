"""Compare OBS Android transparency loops on one ARM64 Android core."""
from pathlib import Path
import csv, os, subprocess as sp, statistics as st, uuid, sys
neon = '--neon' in sys.argv
simd = '--rust-neon' in sys.argv
assert not (simd and neon)
prefix = 'rust-neon-' if simd else ('neon-' if neon else '')

here = Path(__file__).resolve().parent
root = here.parents[1]
out = root / 'out/rust-ab'
out.mkdir(parents=True, exist_ok=True)
sdk = Path(os.getenv('ANDROID_SDK_ROOT') or Path(os.environ['LOCALAPPDATA']) / 'Android/Sdk')
clang = sdk / 'ndk/29.0.14206865/toolchains/llvm/prebuilt/windows-x86_64/bin/clang++.exe'
rustc = out / 'tool/bin/rustc.exe'
src = sp.check_output(['git','show','763145e:android/app/src/main/cpp/android-rgba-frame.cpp'],cwd=root,text=True)
body = src.split('if (paired) info.height /= 2;', 1)[1].split('\n    }\n    const bool premultiplied', 1)[0]
(out/'baseline.inc').write_text('''__attribute__((noinline)) void cpp_alpha(uint8_t *pixels, uint32_t w, uint32_t h, uint32_t stride, bool paired) {
    struct { uint32_t width, height, stride; } info{w,h,stride};
''' + body + '\n}\n', encoding='utf8')

def run(*args):
    sp.run(args, cwd=out, check=True)

run(rustc if rustc.exists() else 'rustc', '--target=aarch64-linux-android', '--crate-type=lib',
    '--emit=obj', '-Cpanic=abort', '-Copt-level=3', *(['--cfg','simd'] if simd else []),
    here/'alpha.rs', '-o', 'alpha.o')
run(clang, '--target=aarch64-linux-android28', '-std=c++17', '-O3', '-static-libstdc++',
    '-I.', here/'bench.cpp', *(['-DTEST_NEON'] if neon else ['alpha.o']), '-o', 'bench')
remote = '/data/local/tmp/obs-alpha-' + uuid.uuid4().hex
run('adb', 'push', 'bench', remote)
try:
    run('adb', 'shell', 'chmod', '700', remote)
    raw = sp.check_output(['adb', 'shell', 'taskset', '04', remote], text=True)
finally:
    run('adb', 'shell', 'rm', '-f', remote)
if neon:
    raw = raw.replace('rust_ns', 'neon_ns')
rows = list(csv.DictReader(raw.splitlines()))
assert len(rows) == 240
(out/(prefix+'samples.csv')).write_text(raw, encoding='utf8')
summary = ['width,height,paired,cpp_us,rust_us,median_paired_time_ratio,rust_wins']
for key in sorted({(int(r['width']), int(r['height']), int(r['paired'])) for r in rows}):
    group = [r for r in rows if tuple(map(int, (r['width'], r['height'], r['paired']))) == key]
    assert len(group) == 40
    c, rs = [[int(r[k])/1000 for r in group] for k in ('cpp_ns','neon_ns' if neon else 'rust_ns')]
    ratios = [a/b for a,b in zip(rs,c)]
    summary.append('%d,%d,%d,%.2f,%.2f,%.3f,%d' % (*key, st.median(c), st.median(rs),
                                                     st.median(ratios), sum(x < 1 for x in ratios)))
if neon:
    summary[0] = summary[0].replace('rust_', 'neon_')
print(*summary, sep='\n')
(out/(prefix+'summary.csv')).write_text('\n'.join(summary)+'\n', encoding='utf8')
