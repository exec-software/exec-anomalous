#!/usr/bin/env python3
"""Generate the class-twins oracle using the pinned NIL parser and VM."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path


parent_adapter_sha256 = "eeba01faa09bf34cee416427ec96f40ca6170571b9a1fe38fd8618898a4fc71e"
parent_generated_sha256 = "6d25067bc29b506b7d4f1c3806eca13ca95786b0550123ca4e21383deb111b8b"


def digest(data):
    return sha256(data).hexdigest()


def record(path, data):
    return {"path": str(path), "bytes": len(data), "sha256": digest(data)}


def adapt(source):
    if digest(source) != parent_generated_sha256:
        raise ValueError("profile-17 generated reference identity changed")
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

    replace("bounded_class_view_metadata", "    bool concrete_class;\n    std::string direct_base;\n",
            "    bool is_class;\n    bool is_abstract;\n    std::vector<std::string> ancestor_views;\n")
    start = source.index(b"void guard_classes(")
    end = source.index(b"std::vector<record_layout> guard_record_layouts(", start)
    replace("guard_abstract_slots_and_two_edges", source[start:end].decode(), """using class_ancestors = std::unordered_map<std::string, std::vector<std::string>>;

class_ancestors guard_classes(const ny::nil_module &module, const std::vector<ny::Instruction> &program) {
    const auto *vm_metadata = program.empty() ? nullptr : program.front().module_metadata.get();
    if (module.classes.size() > 64 ||
        module.classes.size() != (vm_metadata ? vm_metadata->classes.size() : 0)) {
        refuse_class("class count mismatch or limit");
    }
    class_ancestors ancestors;
    std::size_t method_count = 0;
    for (const auto &klass : module.classes) {
        if (!qualified_name(klass.name) || !klass.annotations.empty() ||
            klass.bases.size() > 1 || klass.methods.size() > 64 - method_count) {
            refuse_class("unsupported class declaration");
        }
        method_count += klass.methods.size();
        const auto *vm_class = ny::find_nil_class(*vm_metadata, klass.name);
        const auto &fields = class_fields(module, klass.name);
        if (!vm_class || vm_class->is_abstract != klass.is_abstract || !vm_class->annotations.empty() ||
            vm_class->bases != klass.bases || vm_class->methods.size() != klass.methods.size() ||
            class_fields(*vm_metadata, klass.name) != fields) {
            refuse_class("VM class metadata mismatch");
        }
        auto inserted = ancestors.emplace(klass.name, std::vector<std::string>{});
        if (!inserted.second) {
            refuse_class("duplicate class declaration");
        }
        auto &views = inserted.first->second;
        for (auto *current = &klass; !current->bases.empty();) {
            if (current->bases.size() != 1 || views.size() == 2) {
                refuse_class("class ancestry requires at most two single-parent edges");
            }
            const auto &base_name = current->bases.front();
            const auto *base = ny::find_nil_class(module, base_name);
            if (!base || base_name == klass.name ||
                std::find(views.begin(), views.end(), base_name) != views.end()) {
                refuse_class("invalid ancestor identity");
            }
            for (const auto &field : class_fields(module, base_name)) {
                if (std::find(fields.begin(), fields.end(), field) == fields.end()) {
                    refuse_class("derived layout does not preserve ancestor fields");
                }
            }
            views.push_back(base_name);
            current = base;
        }
        for (std::size_t index = 0; index < klass.methods.size(); ++index) {
            const auto &method = klass.methods[index];
            const auto &vm_method = vm_class->methods[index];
            const bool valid_implementation = method.is_abstract
                ? klass.is_abstract && method.is_virtual && method.implementation.empty()
                : qualified_name(method.implementation) &&
                    method.implementation == klass.name + "::" + method.name;
            if (!safe_name(method.name) || !valid_implementation ||
                method.receiver_type != klass.name || method.parameter_types.size() > 7) {
                refuse_class("unsupported abstract or concrete method declaration");
            }
            if (vm_method.is_virtual != method.is_virtual || vm_method.is_abstract != method.is_abstract ||
                vm_method.name != method.name || vm_method.implementation != method.implementation ||
                vm_method.receiver_type != method.receiver_type || vm_method.return_type != method.return_type ||
                vm_method.parameter_types != method.parameter_types) {
                refuse_class("VM method metadata mismatch");
            }
        }
    }
    // The pinned loader already validates overriding signatures. Also check
    // all class-visible slots are backed before any concrete class can run.
    for (const auto &klass : module.classes) {
        if (klass.is_abstract) {
            continue;
        }
        const auto &views = ancestors.at(klass.name);
        for (std::size_t index = 0; index <= views.size(); ++index) {
            const auto &name = index == 0 ? klass.name : views[index - 1];
            for (const auto &method : ny::find_nil_class(module, name)->methods) {
                const auto target = ny::resolve_nil_class_method(module, klass.name, method.name);
                if (!target.method || target.method->is_abstract || target.method->implementation.empty()) {
                    refuse_class("concrete class has an unresolved method slot");
                }
            }
        }
    }
    return ancestors;
}

""")
    replace("retain_approved_ancestor_views", "    guard_classes(module, program);\n",
            "    const auto ancestors = guard_classes(module, program);\n")
    replace("use_bounded_ancestry_for_records", """        record_layout layout{schema.name, {}, klass != nullptr,
                             klass && !klass->bases.empty() ? klass->bases.front() : std::string{}};
""", """        record_layout layout{schema.name, {}, klass != nullptr, klass && klass->is_abstract,
                             klass ? ancestors.at(schema.name) : std::vector<std::string>{}};
""")
    replace("exclude_signature_only_slots_from_body_registry", """            method_implementations.insert(method.implementation);
""", """            if (!method.is_abstract) {
                method_implementations.insert(method.implementation);
            }
""")
    replace("exclude_signature_only_slots_from_function_lookup", """        for (const auto &method : klass.methods) {
            const auto found = std::find_if(functions.begin(), functions.end(),
""", """        for (const auto &method : klass.methods) {
            if (method.is_abstract) {
                const auto supported_type = [&layouts, &enumerations](const std::string &type) {
                    return value_type(type) || record_type(layouts, type) || enum_type(enumerations, type);
                };
                if ((method.return_type != "void" && !supported_type(method.return_type)) ||
                    !std::all_of(method.parameter_types.begin(), method.parameter_types.end(), supported_type)) {
                    refuse_class("abstract method signature contains an unsupported type");
                }
                continue;
            }
            const auto found = std::find_if(functions.begin(), functions.end(),
""")
    replace("refuse_abstract_construction_in_every_body", """            } else if (instruction.op == Opcode::NEW_STRUCT && !record_type(layouts, args[0])) {
                refuse();
""", """            } else if (instruction.op == Opcode::NEW_STRUCT) {
                const auto layout = record_type(layouts, args[0]);
                if (!layout || layouts[*layout].is_abstract) {
                    refuse_class("allocation must name a declared concrete layout");
                }
""")
    replace("observe_static_relay_and_dynamic_override", """            const auto target = ny::resolve_nil_class_method(module_, object->type_name, args[1]);
            if (!target.method || target.method->parameter_types.size() + 1 != count) {
                refuse_class("CALL_METHOD receiver has no approved implementation");
            }
""", """            const auto slot = ny::resolve_nil_class_method(module_, args[0], args[1]);
            if (!slot.method) {
                refuse_class("CALL_METHOD receiver has no declared slot");
            }
            // Guard and observe the frame entered by the actual VM. A relay
            // keeps its static slot even if the dynamic class shadows it.
            const auto target = slot.method->is_virtual
                ? ny::resolve_nil_class_method(module_, object->type_name, args[1]) : slot;
            if (!target.method || target.method->is_abstract || target.method->implementation.empty() ||
                target.method->parameter_types.size() + 1 != count) {
                refuse_class("CALL_METHOD receiver has no approved concrete implementation");
            }
""")
    replace("verify_dynamic_storage_and_ancestral_view", """        const bool valid_view = layout.concrete_class
            ? record.static_class_view == layout.name ||
                (!layout.direct_base.empty() && record.static_class_view == layout.direct_base)
            : record.static_class_view.empty();
        if (record.type_name != layout.name || !valid_view || record.data != allocation.data) {
""", """        const bool valid_view = layout.is_class
            ? record.static_class_view == layout.name ||
                std::find(layout.ancestor_views.begin(), layout.ancestor_views.end(),
                          record.static_class_view) != layout.ancestor_views.end()
            : record.static_class_view.empty();
        if (layout.is_abstract || record.type_name != layout.name || !valid_view || record.data != allocation.data) {
""")
    return source, changes


def generate():
    parent_path = Path(__file__).resolve().with_name("program_cross_language_reference.py")
    parent_bytes = parent_path.read_bytes()
    if digest(parent_bytes) != parent_adapter_sha256:
        raise ValueError("profile-17 reference adapter identity changed")
    spec = importlib.util.spec_from_file_location("pinned_cross_language_reference", parent_path)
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
        "strategy": "exact_pinned_source_with_bounded_abstract_class_dispatch_guards",
        **provenance, "adapter_source": record(adapter, adapter.read_bytes()),
        "generated_source": record(output, generated),
        "edition_bytes_rewritten": False, "prior_source_modified": False,
        "reference_execution": "Pinned parser and VM; observe actual relay and override frames and receiver views",
        "class_scope": {"classes": 64, "direct_bases_per_class": 1, "ancestry_edges": 2,
                         "methods": 64, "explicit_parameters": 7,
                         "abstract_slots": "virtual, signature-only, complete for concrete classes"},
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
