# SPDX-License-Identifier: GPL-2.0-or-later
"""Read-only Android OBS CPU and global Adreno counters, without changing affinity."""
import argparse
import json
import statistics
import subprocess
import time


def stat_fields(line):
    # Thread names may contain spaces and parentheses.
    return line.rsplit(")", 1)[1].split()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--seconds", type=int, default=20)
    parser.add_argument("--isolated", action="store_true")
    args = parser.parse_args()
    if not 2 <= args.seconds <= 3600:
        parser.error("Use 2 to 3600 seconds")

    def shell(command):
        return subprocess.check_output(["adb", "-s", args.serial, "shell", command], text=True).strip()

    package = "org.obsandroid.port" + (".egmtest" if args.isolated else "")
    pid = shell("pidof " + package)
    if not pid.isdigit():
        raise RuntimeError("Expected one running OBS main process")
    hz = int(shell("getconf CLK_TCK"))
    base = "/proc/" + pid
    command = (f"cat {base}/stat; grep Cpus_allowed_list {base}/status; "
               "cat /sys/class/kgsl/kgsl-3d0/gpubusy 2>/dev/null || echo unavailable; "
               f"cat {base}/task/*/stat 2>/dev/null; true")
    previous = {}
    cores = set()
    allowed = set()
    gpu = []
    start = time.monotonic()
    for i in range(args.seconds + 1):
        time.sleep(max(0, start + i - time.monotonic()))
        rows = shell(command).splitlines()
        if len(rows) < 3 or not rows[0].startswith(pid + " "):
            raise RuntimeError("OBS exited during sampling")
        process = stat_fields(rows[0])
        ticks = int(process[11]) + int(process[12])
        if i == 0:
            first_ticks, first_time = ticks, time.monotonic()
        allowed.add(rows[1].split()[-1])
        if i and rows[2] != "unavailable":
            busy, total = map(int, rows[2].split())
            if total:
                gpu.append(100 * busy / total)
        current = {}
        for line in rows[3:]:
            if ")" not in line:
                continue
            fields = stat_fields(line)
            if len(fields) < 37:
                continue
            key = (line.split()[0], fields[19])
            current[key] = int(fields[11]) + int(fields[12])
            # PSR identifies the last CPU, not the entire execution history.
            if key in previous and current[key] > previous[key]:
                cores.add(int(fields[36]))
        previous = current
    print(json.dumps(dict(package=package, pid=int(pid), allowed=sorted(allowed),
                          observed_last_cpus=sorted(cores),
                          cpu_percent_of_one_core=round(100 * (ticks - first_ticks) /
                                                       (hz * (time.monotonic() - first_time)), 2),
                          gpu_percent_device=round(statistics.mean(gpu), 2) if gpu else None)))


if __name__ == "__main__":
    main()
