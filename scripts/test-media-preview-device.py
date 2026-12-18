"""Check Android media presentation with synthetic charts in the isolated debug APK."""
import argparse
import base64
import json
import re
import socketserver
import struct
import subprocess
import threading
import time
from pathlib import Path

PACKAGE = "org.obsandroid.port.egmtest"
RECEIVER = PACKAGE + "/org.obsandroid.port.MediaPreviewReceiver"
PORT = "tcp:19863"
URL = "rtmp://127.0.0.1:19863/live/chart"
RTSP_PORT = "tcp:19864"


def rtsp_chart(folder):
    """Serve one repeating H.264 keyframe as interleaved RTP on loopback."""
    raw = subprocess.check_output(["ffmpeg", "-loglevel", "error", "-i", str(folder / "r0.mp4"),
                                   "-frames:v", "1", "-c", "copy", "-bsf:v", "h264_mp4toannexb",
                                   "-f", "h264", "pipe:1"])
    nals = [n for n in re.split(b"\x00\x00\x00?\x01", raw) if n and n[0] & 31 in (5, 7, 8)]
    params = ",".join(base64.b64encode(n).decode() for n in nals if n[0] & 31 in (7, 8))
    sdp = ("v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=chart\r\nc=IN IP4 127.0.0.1\r\nt=0 0\r\n"
           "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=control:trackID=0\r\n"
           f"a=fmtp:96 packetization-mode=1;sprop-parameter-sets={params}\r\n").encode()

    class Chart(socketserver.StreamRequestHandler):
        def handle(self):
            self.connection.settimeout(5)
            try:
                while line := self.rfile.readline(4096):
                    method = line.split(b" ", 1)[0]
                    headers = {}
                    while (line := self.rfile.readline(4096)) not in (b"\r\n", b""):
                        field, _, value = line.partition(b":")
                        headers[field.lower()] = value.strip()
                    response = b"RTSP/1.0 200 OK\r\nCSeq: " + headers.get(b"cseq", b"1") + b"\r\n"
                    body = b""
                    if method == b"OPTIONS":
                        response += b"Public: OPTIONS, DESCRIBE, SETUP, PLAY, TEARDOWN\r\n"
                    elif method == b"DESCRIBE":
                        response += b"Content-Type: application/sdp\r\n"
                        body = sdp
                    else:
                        response += b"Session: 123456\r\n"
                        if method == b"SETUP":
                            response += b"Transport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n"
                    self.wfile.write(response + f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
                    if method == b"PLAY":
                        seq = 0
                        for frame in range(450):
                            for n in nals:
                                marker = 128 if n[0] & 31 == 5 else 0
                                pkt = struct.pack("!BBHII", 128, 96 | marker, seq, frame * 3000, 42) + n
                                self.wfile.write(struct.pack("!BBH", 36, 0, len(pkt)) + pkt)
                                seq += 1
                            time.sleep(1 / 30)
                        return
            except (ConnectionError, TimeoutError):
                return

    server = socketserver.ThreadingTCPServer(("127.0.0.1", 19864), Chart)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def fixtures(folder):
    def ffmpeg(*args):
        subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", *args], check=True, cwd=folder)

    chart = ("color=red:s=320x180:r=30:d=6,drawbox=160:0:160:90:lime:t=fill,"
             "drawbox=0:90:160:90:blue:t=fill,drawbox=160:90:160:90:white:t=fill,"
             "drawbox=0:0:320:180:yellow:t=fill:enable='gte(t,2)'")
    ffmpeg("-f", "lavfi", "-i", chart, "-c:v", "libx264", "-pix_fmt", "yuv420p",
           "-g", "30", "-bf", "0", "r0.mp4")
    for angle in (90, 180, 270):
        ffmpeg("-display_rotation", str(angle), "-i", "r0.mp4", "-c", "copy", f"r{angle}.mp4")
    ffmpeg("-f", "lavfi", "-i", "color=red@0.5:s=320x180:r=30:d=3,format=yuva420p",
           "-c:v", "libvpx-vp9", "-auto-alt-ref", "0", "alpha.webm")


def validate(data, network, rtsp=False):
    checks = {}

    def colors(frame):
        # Tolerate range conversion in the hardware decoder, not mirrored corners.
        codes = {(1, 0, 0): "R", (0, 1, 0): "G", (0, 0, 1): "B",
                 (1, 1, 1): "W", (1, 1, 0): "Y"}
        return "".join(codes.get(tuple(v > 128 for v in p[:3]), "?") if p[3] > 220 else "?"
                       for p in frame)

    for name, expected in (("r0", "RGBW"), ("r90", "GWRB"), ("r180", "WBGR"),
                           ("r270", "BRWG"), ("async90", "GWRB"), ("restart90", "GWRB")):
        row = data.get(name, {})
        checks[name + "_size"] = row.get("size") == ([320, 180] if name in ("r0", "r180") else [180, 320])
        checks[name + "_silent_preview"] = row.get("showing") and not row.get("active")
        for key in ("frame", "live", "after_stop"):
            checks[name + "_" + key] = colors(row.get(key, [])) == expected
        if name not in ("r0", "r180"):
            checks[name + "_portrait_scene"] = colors(row.get("portrait_scene", [])) == expected
        checks[name + "_playing"] = row.get("playing")
        checks[name + "_hidden"] = row.get("hidden") and (name == "restart90" or row.get("hidden_width") == 0)
    checks["background_replace"] = colors(data.get("restart90", {}).get("background_replace", [])) == "WBGR"
    checks["cached_rotation"] = colors(data.get("cached90", {}).get("portrait_scene", [])) == "GWRB"
    row = data.get("r0", {})
    for key in ("paused_seek", "resumed"):
        checks[key] = colors(row.get(key, [])) == "YYYY"
    gray = row.get("color_filter_v2", {}).get("frame", [])
    checks["color"] = len(gray) == 4 and all(max(p[:3]) - min(p[:3]) < 12 and p[3] > 220 for p in gray) and gray[3][0] > 180
    keyed = row.get("chroma_key_filter_v2", {}).get("frame", [])
    checks["chroma"] = len(keyed) == 4 and keyed[1][3] < 32 and keyed[0][3] > 200
    crop = row.get("crop_filter", {})
    checks["crop"] = crop.get("width") == 288 and colors(crop.get("frame", [])) == "RGBW"
    alpha = data.get("alpha", {}).get("frame", [])
    checks["stinger_alpha"] = len(alpha) == 4 and all(110 <= p[3] <= 145 and p[0] > 85 for p in alpha)
    if network:
        checks["rtmp"] = colors(data.get("rtmp", {}).get("frame", [])) in ("RGBW", "YYYY")
    if rtsp:
        checks["rtsp"] = colors(data.get("rtsp", {}).get("frame", [])) == "RGBW"
    return checks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--rtmp", action="store_true")
    parser.add_argument("--rtsp", action="store_true")
    args = parser.parse_args()
    folder = args.out.resolve()
    folder.mkdir(exist_ok=False, parents=True)
    fixtures(folder)

    def adb(*cmd, **kw):
        return subprocess.run(["adb", "-s", args.serial, *cmd], timeout=15,
                              stdout=subprocess.PIPE, check=True, **kw).stdout

    def private(cmd, **kw):
        return adb("exec-out", f"run-as {PACKAGE} sh -c '{cmd}'", **kw)

    if PACKAGE.encode() not in adb("shell", "pm", "path", PACKAGE):
        raise SystemExit("Install the regression APK first")
    if (args.rtsp or args.rtmp) and b"Idle=true" in adb("shell", "am", "get-inactive", PACKAGE):
        raise SystemExit("Android app standby blocks loopback. Open the isolated test app once and retry.")
    private("mkdir -p files/media-probe")
    for f in folder.iterdir():
        if f.suffix in (".mp4", ".webm"):
            adb("exec-in", f"run-as {PACKAGE} sh -c 'cat > files/media-probe/{f.name}'", input=f.read_bytes())
    private("touch files/media-probe/rtmp.enabled" if args.rtmp else "rm -f files/media-probe/rtmp.enabled")
    private("touch files/media-probe/rtsp.enabled" if args.rtsp else "rm -f files/media-probe/rtsp.enabled")
    private("rm -f files/media-probe/result.json")
    proc = None
    server = None
    reverse = []
    try:
        if args.rtsp:
            server = rtsp_chart(folder)
            adb("reverse", "--no-rebind", RTSP_PORT, RTSP_PORT)
            reverse.append(RTSP_PORT)
        if args.rtmp:
            with (folder / "rtmp-sender.log").open("wb") as log:
                proc = subprocess.Popen(["ffmpeg", "-nostdin", "-loglevel", "error", "-re",
                                         "-stream_loop", "-1", "-i", str(folder / "r0.mp4"),
                                         "-c", "copy", "-listen", "1", "-f", "flv", URL], stderr=log)
            time.sleep(0.5)
            if proc.poll() is not None:
                raise SystemExit("Local RTMP listener failed")
            adb("reverse", "--no-rebind", PORT, PORT)
            reverse.append(PORT)
        adb("shell", "am", "broadcast", "--include-stopped-packages", "--async", "-n", RECEIVER)
        for _ in range(55):
            time.sleep(1)
            raw = private("cat files/media-probe/result.json 2>/dev/null || true")
            if raw.strip():
                data = json.loads(raw)
                checks = validate(data, args.rtmp, args.rtsp)
                (folder / "result.json").write_text(json.dumps({"samples": data, "checks": checks}, indent=2))
                failed = [k for k, ok in checks.items() if not ok]
                print(f"{len(checks)-len(failed)}/{len(checks)} passed", failed, data.get("error", ""))
                return int(bool(failed))
        raise SystemExit("Timed out waiting for isolated media probe")
    finally:
        if proc is not None and proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
        if server:
            server.shutdown()
            server.server_close()
        for port in reverse:
            try:
                adb("reverse", "--remove", port)
            except subprocess.SubprocessError as exc:
                print(f"Check adb reverse --list after reconnecting ({port}): {exc}")


if __name__ == "__main__":
    raise SystemExit(main())
