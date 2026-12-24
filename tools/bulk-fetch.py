# Bulk-download all crates from Cargo.lock into local CARGO_HOME cache (git-registry layout),
# because schannel-based cargo downloads are flaky on this network.
import re, sys, time, pathlib, urllib.request, ssl

LOCK = r"C:\AI\CipherChat\Cargo.lock"
CARGO_HOME = pathlib.Path(r"C:\AI\CipherChat\.cargo-home")
# registry hash for crates.io git-protocol index
CACHE = CARGO_HOME / "registry" / "cache" / "github.com-25cdd57fae9f0462"
CACHE.mkdir(parents=True, exist_ok=True)

text = pathlib.Path(LOCK).read_text(encoding="utf-8")
pkgs = re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"', text)
print(f"{len(pkgs)} packages")

fail = []
for i, (name, ver) in enumerate(pkgs):
    dest = CACHE / f"{name}-{ver}.crate"
    if dest.exists() and dest.stat().st_size > 100:
        continue
    url = f"https://static.crates.io/crates/{name}/{ver}/download"
    ok = False
    for attempt in range(5):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "cargo-fetch-helper"})
            with urllib.request.urlopen(req, timeout=60) as r:
                data = r.read()
            dest.write_bytes(data)
            ok = True
            break
        except Exception as e:
            time.sleep(1 + attempt * 2)
    if not ok:
        fail.append(f"{name}-{ver}")
    if (i + 1) % 50 == 0:
        print(f"{i+1}/{len(pkgs)} done, {len(fail)} failed")

print(f"DONE. failed: {fail if fail else 'none'}")
sys.exit(1 if fail else 0)
