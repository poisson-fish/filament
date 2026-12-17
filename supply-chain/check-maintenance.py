"""Enforce the exact, temporary maintenance decisions in cargo-deny.toml."""
from datetime import datetime, date, timezone
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[1]
REVIEW = date(2027, 1, 18)
EXCEPTIONS = {
    "RUSTSEC-2026-0543": ("chrono", "0.4.43"),
    "RUSTSEC-2026-0542": ("humantime", "2.3.0"),
    "RUSTSEC-2026-0371": ("zbus_names", "4.3.4"),
    "RUSTSEC-2026-0370": ("zvariant", "5.13.1"),
    "RUSTSEC-2026-0372": ("zvariant_derive", "5.13.1"),
}


def check(today, ignored, packages):
    for advisory, (name, version) in EXCEPTIONS.items():
        if advisory not in ignored:
            continue
        versions = [p["version"] for p in packages if p["name"] == name]
        if today >= REVIEW or versions != [version]:
            raise SystemExit(f"Review or remove {advisory} for {name} before building")


if __name__ == "__main__":
    policy = tomllib.loads((ROOT / "cargo-deny.toml").read_text())
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text())
    check(datetime.now(timezone.utc).date(), policy["advisories"]["ignore"], lock["package"])
