"""Verify the actual ARM64 media functions linked into both APKs."""
import json
import random
import struct
from check import Engine, OUT, STOP, END
from unicorn import UC_HOOK_CODE, UC_PROT_READ, UC_PROT_WRITE
from unicorn.arm64_const import (UC_ARM64_REG_X0, UC_ARM64_REG_S0, UC_ARM64_REG_SP,
                                 UC_ARM64_REG_PC, UC_ARM64_REG_LR)

L, R, V, D = [END + i * 0x20000 for i in range(4)]
RING = D - 65536
names = {"read": "_Z20android_monitor_readPKfPfjjf", "write": "android_monitor_write",
         "peak": "android_mix_peak", "mono": "android_mix_mono", "rgba": "android_camera_rgba"}


def floats(xs):
    return struct.pack(f"<{len(xs)}f", *xs)


def bits(x):
    return int.from_bytes(floats([x]), "little")


class Media(Engine):
    def __init__(self, rust):
        super().__init__(OUT / ("rust.apk" if rust else "cpp.apk"), rust)
        assert not self.symbols.get_symbol_by_name("obs_rust_mono")
        self.pending = set(names) - {"mono"} if rust else set()
        for end in (R, V, D):
            self.cpu.mem_map(end-65536, 65536, UC_PROT_READ | (UC_PROT_WRITE if end == D else 0))
        self.counts = {}

    def addr(self, name):
        return self.symbols.get_symbol_by_name(name)[0]["st_value"]

    def call(self, name, *args, gain=1., count=False):
        u = self.cpu
        for i, x in enumerate(args):
            u.reg_write(UC_ARM64_REG_X0+i, x)
        u.reg_write(UC_ARM64_REG_S0, bits(gain))
        u.reg_write(UC_ARM64_REG_SP, STOP)
        u.reg_write(UC_ARM64_REG_LR, STOP)
        pc = self.addr(names[name])
        if name in self.pending:
            target = self.addr("obs_rust_" + name)
            u.emu_start(pc, target, count=128)
            assert u.reg_read(UC_ARM64_REG_PC) == target
            self.pending.remove(name)
            pc = target
        if count:
            self.counts[name] = 0

            def tick(*_):
                self.counts[name] += 1
            hook = u.hook_add(UC_HOOK_CODE, tick)
            u.ctl_flush_tb()
        u.emu_start(pc, STOP, count=1000000)
        if count:
            u.hook_del(hook)
            u.ctl_flush_tb()
            assert self.counts[name] > 0
        assert u.reg_read(UC_ARM64_REG_PC) == STOP
        return u.reg_read(UC_ARM64_REG_S0)


engines = [Media(False), Media(True)]
rng = random.Random(42)
audio = camera = 0
for n in [*range(34), 127, 192, 441, 480, 960, 1024, 8191, 8192]:
    a, b = [[rng.randint(-2048, 2048)/1024 for _ in range(n)] for _ in range(2)]
    for start in (0, 8191, 8190, 0xfffffffd):
        right = a if start == 8190 else b
        lr = [x for pair in zip(a, right) for x in pair]
        ring = bytearray(b'\xa5'*65536)
        for i in range(n):
            struct.pack_into("<ff", ring, ((start+i)%8192)*8, a[i], right[i])
        trace = n == 1024 and start == 0
        for e in engines:
            u = e.cpu
            l, r = L-n*4, R-n*4
            if n:
                u.mem_write(l, floats(a))
                u.mem_write(r, floats(right))
            if right is a:
                r = l
            u.mem_write(RING, b'\xa5'*65536)
            e.call("write", RING, l, r, start, n, count=trace)
            assert u.mem_read(RING,65536) == ring
            e.call("mono", D-n*4, l, r, n, count=trace)
            assert u.mem_read(D-n*4,n*4) == floats([(x+y)*.5 for x,y in zip(a,right)])
            if n:
                u.mem_write(V-8*n, floats(lr))
            assert e.call("peak", V-8*n, n, count=trace) == bits(max(map(abs,lr),default=0))
            u.mem_write(L-65536, bytes(ring))
            for g in (0., .75, 1., 2.):
                e.call("read", L-65536, D-8*n, start, n, gain=g, count=trace and g == .75)
                assert u.mem_read(D-8*n,8*n) == floats([min(1.,max(-1.,x*g)) for x in lr])
        audio += 7
for e in engines:
    e.cpu.mem_write(L-24, floats([float("nan"), -.75, .25, .5, float("nan"), -.25]))
    assert e.call("peak", L-24, 3) == bits(.75)
audio += 1
print("Audio", audio)
for width in [*range(2,34,2), 638, 720, 1080, 1920, 4096]:
    for us, vs in [(1,1),(2,2),(3,1),(1,4)]:
        for flags in range(4):
            planes = [rng.randbytes(n) for n in (width, (width//2-1)*us+1, (width//2-1)*vs+1)]
            rows = []
            for e in engines:
                for end, data in zip((L,R,V),planes):
                    e.cpu.mem_write(end-len(data),data)
                dst = D-4*width
                e.call("rgba", dst, L-width, R-len(planes[1]), V-len(planes[2]), width, us, vs,
                       flags, count=(width,us,vs,flags)==(1920,2,2,2))
                rows.append(e.cpu.mem_read(dst,4*width))
            assert rows[0] == rows[1], (width, us, vs, flags, [(i,x,y) for i,(x,y) in
                                                   enumerate(zip(*rows)) if x!=y][:5])
            assert rows[0][3::4] == b'\xff'*width
            camera += 1
assert not engines[1].pending
for e in engines:
    for rms in (False, True):
        key = "pcm_rms" if rms else "pcm_peak"
        data = struct.pack("<h", -32768)*1024
        e.run(data, rms)
        e.counts[key] = 0

        def tick(*_):
            e.counts[key] += 1

        hook = e.cpu.hook_add(UC_HOOK_CODE, tick)
        e.cpu.ctl_flush_tb()
        assert e.run(data, rms) == (32768, 1024 if rms else 0)
        e.cpu.hook_del(hook)
        e.cpu.ctl_flush_tb()
        assert e.counts[key] > 0
report = dict(audio=audio, camera=camera, instructions_cpp=engines[0].counts,
              instructions_rust=engines[1].counts, hardware_benchmark=False)
print(report)
(OUT/"media.json").write_text(json.dumps(report, indent=2))
