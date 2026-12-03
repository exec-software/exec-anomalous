#!/usr/bin/env python3
"""Extend the pinned execution oracle to binary NIL v3."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path


parent_adapter_sha256 = "5f0b2816902e7a9cfc47c99a6a1cfb050e48af9e16b3e514429415fdf44b11b2"
parent_generated_sha256 = "2efa596fbee7faf95270ce02499d764adb216dec0ce6831fed359b0fa919fbd4"


def digest(data):
    return sha256(data).hexdigest()


def generate():
    parent_path = Path(__file__).with_name("program_binary_v5_reference.py")
    if digest(parent_path.read_bytes()) != parent_adapter_sha256:
        raise ValueError("binary v5 reference adapter identity changed")
    spec = importlib.util.spec_from_file_location("pinned_binary_v5_reference", parent_path)
    parent = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(parent)
    source, provenance = parent.generate()
    if digest(source) != parent_generated_sha256:
        raise ValueError("binary v5 generated reference identity changed")
    old = br"""        if (binary && edition.compare(4, 4, "\x05\0\0\0", 4) != 0) {
            throw std::runtime_error("reference binary probe requires NIL v5");
        }
"""
    new = br"""        if (binary && edition.compare(4, 4, "\x03\0\0\0", 4) != 0 &&
            edition.compare(4, 4, "\x05\0\0\0", 4) != 0) {
            throw std::runtime_error("reference binary probe requires NIL v3 or v5");
        }
"""
    if source.count(old) != 1:
        raise ValueError("binary v5 version guard anchor is not unique")
    generated = source.replace(old, new, 1)
    return generated, {
        "schema": 1,
        "parent_adapter_sha256": parent_adapter_sha256,
        "parent_generated_sha256": parent_generated_sha256,
        "parent_provenance": provenance,
        "version_guard": {
            "offset": source.index(old),
            "before_sha256": digest(old),
            "after_sha256": digest(new),
        },
        "generated_sha256": digest(generated),
        "edition_bytes_rewritten": False,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    receipt = args.output.with_suffix(".json")
    if args.output == receipt or args.output.exists() or receipt.exists():
        parser.error("generated source and receipt must be distinct new files")
    generated, provenance = generate()
    provenance["adapter_sha256"] = digest(Path(__file__).read_bytes())
    with args.output.open("xb") as output:
        output.write(generated)
    with receipt.open("x", encoding="utf-8") as output:
        output.write(json.dumps(provenance, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
