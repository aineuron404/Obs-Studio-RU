"""Run the actual ARM64 PCM16 levels entry point from both Android APKs."""
import io
import os
import json
import random
import struct
import sys
import zipfile
from pathlib import Path

OUT = Path(__file__).resolve().parents[2] / "out/rust-ab"
sys.path.insert(0, str(OUT / "emu"))
OUT = Path(os.environ.get("OBS_AB_DIR", str(OUT)))
from elftools.elf.elffile import ELFFile
from unicorn import Uc, UC_ARCH_ARM64, UC_MODE_ARM, UC_PROT_READ, UC_PROT_WRITE
from unicorn.arm64_const import (UC_ARM64_REG_X0, UC_ARM64_REG_X1, UC_ARM64_REG_X2,
                                 UC_ARM64_REG_LR, UC_ARM64_REG_PC, UC_ARM64_REG_SP)

LIB = "lib/arm64-v8a/libobs-android-jni.so"
END = 0x30000000
STOP = 0x40000000


class Engine:
    def __init__(self, path, rust):
        with zipfile.ZipFile(path) as apk:
            binary = apk.read(LIB)
        elf = ELFFile(io.BytesIO(binary))
        assert elf["e_machine"] == "EM_AARCH64"
        symbols = elf.get_section_by_name(".dynsym")
        self.entry = symbols.get_symbol_by_name("_Z20android_audio_levelsPKsib")[0]["st_value"]
        target = symbols.get_symbol_by_name("obs_rust_levels")
        assert bool(target) == rust, "wrong build variant"
        self.target = target[0]["st_value"] if rust else None
        self.entered_rust = False
        self.size = len(binary)
        self.symbols = symbols
        u = self.cpu = Uc(UC_ARCH_ARM64, UC_MODE_ARM)
        segments = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD"]
        length = max(s["p_vaddr"] + s["p_memsz"] for s in segments)
        u.mem_map(0, (length + 4095) & ~4095)
        for seg in segments:
            u.mem_write(seg["p_vaddr"], seg.data())
        # Resolve internal calls routed through the PLT by the Android linker.
        for rel in elf.get_section_by_name(".rela.plt").iter_relocations():
            sym = symbols.get_symbol(rel["r_info_sym"])
            if sym.name.startswith("obs_rust_") and sym["st_value"]:
                u.mem_write(rel["r_offset"], struct.pack("<Q", sym["st_value"]))
        u.mem_map(END-65536, 65536, UC_PROT_READ)
        u.mem_map(STOP-65536, 65536, UC_PROT_READ | UC_PROT_WRITE)
        u.mem_map(STOP, 4096)

    def run(self, data, rms):
        u = self.cpu
        # A single over-read crosses into an unmapped page.
        start = END - len(data)
        if data:
            u.mem_write(start, data)
        for reg, val in ((UC_ARM64_REG_X0,start), (UC_ARM64_REG_X1,len(data)//2),
                         (UC_ARM64_REG_X2,int(rms)), (UC_ARM64_REG_SP,STOP),
                         (UC_ARM64_REG_LR,STOP)):
            u.reg_write(reg, val)
        entry = self.entry
        if self.target and not self.entered_rust:
            u.emu_start(entry, self.target, count=128)
            assert u.reg_read(UC_ARM64_REG_PC) == self.target, "Rust implementation was not reached"
            self.entered_rust = True
            entry = self.target
        u.emu_start(entry, STOP, count=500000)
        assert u.reg_read(UC_ARM64_REG_PC) == STOP
        return (u.reg_read(UC_ARM64_REG_X0) & 0xffffffff,
                struct.unpack("<d", struct.pack("<Q", u.reg_read(UC_ARM64_REG_X1)))[0])


if __name__ == "__main__":
    engines = [Engine(OUT / "cpp.apk", False), Engine(OUT / "rust.apk", True)]
    rng = random.Random(48_000)
    cases = 0
    for n in [*range(65), 127, 192, 240, 441, 480, 960, 1024, 2047, 2048, 4096, 8192]:
        for samples in ([0]*n, [-32768]*n, [32767]*n, [i%7-3 for i in range(n)],
                        [rng.randrange(-32768,32768) for _ in range(n)]):
            data = struct.pack("<%dh" % n, *samples)
            for rms in (False, True):
                expected = (max(map(abs, samples), default=0),
                            sum(x*x for x in samples) / 2**30 if rms else 0.0)
                actual = [engine.run(data, rms) for engine in engines]
                assert actual == [expected, expected], (n, rms, actual, expected)
                cases += 1
    report = dict(cases=cases, cpp_bytes=engines[0].size, rust_bytes=engines[1].size,
                  arm64_emulation=True, hardware_benchmark=False)
    print(report)
    (OUT/"levels.json").write_text(json.dumps(report, indent=2), encoding="utf8")
