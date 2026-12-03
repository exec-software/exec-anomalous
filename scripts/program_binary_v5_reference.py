#!/usr/bin/env python3
"""Add the pinned SDK's binary v5 readers to the profile 20 reference."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path


parent_adapter_sha256 = "f02f5a5c52388878216094ac8bc5752088237f57ebb19c4b0009b1aa28e507a6"
parent_generated_sha256 = "dfa354a411608ab67e6034566cbf3e0889c7d0eb29eaa5be0be843e57a840e68"


def digest(data):
    return sha256(data).hexdigest()


def generate():
    parent_path = Path(__file__).with_name("program_choice_records_reference.py")
    if digest(parent_path.read_bytes()) != parent_adapter_sha256:
        raise ValueError("profile 20 reference adapter identity changed")
    spec = importlib.util.spec_from_file_location("pinned_choice_records_reference", parent_path)
    parent = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(parent)
    source, provenance = parent.generate()
    if digest(source) != parent_generated_sha256:
        raise ValueError("profile 20 generated reference identity changed")
    old = b"""        const auto program = ny::parseProgram(input, constants);
        std::istringstream declaration_input(edition);
        const auto declarations = ny::parseTextNilModule(declaration_input);
"""
    new = br"""        const bool binary = edition.compare(0, 4, "NIL\0", 4) == 0;
        if (binary && edition.compare(4, 4, "\x05\0\0\0", 4) != 0) {
            throw std::runtime_error("reference binary probe requires NIL v5");
        }
        const auto program = binary ? ny::parseBinaryProgram(input, constants)
                                    : ny::parseProgram(input, constants);
        std::istringstream declaration_input(edition);
        const auto declarations = binary ? ny::parseBinaryNilModule(declaration_input)
                                         : ny::parseTextNilModule(declaration_input);
"""
    if source.count(old) != 1:
        raise ValueError("profile 20 parser selection anchor is not unique")
    generated = source.replace(old, new, 1)
    return generated, {
        "schema": 1,
        "parent_adapter_sha256": parent_adapter_sha256,
        "parent_generated_sha256": parent_generated_sha256,
        "parent_provenance": provenance,
        "parser_selection": {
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
