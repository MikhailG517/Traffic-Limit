"""Submit the current revision, verify the result and close the build grant."""

import hashlib
import io
import json
import os
from pathlib import Path
import re
import tempfile
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
import zipfile

from pack import ROOT, git, pack

SITE = "https://lk.iotrus.ru"
API = SITE + "/api/home-relay/"
CHUNK = 524288


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


client = urllib.request.build_opener(NoRedirect())


def call(path, headers, body=None):
    chunk = isinstance(body, bytes)
    req = urllib.request.Request(
        API + path,
        headers={
            **headers,
            "Content-Type": "application/octet-stream" if chunk else "application/json",
        },
        method="PUT" if chunk else "GET" if body is None else "POST",
        data=body if chunk or body is None else json.dumps(body).encode(),
    )
    for attempt in range(4):
        try:
            with client.open(req, timeout=100) as response:
                raw = response.read()
                return raw if path.endswith("/result") else json.loads(raw or b"{}")
        except OSError as err:
            if req.method == "POST" or attempt == 3 or getattr(err, "code", 500) < 500:
                raise
            time.sleep(2**attempt)


def request_key(rev):
    headers = {}
    if os.getenv("GITHUB_ACTIONS") == "true":
        endpoint = os.environ["ACTIONS_ID_TOKEN_REQUEST_URL"]
        url = (
            endpoint
            + ("&" if "?" in endpoint else "?")
            + urllib.parse.urlencode({"audience": SITE})
        )
        with client.open(
            urllib.request.Request(
                url,
                headers={
                    "Authorization": "Bearer "
                    + os.environ["ACTIONS_ID_TOKEN_REQUEST_TOKEN"]
                },
            ),
            timeout=30,
        ) as reply:
            headers["X-GitHub-OIDC"] = json.load(reply)["value"]
    ticket = call(
        "request",
        headers,
        {
            "requester": "Traffic Limit",
            "ttl_seconds": 5400,
            "reason": f"MikhailG517/Traffic-Limit {rev[:12]}, Rust x64 + NSIS, запуск {os.getenv('GITHUB_RUN_ID','вручную')}",
        },
    )
    print(
        "Заявка", ticket["request_id"], SITE + "/admin/secrets?tab=requests", flush=True
    )
    while True:
        time.sleep(31)
        reply = call(
            "request/" + str(ticket["request_id"]),
            {"X-Request-Key": ticket["request_key"]},
        )
        if reply["status"] == "approved":
            return reply["key"]
        if reply["status"] != "pending":
            raise SystemExit(reply["status"])


def digest(data):
    return hashlib.sha256(data).hexdigest()


def validate(raw, archive, version):
    name = f"TrafficLimit-Setup-{version}.exe"
    with zipfile.ZipFile(io.BytesIO(raw)) as z, zipfile.ZipFile(
        io.BytesIO(archive)
    ) as src:
        if z.read("out/revision.txt") != src.read("revision.txt"):
            raise ValueError("Unexpected commit")
        exe = z.read("out/" + name)
        if not exe.startswith(b"MZ") or z.read(
            "out/installer.sha256"
        ).decode().split() != [digest(exe), name]:
            raise ValueError("Invalid installer")
        if b"test result: ok." not in z.read("out/tests.log"):
            raise ValueError("Tests failed")
    return name, exe


def submit(archive, headers, version):
    state = call("status", headers)
    if not state["online"] or not state["metrics"]["ready"]:
        raise SystemExit("Домашний сервер не готов")
    job = str(
        call(
            "jobs",
            headers,
            dict(name="Traffic-Limit.zip", sha=digest(archive), image="python"),
        )["id"]
    )
    if not re.fullmatch("[a-zA-Z0-9_-]+", job):
        raise ValueError("Invalid job ID")
    print("Сборка", job, flush=True)
    path = "jobs/" + job
    for i in range(0, len(archive), CHUNK):
        call(path + "?offset=" + str(i), headers, archive[i : i + CHUNK])
    call(path + "/start", headers, {})
    while True:
        time.sleep(10)
        state = call("status", headers)
        entry = next(j for j in state["jobs"] if str(j["id"]) == job)
        phase = entry.get("state", entry.get("status"))
        if phase in ("queued", "running", "upload"):
            continue
        if entry.get("result"):
            raw = call(path + "/result", headers)
            if digest(raw) != entry["result"]:
                raise ValueError("Result checksum mismatch")
            with zipfile.ZipFile(io.BytesIO(raw)) as z:
                if "relay.log" in z.namelist():
                    print(z.read("relay.log").decode(errors="replace")[-6000:])
            if phase == "success":
                name, exe = validate(raw, archive, version)
                out = ROOT / "dist"
                out.mkdir(exist_ok=True)
                (out / name).write_bytes(exe)
                print(name, digest(exe))
                return
        raise SystemExit(f"Задание {job} завершилось со статусом {phase}")


def main():
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "source.zip"
        pack(path)
        archive = path.read_bytes()
    with zipfile.ZipFile(io.BytesIO(archive)) as z:
        version = tomllib.loads(z.read("Cargo.toml").decode())["package"]["version"]
        rev = z.read("revision.txt").decode().strip()
    if not re.fullmatch(r"[0-9]{1,2}\.[0-9]{1,2}\.[0-9]{1,2}", version):
        raise ValueError("Invalid version")
    if git("rev-parse", "HEAD").decode().strip() != rev:
        raise ValueError("Checkout changed during packing")
    existing = os.environ.get("RELAY_KEY")
    headers = {"X-Build-Key": existing or request_key(rev)}
    try:
        submit(archive, headers, version)
    finally:
        if not existing:
            call("revoke", headers, {})
            print("Доступ сборки отозван")


if __name__ == "__main__":
    main()
