#!/usr/bin/env python3
"""Generate the disjoint class branches oracle using the pinned NIL VM."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path


parent_adapter_sha256 = "564d6aee140316d364a8d10e9d7ccdfd254d040940b133dc7bdc7ef346764464"
parent_generated_sha256 = "6d324635f9a549c3b5e4079e14203e9fa6b17fcb21fddd28a82bbdd43b3a23a1"


def digest(data):
    return sha256(data).hexdigest()


def record(path, data):
    return {"path": str(path), "bytes": len(data), "sha256": digest(data)}


def adapt(source):
    if digest(source) != parent_generated_sha256:
        raise ValueError("profile-18 generated reference identity changed")
    changes = []

    def replace(label, old, new):
        nonlocal source
        old, new = old.encode(), new.encode()
        if source.count(old) != 1:
            raise ValueError("non-unique reference anchor: " + label)
        offset = source.index(old)
        changes.append({"name": label, "offset": offset, "before_bytes": len(old),
                        "before_sha256": digest(old), "after_bytes": len(new),
                        "after_sha256": digest(new)})
        source = source[:offset] + new + source[offset + len(old):]

    replace("permit_two_direct_parents", "            klass.bases.size() > 1 || klass.methods.size() > 64 - method_count) {\n",
            "            klass.bases.size() > 2 || klass.methods.size() > 64 - method_count) {\n")
    start = source.index(b"        auto &views = inserted.first->second;\n")
    end = source.index(b"        for (std::size_t index = 0; index < klass.methods.size();", start)
    replace("verify_two_disjoint_bounded_branches", source[start:end].decode(), """        auto &views = inserted.first->second;
        std::unordered_set<std::string> inherited_fields;
        std::unordered_set<std::string> inherited_methods;
        for (const auto &head : klass.bases) {
            const auto *base_name = &head;
            std::unordered_set<std::string> branch_methods;
            for (std::size_t depth = 0; base_name; ++depth) {
                const auto *base = ny::find_nil_class(module, *base_name);
                if (!base || base->name == klass.name ||
                    std::find(views.begin(), views.end(), base->name) != views.end()) {
                    refuse_class("class branches must have disjoint ancestor identities");
                }
                if (depth == 2 || base->bases.size() > 1) {
                    refuse_class("each class branch requires at most two edges and single-parent ancestors");
                }
                for (const auto &field : class_fields(module, base->name)) {
                    if (std::find(fields.begin(), fields.end(), field) == fields.end()) {
                        refuse_class("derived layout does not preserve ancestor fields");
                    }
                    // The direct base layout already includes its inherited fields.
                    if (depth == 0 && !inherited_fields.insert(field.first).second) {
                        refuse_class("class branches share an inherited field name");
                    }
                }
                for (const auto &method : base->methods) {
                    branch_methods.insert(method.name);
                }
                views.push_back(base->name);
                base_name = base->bases.empty() ? nullptr : &base->bases.front();
            }
            // Overriding within one branch retains one visible name; a common
            // name across two branches requires a wider resolution contract.
            for (const auto &name : branch_methods) {
                if (!inherited_methods.insert(name).second) {
                    refuse_class("class branches share an inherited method name");
                }
            }
        }
""")
    return source, changes


def generate():
    parent_path = Path(__file__).resolve().with_name("program_class_twins_reference.py")
    parent_bytes = parent_path.read_bytes()
    if digest(parent_bytes) != parent_adapter_sha256:
        raise ValueError("profile-18 reference adapter identity changed")
    spec = importlib.util.spec_from_file_location("pinned_class_twins_reference", parent_path)
    parent = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(parent)
    inherited, inherited_provenance = parent.generate()
    generated, changes = adapt(inherited)
    return generated, {
        "parent_adapter_source": record(parent_path, parent_bytes),
        "parent_generated_source": {"bytes": len(inherited), "sha256": digest(inherited)},
        "parent_provenance": inherited_provenance,
        "changes": changes,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    generated, provenance = generate()
    output = args.output.resolve()
    receipt_path = output.with_suffix(".json")
    if output == receipt_path or output.exists() or receipt_path.exists():
        parser.error("generated source and receipt must be distinct new files")
    adapter = Path(__file__).resolve()
    receipt = {
        "schema": 1,
        "strategy": "exact_pinned_source_with_two_disjoint_class_branches",
        **provenance, "adapter_source": record(adapter, adapter.read_bytes()),
        "generated_source": record(output, generated),
        "edition_bytes_rewritten": False, "prior_source_modified": False,
        "reference_execution": "Pinned parser and VM; verify native class view, storage identity, and method frame",
        "class_scope": {"classes": 64, "direct_bases_per_class": 2, "ancestry_edges": 2,
                         "ancestors_single_parent": True, "branches_disjoint": True,
                         "inherited_field_and_method_names_disjoint": True},
    }
    encoded = (json.dumps(receipt, indent=2, sort_keys=True) + "\n").encode()
    with output.open("xb") as stream:
        stream.write(generated)
    with receipt_path.open("xb") as stream:
        stream.write(encoded)
    print(json.dumps({"source": receipt["generated_source"],
                      "receipt": record(receipt_path, encoded)}, sort_keys=True))


if __name__ == "__main__":
    main()
