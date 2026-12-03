#!/usr/bin/env python3
"""Generate a bounded cross-book oracle that runs the pinned NIL VM unchanged."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path


parent_adapter_sha256 = "eb13cce4463e13fab8b2b24c5baeb39f721f74bd1cf10979ab9bf1c1115f73c8"
parent_generated_sha256 = "499f635ddfed37df0e4121df9e9eae96cc31cb5618cc1bcee0d55f13cb1f0acd"


def digest(data):
    return sha256(data).hexdigest()


def record(path, data):
    return {"path": str(path), "bytes": len(data), "sha256": digest(data)}


def adapt(source):
    if digest(source) != parent_generated_sha256:
        raise ValueError("profile-15 generated reference identity changed")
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

    replace("class_schema_lookup_include", "#include <charconv>\n",
            "#include <algorithm>\n#include <charconv>\n")
    replace("stored_text_bound", "constexpr std::size_t maximum_record_cells = 16384;\n",
            "constexpr std::size_t maximum_record_cells = 16384;\n"
            "constexpr std::size_t maximum_record_text_bytes = 16 * 1024 * 1024;\n")
    replace("empty_concrete_class_layouts", """struct record_layout {
    std::string name;
    std::unordered_map<std::string, std::string> fields;
};

std::vector<record_layout> guard_record_layouts(const ny::nil_module &module) {
""", """struct record_layout {
    std::string name;
    std::unordered_map<std::string, std::string> fields;
    bool concrete_class;
};

std::unordered_set<std::string> guard_empty_classes(
    const ny::nil_module &module, const std::vector<ny::Instruction> &program) {
    const auto refuse = []() {
        throw std::runtime_error("reference cross-book probe: empty concrete class layout required");
    };
    const auto *vm_metadata = program.empty() ? nullptr : program.front().module_metadata.get();
    if (module.classes.size() > 64 ||
        module.classes.size() != (vm_metadata ? vm_metadata->classes.size() : 0)) {
        refuse();
    }
    std::unordered_set<std::string> classes;
    const auto empty_concrete = [](const ny::nil_class_def &klass) {
        return !klass.is_abstract && klass.bases.empty() && klass.methods.empty() &&
               klass.annotations.empty();
    };
    for (const auto &klass : module.classes) {
        if (!qualified_name(klass.name) || !empty_concrete(klass) ||
            !classes.insert(klass.name).second) {
            refuse();
        }
        const auto matches_name = [&klass](const auto &item) { return item.name == klass.name; };
        const auto declaration = std::find_if(module.structs.begin(), module.structs.end(), matches_name);
        const auto vm_class = std::find_if(vm_metadata->classes.begin(), vm_metadata->classes.end(), matches_name);
        const auto vm_layout = std::find_if(vm_metadata->structs.begin(), vm_metadata->structs.end(), matches_name);
        if (declaration == module.structs.end() || vm_class == vm_metadata->classes.end() ||
            !empty_concrete(*vm_class) || vm_layout == vm_metadata->structs.end() ||
            vm_layout->fields != declaration->fields) {
            refuse();
        }
    }
    return classes;
}

std::vector<record_layout> guard_record_layouts(const ny::nil_module &module,
                                               const std::vector<ny::Instruction> &program) {
""")
    replace("class_guard_invocation", """    if (module.structs.size() > 64 || !module.classes.empty() ||
        !module.dependencies.empty()) {
        refuse();
    }
    std::vector<record_layout> layouts;
""", """    if (module.structs.size() > 64 || !module.dependencies.empty()) {
        refuse();
    }
    const auto classes = guard_empty_classes(module, program);
    std::vector<record_layout> layouts;
""")
    replace("text_field_schema", """        record_layout layout{schema.name, {}};
        for (const auto &field : schema.fields) {
            if (!safe_name(field.first) ||
                (field.second != "i64" && names.count(field.second) != 1) ||
""", """        record_layout layout{schema.name, {}, classes.count(schema.name) == 1};
        for (const auto &field : schema.fields) {
            if (!safe_name(field.first) ||
                (field.second != "i64" && field.second != "String" && names.count(field.second) != 1) ||
""")
    replace("text_read_observation", "    struct write_observation {\n",
            """    struct text_read_observation {
        std::size_t stack_size;
        std::shared_ptr<ny::StructData> owner;
        std::string field;
    };
    struct write_observation {
""")
    replace("observe_vm_text_read", """        if (pending_write_) {
            const auto child = pending_write_->owner->struct_fields.find(pending_write_->field);
""", """        if (pending_text_read_) {
            if (stack.size() != pending_text_read_->stack_size || stack.empty()) {
                refuse("text GET_FIELD stack drift");
            }
            const auto &fields = pending_text_read_->owner->string_fields;
            const auto field = fields.find(pending_text_read_->field);
            if (field == fields.end()) {
                const auto *zero = std::get_if<std::int64_t>(&stack.back());
                if (!zero || *zero != 0) {
                    refuse("missing text GET_FIELD did not preserve actual VM zero");
                }
            } else {
                const auto *text = std::get_if<std::string>(&stack.back());
                if (!text || *text != field->second) {
                    refuse("text GET_FIELD value drift");
                }
            }
            pending_text_read_.reset();
        }
        if (pending_write_) {
            const auto child = pending_write_->owner->struct_fields.find(pending_write_->field);
""")
    replace("allocation_starts_without_strings",
            "                !record->data->fields.empty() || !record->data->struct_fields.empty() ||\n",
            "                !record->data->fields.empty() || !record->data->struct_fields.empty() ||\n"
            "                !record->data->string_fields.empty() ||\n")
    replace("watch_text_load", """            const auto &type = require_field(stack.back(), args[0]);
            if (const auto child_layout = record_type(layouts_, type)) {
""", """            const auto &type = require_field(stack.back(), args[0]);
            if (type == "String") {
                const auto &owner = std::get<ny::StructValue>(stack.back());
                pending_text_read_ = text_read_observation{stack.size(), owner.data, args[0]};
            } else if (const auto child_layout = record_type(layouts_, type)) {
""")
    replace("bound_string_stores", """                    refuse("SET_FIELD requires i64 value");
                }
            } else {
""", """                    refuse("SET_FIELD requires i64 value");
                }
            } else if (type == "String") {
                const auto *text = std::get_if<std::string>(&stack.back());
                if (!text) {
                    refuse("SET_FIELD requires String value");
                }
                if (text->size() > maximum_record_text_bytes - stored_text_bytes_) {
                    refuse("record text storage limit");
                }
                stored_text_bytes_ += text->size();
            } else {
""")
    replace("verify_vm_class_view", """        if (record.type_name != layouts_[allocation.layout].name || !record.static_class_view.empty() ||
            record.data != allocation.data) {
""", """        const auto &layout = layouts_[allocation.layout];
        const bool valid_view = layout.concrete_class ? record.static_class_view == layout.name :
                                                        record.static_class_view.empty();
        if (record.type_name != layout.name || !valid_view || record.data != allocation.data) {
""")
    replace("verify_declared_stored_text", """        if (!data.array_fields.empty() || !data.string_fields.empty() || !data.double_fields.empty() ||
            !data.enum_fields.empty() || !data.anything_fields.empty()) {
            refuse("record identity/type drift");
        }
        for (const auto &field : data.fields) {
""", """        if (!data.array_fields.empty() || !data.double_fields.empty() ||
            !data.enum_fields.empty() || !data.anything_fields.empty()) {
            refuse("record identity/type drift");
        }
        for (const auto &field : data.string_fields) {
            const auto expected = layout.fields.find(field.first);
            if (expected == layout.fields.end() || expected->second != "String") {
                refuse("undeclared or nontext stored field");
            }
        }
        for (const auto &field : data.fields) {
""")
    replace("record_text_observer_state", """    std::optional<field_observation> pending_read_;
    std::optional<write_observation> pending_write_;
    std::size_t allocated_cells_ = 0;
""", """    std::optional<field_observation> pending_read_;
    std::optional<text_read_observation> pending_text_read_;
    std::optional<write_observation> pending_write_;
    std::size_t allocated_cells_ = 0;
    std::size_t stored_text_bytes_ = 0;
""")
    replace("numeric_boolean_console_environment",
            "        (flags & std::ios::floatfield) != std::ios::fmtflags(0) ||\n",
            "        (flags & std::ios::floatfield) != std::ios::fmtflags(0) ||\n"
            "        (flags & std::ios::basefield) != std::ios::dec ||\n")
    replace("guard_both_parse_products", "guard_record_layouts(*declarations)",
            "guard_record_layouts(*declarations, program)")
    return source, changes


def generate():
    parent_path = Path(__file__).resolve().with_name("program_boolean_control_reference.py")
    parent_bytes = parent_path.read_bytes()
    if digest(parent_bytes) != parent_adapter_sha256:
        raise ValueError("profile-15 reference adapter identity changed")
    spec = importlib.util.spec_from_file_location("pinned_boolean_control_reference", parent_path)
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
        "strategy": "exact_pinned_source_with_cross_book_guards",
        **provenance,
        "adapter_source": record(adapter, adapter.read_bytes()),
        "generated_source": record(output, generated),
        "edition_bytes_rewritten": False,
        "prior_source_modified": False,
        "reference_execution": "Pinned parser/VM; opcode behavior and console output unchanged",
        "record_text_store_bytes": 16 * 1024 * 1024,
        "class_scope": "Exact matched empty concrete class and record metadata; no class operations",
        "boolean_console": "Actual VM int64 0/1 and unchanged builtin console insertion",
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
