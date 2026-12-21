#!/usr/bin/env bash
# Link PlayStation Visual Lab to your local Plex Media Server(s) via Plex's official
# 4-character PIN flow (https://plex.tv/link) — zero manual XML token hunting required!
#
# Usage:
#   ./tools/link-plex.sh [SONY_BRAVIA_IP]
# Example:
#   ./tools/link-plex.sh 192.168.1.17
set -euo pipefail

TV_IP="${1:-}"
CONF_DIR="${HOME}/.config/psvl"
PLEX_CONF="${CONF_DIR}/plex.txt"
mkdir -p "${CONF_DIR}"

python3 - "${TV_IP}" "${PLEX_CONF}" <<'PY'
import json, os, socket, subprocess, sys, time, urllib.request, uuid

tv_ip = sys.argv[1].strip()
conf_path = sys.argv[2]
client_id = f"psvl-{uuid.getnode():x}"
headers = {
    "Accept": "application/json",
    "X-Plex-Product": "PlayStation Visual Lab",
    "X-Plex-Version": "1.2.0",
    "X-Plex-Client-Identifier": client_id,
}

# 1. Discover LAN Plex servers via GDM (UDP :32414)
servers = []
try:
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    s.settimeout(1.2)
    s.sendto(b"M-SEARCH * HTTP/1.1\r\n\r\n", ("239.0.0.250", 32414))
    s.sendto(b"M-SEARCH * HTTP/1.1\r\n\r\n", ("255.255.255.255", 32414))
    seen = set()
    while True:
        data, addr = s.recvfrom(4096)
        ip = addr[0]
        port = 32400
        name = ip
        for line in data.decode("utf-8", "ignore").splitlines():
            if ":" in line:
                k, v = line.split(":", 1)
                if k.strip().lower() == "port" and v.strip().isdigit():
                    port = int(v.strip())
                elif k.strip().lower() == "name" and v.strip():
                    name = v.strip()
        if (ip, port) not in seen:
            seen.add((ip, port))
            servers.append((ip, port, name))
except Exception:
    pass

if servers:
    print("==> Discovered LAN Plex server(s):")
    for ip, port, name in servers:
        print(f"    - {name} ({ip}:{port})")

# 2. Request an official Plex 4-character link PIN (strong=false -> 4-char plex.tv/link code)
req = urllib.request.Request("https://plex.tv/api/v2/pins?strong=false", data=b"", headers=headers, method="POST")
with urllib.request.urlopen(req, timeout=10) as r:
    pin = json.loads(r.read().decode("utf-8"))

pin_id = pin["id"]
code = pin["code"]
print()
print("==========================================================")
print("  Open https://plex.tv/link on your phone or browser")
print(f"  and enter this 4-character code:   {code}")
print("==========================================================")
print("Waiting for authorisation (up to 5 minutes)...")

token = None
deadline = time.time() + 300
while time.time() < deadline:
    time.sleep(2)
    poll_req = urllib.request.Request(f"https://plex.tv/api/v2/pins/{pin_id}?code={code}", headers=headers)
    with urllib.request.urlopen(poll_req, timeout=10) as r:
        res = json.loads(r.read().decode("utf-8"))
    if res.get("authToken"):
        token = res["authToken"]
        break

if not token:
    print("Timed out waiting for Plex authorisation.", file=sys.stderr)
    sys.exit(1)

servers_csv = ",".join(f"{ip}:{port}" for ip, port, _ in servers)
with open(conf_path, "w", encoding="utf-8") as f:
    f.write(f"plex_token={token}\nplex_servers={servers_csv}\n")
os.chmod(conf_path, 0o600)
print(f"==> Plex linked! Token saved privately to {conf_path}")

# Verify live /status/sessions against discovered LAN servers
for ip, port, name in servers:
    try:
        vreq = urllib.request.Request(f"http://{ip}:{port}/status/sessions?X-Plex-Token={token}")
        with urllib.request.urlopen(vreq, timeout=3) as r:
            print(f"    Verified LAN access to {name} ({ip}:{port}) -> HTTP {r.status}")
    except Exception as e:
        print(f"    Note: {name} ({ip}:{port}) returned {e}")

if tv_ip:
    target = tv_ip if ":" in tv_ip else f"{tv_ip}:5555"
    print(f"==> Pushing Plex LAN Hook config to Sony Bravia ({target})...")
    subprocess.run(["adb", "connect", target], check=False)
    subprocess.run(
        [
            "adb", "-s", target, "shell", "am", "start",
            "-n", "com.lukabratzee.psvl/.PsvlTvActivity",
            "--es", "plex_token", token,
            "--es", "plex_servers", servers_csv,
        ],
        check=True,
    )
    print("==> Done! Play Plex music on ANY device (Apple TV, iPhone/Plexamp, Mac) to see it live on your Bravia!")
PY
