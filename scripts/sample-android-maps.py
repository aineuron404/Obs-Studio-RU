# SPDX-License-Identifier: GPL-2.0-or-later
"""Sample private dirty Android process mappings during a local test."""
import argparse
from collections import Counter
import re
import subprocess
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--package", default="org.obsandroid.port.egmtest")
    parser.add_argument("--seconds", type=int, default=30)
    parser.add_argument("--interval", type=int, default=10)
    args = parser.parse_args()
    if args.package not in ("org.obsandroid.port", "org.obsandroid.port.egmtest"):
        parser.error("--package must be an OBS package")
    adb = ["adb", "-s", args.serial]

    def shell(command):
        return subprocess.check_output(adb + ["shell", command], text=True).strip()

    end = time.monotonic() + args.seconds
    while True:
        pid = shell("pidof " + args.package)
        if not pid.isdigit():
            raise RuntimeError("OBS is not running")
        text = shell("run-as " + args.package + " cat /proc/" + pid + "/smaps")
        groups, current = Counter(), "other"
        for line in text.splitlines():
            if re.match(r"^[0-9a-f]+-", line):
                fields = line.split(maxsplit=5)
                current = fields[5] if len(fields) > 5 else "anonymous"
                if current.endswith(" (deleted)"):
                    current = current[:-10]
                if current.startswith("[anon:"):
                    current = current.strip("[]")
                elif current.startswith("/"):
                    current = current.rsplit("/", 1)[-1]
            elif line.startswith("Private_Dirty:"):
                groups[current] += int(line.split()[1])
        print("PID", pid, "PRIVATE_DIRTY_KIB", dict(groups.most_common(14)), flush=True)
        if time.monotonic() >= end:
            break
        time.sleep(args.interval)


if __name__ == "__main__":
    main()
