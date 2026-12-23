#!/usr/bin/env python3
"""Audit the native id registry against the DOM host dispatch table.

Compares ``crates/js/src/vm/native_ids.rs`` with the explicit match arms of
``WebDomHost::call`` in ``crates/js/src/vm/dom_vm_host.rs`` and reports:

- duplicate: overlapping registry blocks, or one id claimed by two host arms
  with different owners (ordered-arm shadowing is allowed when the later arm
  covers the earlier one completely);
- gap: an id routed by the host bridge but missing from the registry;
- missing-host-route: a registry block that the host bridge never matches.

Read-only: prints findings and exits 1 when there are any. Standard library
only (stdlib regex over the Rust sources).
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REGISTRY_PATH = ROOT / "crates/js/src/vm/native_ids.rs"
HOST_PATH = ROOT / "crates/js/src/vm/dom_vm_host.rs"

FIRST_ID = 350
LAST_ID = 1157

# Registry entries are `(first, last, "owner", "description")`.
ENTRY_RE = re.compile(r'\(\s*(\d+),\s*(\d+),\s*"([^"]+)",\s*"([^"]+)"\s*\)')
# Host arm patterns: `350`, `352..=361`, alternatives and `id @ (...)`.
HOST_ID_RE = re.compile(r"(\d+)(?:\.\.=(\d+))?")
# Delegate module of a host arm body.
HOST_OWNER_RE = re.compile(r"super::([a-z0-9_]+)::")


def registry_entries(text: str) -> list[tuple[int, int, str, str]]:
    """Parse the `NativeIdRegistry::new(&[...])` table."""
    start = text.index("NativeIdRegistry::new(&[")
    start = text.index("&[", start)
    end = text.index("]);", start)
    entries = [
        (int(m.group(1)), int(m.group(2)), m.group(3), m.group(4))
        for m in ENTRY_RE.finditer(text[start:end])
    ]
    if not entries:
        raise SystemExit("check_native_ids: no registry entries found")
    return entries


def host_arms(text: str) -> list[tuple[str, set[int]]]:
    """Return (owner, ids) for every explicit arm of `WebDomHost::call`."""
    lines = text.splitlines()
    start = next(
        (i for i, line in enumerate(lines) if "fn call(&mut self, id: u16" in line),
        None,
    )
    if start is None:
        raise SystemExit("check_native_ids: cannot locate WebDomHost::call")
    end = next(
        (
            i
            for i in range(start, len(lines))
            if lines[i].startswith(" " * 12)
            and not lines[i].startswith(" " * 13)
            and lines[i].strip().startswith("_ =>")
        ),
        len(lines),
    )
    arms: list[str] = []
    current: list[str] | None = None
    for line in lines[start:end]:
        stripped = line.strip()
        if not stripped or stripped.startswith("//"):
            continue
        at_arm_indent = line.startswith(" " * 12) and not line.startswith(" " * 13)
        if at_arm_indent and stripped != "}":
            if stripped.startswith("|") and current is not None:
                current.append(stripped)
                continue
            if current is not None:
                arms.append(" ".join(current))
            current = [stripped]
        elif current is not None:
            current.append(stripped)
    if current is not None:
        arms.append(" ".join(current))

    result: list[tuple[str, set[int]]] = []
    for arm in arms:
        pattern, arrow, body = arm.partition("=>")
        if not arrow:
            continue
        ids: set[int] = set()
        for match in HOST_ID_RE.finditer(pattern):
            first = int(match.group(1))
            last = int(match.group(2) or first)
            ids.update(range(first, last + 1))
        if not ids:
            continue
        owners = HOST_OWNER_RE.findall(body)
        result.append((owners[-1] if owners else "dom_vm_host", ids))
    return result


def contiguous(ids: set[int]) -> list[tuple[int, int]]:
    """Group ids into inclusive contiguous ranges."""
    ranges: list[tuple[int, int]] = []
    for value in sorted(ids):
        if ranges and value == ranges[-1][1] + 1:
            ranges[-1] = (ranges[-1][0], value)
        else:
            ranges.append((value, value))
    return ranges


def main() -> int:
    entries = registry_entries(REGISTRY_PATH.read_text(encoding="utf-8"))
    arms = host_arms(HOST_PATH.read_text(encoding="utf-8"))
    findings: list[str] = []

    previous: tuple[int, int, str] | None = None
    for first, last, owner, description in entries:
        if first > last:
            findings.append(f"invalid range {first}..={last} ({owner})")
            continue
        if first < FIRST_ID or last > LAST_ID:
            findings.append(
                f"out-of-bounds range {first}..={last} ({owner}), "
                f"expected inside {FIRST_ID}..={LAST_ID}"
            )
        if not owner or not description:
            findings.append(f"empty owner/description for {first}..={last}")
        if previous is not None:
            prev_first, prev_last, prev_owner = previous
            if first < prev_first:
                findings.append(f"unsorted registry: {first} after {prev_first}")
            if first <= prev_last:
                overlap_last = min(last, prev_last)
                findings.append(
                    f"duplicate ids {first}..={overlap_last}: {prev_owner} and {owner}"
                )
        previous = (first, last, owner)

    registry_ids: set[int] = set()
    for first, last, _, _ in entries:
        if first <= last:
            registry_ids.update(range(first, last + 1))

    claims: dict[int, list[int]] = {}
    for index, (_, ids) in enumerate(arms):
        for value in ids:
            if FIRST_ID <= value <= LAST_ID:
                claims.setdefault(value, []).append(index)
    host_ids = set(claims)

    for value, arm_indices in sorted(claims.items()):
        owners = {arms[index][0] for index in arm_indices}
        if len(owners) <= 1:
            continue
        earlier, later = arm_indices[0], arm_indices[-1]
        if arms[earlier][1] <= arms[later][1]:
            continue  # later arm shadows the earlier one completely
        findings.append(
            f"duplicate id {value}: "
            + " and ".join(f"{arms[index][0]}(arm {index})" for index in arm_indices)
        )

    for first, last in contiguous(host_ids - registry_ids):
        findings.append(f"gap {first}..={last}: routed by the host bridge, not registered")

    for first, last, owner, _ in entries:
        if first <= last and not any(first <= value <= last for value in host_ids):
            findings.append(
                f"missing-host-route {first}..={last} ({owner}): no matching host arm"
            )

    if findings:
        for finding in findings:
            print(f"check_native_ids: {finding}")
        print(f"check_native_ids: {len(findings)} finding(s)")
        return 1

    print(
        "check_native_ids: OK "
        f"({len(entries)} ranges, {len(registry_ids)} ids, {len(arms)} host arms)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
