"""Run the two standalone ARM64 comparisons with the local Rust toolchain."""
from pathlib import Path
import csv, os, statistics, subprocess as sp, uuid

here = Path(__file__).resolve().parent
out = here.parents[1]/'out/rust-ab'
out.mkdir(exist_ok=True,parents=True)
sdk = Path(os.getenv('ANDROID_SDK_ROOT') or Path(os.environ['LOCALAPPDATA'])/'Android/Sdk')
clang = sdk/'ndk/29.0.14206865/toolchains/llvm/prebuilt/windows-x86_64/bin/clang++.exe'
rustc = out/'tool/bin/rustc.exe'
def run(*args):
    sp.run(args,cwd=out,check=True)

run(rustc if rustc.exists() else 'rustc','--target=aarch64-linux-android','--crate-type=lib',
    '--emit=obj','-Cpanic=abort','-Copt-level=3',here/'buffers.rs','-o','buffers.o')
run(clang,'--target=aarch64-linux-android28','-std=c++17','-O3','-static-libstdc++',
    here/'bench.cpp','buffers.o','-o','buffers')
remote = '/data/local/tmp/obs-buffers-'+uuid.uuid4().hex
run('adb','push','buffers',remote)
try:
    run('adb','shell','chmod','700',remote)
    raw = sp.check_output(['adb','shell','taskset','04',remote],text=True)
finally:
    run('adb','shell','rm','-f',remote)
rows = list(csv.DictReader(raw.splitlines()))
assert len(rows)==240
(out/'buffers.csv').write_text(raw,encoding='utf8')
for key in sorted({(r['component'],r['size']) for r in rows}):
    group = [r for r in rows if (r['component'], r['size'])==key]
    assert len(group)==60
    c,rs = [[float(r[k]) for r in group] for k in ('cpp_ns','rust_ns')]
    print(*key, 'C++ ns', statistics.median(c), 'Rust ns', statistics.median(rs),
          'ratio', round(statistics.median(a/b for a,b in zip(rs,c)),3))
