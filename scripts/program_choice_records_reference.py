#!/usr/bin/env python3
"""Generate the bounded choice-record oracle using the pinned NIL VM."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path


parent_adapter_sha256 = "ea1dc40cc1d672f6a978f4ac8bc53cc597f6275a2f3db1debfa7125ed4c0db95"
parent_generated_sha256 = "41f66c3f516d7f12b0a5de0ef74ee4fedb1ae26a5f67fdbf38eb211536f0d174"


def digest(data):
    return sha256(data).hexdigest()


def record(path, data):
    return {"path": str(path), "bytes": len(data), "sha256": digest(data)}


def adapt(source):
    if digest(source) != parent_generated_sha256:
        raise ValueError("profile-19 generated reference identity changed")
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

    replace("stdlib_choice_spelling_and_variants", "struct record_layout {\n", """struct enum_variant {
    std::string name;
    std::string payload;
};

struct choice_shape {
    std::string name;
    std::string tag_base;
    std::vector<enum_variant> variants;
};

enum class choice_spelling { qualified, signature, field };

std::optional<choice_shape> describe_choice(std::string raw, choice_spelling spelling) {
    const std::string qualified_prefix = "nil::std::core::";
    if (spelling == choice_spelling::qualified) {
        if (raw.rfind(qualified_prefix, 0) != 0) {
            return std::nullopt;
        }
        raw.erase(0, qualified_prefix.size());
    }
    const auto open = raw.find('<');
    if (open == std::string::npos || raw.back() != '>') {
        return std::nullopt;
    }
    const auto tag_base = raw.substr(0, open);
    const auto arguments = raw.substr(open + 1, raw.size() - open - 2);
    const auto payload_type = [spelling](const std::string &type) -> std::optional<std::string> {
        if (type == (spelling == choice_spelling::field ? "String" : "text")) {
            return "text";
        }
        if (type == "i64" || (qualified_name(type) && !ny::is_reserved_nil_class_name(type))) {
            return type;
        }
        return std::nullopt;
    };
    if (tag_base == "Option") {
        if (const auto type = payload_type(arguments)) {
            return choice_shape{qualified_prefix + "Option<" + *type + ">", tag_base,
                                {{"Some", *type}, {"None", "void"}}};
        }
    } else if (tag_base == "Result") {
        const std::string separator = spelling == choice_spelling::field ? ", " : ",";
        const auto split = arguments.find(separator);
        if (split != std::string::npos) {
            const auto ok = payload_type(arguments.substr(0, split));
            const auto error = payload_type(arguments.substr(split + separator.size()));
            if (ok && error) {
                return choice_shape{qualified_prefix + "Result<" + *ok + "," + *error + ">", tag_base,
                                    {{"Ok", *ok}, {"Error", *error}}};
            }
        }
    }
    return std::nullopt;
}

struct record_layout {
""")
    replace("resolve_record_field_choice_alias", """        for (const auto &field : schema.fields) {
            if (!safe_name(field.first) ||
                (field.second != "i64" && field.second != "String" && names.count(field.second) != 1) ||
                !layout.fields.emplace(field.first, field.second).second) {
""", """        for (const auto &field : schema.fields) {
            const auto choice = describe_choice(field.second, choice_spelling::field);
            const bool declared_choice = choice && std::any_of(module.enums.begin(), module.enums.end(),
                [&choice](const auto &schema) { return schema.name == choice->name; });
            if (!safe_name(field.first) ||
                (field.second != "i64" && field.second != "String" && names.count(field.second) != 1 && !declared_choice) ||
                !layout.fields.emplace(field.first, declared_choice ? choice->name : field.second).second) {
""")
    replace("typed_enum_layout_metadata", """struct enum_variant {
    std::string name;
    bool payload;
};

struct enum_layout {
    std::string name;
    std::vector<enum_variant> variants;
};
""", """struct enum_layout {
    std::string name;
    std::string tag_base;
    std::vector<enum_variant> variants;
    bool stdlib_choice;
};
""")
    replace("fixed_choice_schema_guard", """        if (!enum_name(schema.name) || !names.insert(schema.name).second || record_type(records, schema.name) ||
            schema.variants.size() > 32 || schema.variants.size() > 256 - variants) {
            refuse();
        }
        enum_layout layout{schema.name, {}};
        std::unordered_set<std::string> tags;
        for (const auto &variant : schema.variants) {
            if (!safe_name(variant.name) || nominal_base(schema.name).size() + 2 + variant.name.size() > 128 ||
                !tags.insert(variant.name).second ||
                (!variant.associated_type.empty() && variant.associated_type != "i64")) {
                refuse();
            }
            layout.variants.push_back({variant.name, variant.associated_type == "i64"});
        }
""", """        const auto choice = describe_choice(schema.name, choice_spelling::qualified);
        if ((!choice && !enum_name(schema.name)) || !names.insert(schema.name).second || record_type(records, schema.name) ||
            schema.variants.size() > 32 || schema.variants.size() > 256 - variants ||
            (choice && (schema.name != choice->name || schema.variants.size() != choice->variants.size()))) {
            refuse();
        }
        enum_layout layout{schema.name, choice ? choice->tag_base : nominal_base(schema.name), {}, choice.has_value()};
        std::unordered_set<std::string> tags;
        for (const auto &variant : schema.variants) {
            if (!safe_name(variant.name) || layout.tag_base.size() + 2 + variant.name.size() > 128 ||
                !tags.insert(variant.name).second) {
                refuse();
            }
            const auto payload = variant.associated_type.empty() ? "void" : variant.associated_type;
            if (choice) {
                const auto expected = std::find_if(choice->variants.begin(), choice->variants.end(),
                    [&variant](const auto &entry) { return entry.name == variant.name; });
                if (expected == choice->variants.end() || expected->payload != payload ||
                    (payload == "void" && !variant.associated_type.empty()) ||
                    (payload != "void" && payload != "i64" && payload != "text" && !record_type(records, payload))) {
                    refuse();
                }
            } else if (!variant.associated_type.empty() && payload != "i64") {
                refuse();
            }
            layout.variants.push_back({variant.name, payload});
        }
""")
    replace("short_signature_alias_and_enum_tag", """const enum_variant *enum_tag(const enum_layout &layout, const std::string &tag) {
    for (const auto &variant : layout.variants) {
        if (tag == nominal_base(layout.name) + "::" + variant.name) {
""", """std::optional<std::size_t> enum_signature_type(const std::vector<enum_layout> &layouts, const std::string &type) {
    if (const auto choice = describe_choice(type, choice_spelling::signature)) {
        return enum_type(layouts, choice->name);
    }
    const auto legacy = enum_type(layouts, type);
    return legacy && !layouts[*legacy].stdlib_choice ? legacy : std::nullopt;
}

const enum_variant *enum_tag(const enum_layout &layout, const std::string &tag) {
    for (const auto &variant : layout.variants) {
        if (tag == layout.tag_base + "::" + variant.name) {
""")
    replace("actual_enum_value_and_payload_observers", "bool local_name(const std::string &name) {\n", """template <typename value_type>
bool enum_payload_matches(const value_type &value, const std::string &type) {
    if (type == "i64") {
        return std::holds_alternative<std::int64_t>(value);
    }
    if (type == "text") {
        return std::holds_alternative<std::string>(value);
    }
    const auto *record = std::get_if<ny::StructValue>(&value);
    return record && record->data &&
           (record->static_class_view.empty() ? record->type_name : record->static_class_view) == type;
}

bool enum_shape_matches(const ny::EnumValue &value, const enum_layout &layout) {
    const auto *variant = value.type_name == layout.name ? enum_tag(layout, value.variant_name) : nullptr;
    if (!variant) {
        return false;
    }
    return variant->payload == "void" ? value.payloads.empty()
        : value.payloads.size() == 1 && enum_payload_matches(value.payloads.front(), variant->payload);
}

bool same_enum_value(const ny::EnumValue &left, const ny::EnumValue &right) {
    if (left.type_name != right.type_name || left.variant_name != right.variant_name ||
        left.payloads.size() != right.payloads.size() || left.payloads.size() > 1) {
        return false;
    }
    if (left.payloads.empty()) {
        return true;
    }
    const auto &first = left.payloads.front();
    const auto &second = right.payloads.front();
    if (const auto *scalar = std::get_if<std::int64_t>(&first)) {
        const auto *other = std::get_if<std::int64_t>(&second);
        return other && *other == *scalar;
    }
    if (const auto *text = std::get_if<std::string>(&first)) {
        const auto *other = std::get_if<std::string>(&second);
        return other && *other == *text;
    }
    const auto *record = std::get_if<ny::StructValue>(&first);
    const auto *other = std::get_if<ny::StructValue>(&second);
    return record && other && record->data == other->data && record->type_name == other->type_name &&
           record->static_class_view == other->static_class_view;
}

bool local_name(const std::string &name) {
""")
    replace("typed_enum_operand_grammar", """    case Opcode::NEW_VARIANT:
        return args.size() == 4 && qualified_name(args[0]) && enum_count(args[1]) &&
               enum_name(args[2]) && args[3] == (*enum_count(args[1]) == 0 ? "void" : "i64");
    case Opcode::IS_VARIANT:
        return args.size() == 3 && qualified_name(args[0]) && enum_name(args[1]) &&
               (args[2] == "void" || args[2] == "i64");
    case Opcode::UNWRAP_VARIANT:
        return args.size() == 3 && enum_count(args[0]) && enum_name(args[1]) &&
               args[2] == (*enum_count(args[0]) == 0 ? "void" : "i64");
""", """    case Opcode::NEW_VARIANT:
        return args.size() == 4 && qualified_name(args[0]) && enum_count(args[1]) &&
               (enum_name(args[2]) || describe_choice(args[2], choice_spelling::qualified)) &&
               (args[3] == "void") == (*enum_count(args[1]) == 0);
    case Opcode::IS_VARIANT:
        return args.size() == 3 && qualified_name(args[0]) &&
               (enum_name(args[1]) || describe_choice(args[1], choice_spelling::qualified));
    case Opcode::UNWRAP_VARIANT:
        return args.size() == 3 && enum_count(args[0]) &&
               (enum_name(args[1]) || describe_choice(args[1], choice_spelling::qualified)) &&
               (args[2] == "void") == (*enum_count(args[0]) == 0);
""")
    for type_name in ("entry.function_return_type", "type"):
        old = f"enum_type(enumerations, {type_name})"
        new = f"enum_signature_type(enumerations, {type_name})"
        if type_name == "type":
            if source.count(old.encode()) != 2:
                raise ValueError("non-unique function/method signature anchors")
            replace("choice_parameter_alias", f"!{old}) {{", f"!{new}) {{")
            replace("choice_method_signature_alias", f"|| {old};", f"|| {new};")
        else:
            replace("choice_return_alias", old, new)
    replace("check_exact_variant_payload_metadata", 'if (!variant || payload != (variant->payload ? "i64" : "void")) {',
            "if (!variant || payload != variant->payload) {")
    replace("check_typed_unwrap_instruction", 'shape = shape || variant.payload == (*enum_count(args[0]) == 1);',
            "shape = shape || variant.payload == args[2];")
    replace("record_enum_store_observer_state", "    struct write_observation {\n", """    struct enum_write_observation {
        std::shared_ptr<ny::StructData> owner;
        std::string field;
        ny::EnumValue value;
    };
    struct write_observation {
""")
    replace("pass_enum_schema_to_record_observer", """    record_provenance(const std::vector<record_layout> &layouts,
                      const std::vector<function_range> &functions)
        : layouts_(layouts), functions_(functions) {}
""", """    record_provenance(const std::vector<record_layout> &layouts, const std::vector<enum_layout> &enums,
                      const std::vector<function_range> &functions)
        : layouts_(layouts), enums_(enums), functions_(functions) {}
""")
    replace("observe_stored_enum_read_and_write", """        if (pending_write_) {
            const auto child = pending_write_->owner->struct_fields.find(pending_write_->field);
""", """        if (pending_enum_read_) {
            if (stack.size() != pending_enum_read_->stack_size || stack.empty()) {
                refuse("choice GET_FIELD stack drift");
            }
            const auto &fields = pending_enum_read_->owner->enum_fields;
            const auto field = fields.find(pending_enum_read_->field);
            if (field == fields.end()) {
                const auto *zero = std::get_if<std::int64_t>(&stack.back());
                if (!zero || *zero != 0) {
                    refuse("unset choice GET_FIELD did not preserve actual VM zero");
                }
            } else {
                const auto *choice = std::get_if<ny::EnumValue>(&stack.back());
                if (!choice || !same_enum_value(*choice, field->second)) {
                    refuse("choice GET_FIELD value drift");
                }
            }
            pending_enum_read_.reset();
        }
        if (pending_enum_write_) {
            const auto &fields = pending_enum_write_->owner->enum_fields;
            const auto field = fields.find(pending_enum_write_->field);
            if (field == fields.end() || !same_enum_value(field->second, pending_enum_write_->value)) {
                refuse("choice SET_FIELD value drift");
            }
            pending_enum_write_.reset();
        }
        if (pending_write_) {
            const auto child = pending_write_->owner->struct_fields.find(pending_write_->field);
""")
    replace("observe_enum_fields_through_record_alias", """            } else if (const auto child_layout = record_type(layouts_, type)) {
""", """            } else if (enum_type(enums_, type)) {
                const auto &owner = std::get<ny::StructValue>(stack.back());
                pending_enum_read_ = text_read_observation{stack.size(), owner.data, args[0]};
            } else if (const auto child_layout = record_type(layouts_, type)) {
""")
    replace("guard_and_bound_enum_stores", """                stored_text_bytes_ += text->size();
            } else {
                const auto expected = record_type(layouts_, type);
""", """                stored_text_bytes_ += text->size();
            } else if (const auto choice_layout = enum_type(enums_, type)) {
                const auto *choice = std::get_if<ny::EnumValue>(&stack.back());
                if (!choice || !enum_shape_matches(*choice, enums_[*choice_layout])) {
                    refuse("SET_FIELD choice nominal or payload mismatch");
                }
                for (const auto &payload : choice->payloads) {
                    if (const auto *text = std::get_if<std::string>(&payload)) {
                        if (text->size() > maximum_record_text_bytes - stored_text_bytes_) {
                            refuse("record choice text storage limit");
                        }
                        stored_text_bytes_ += text->size();
                    }
                }
                const auto &owner = std::get<ny::StructValue>(stack[stack.size() - 2]);
                pending_enum_write_ = enum_write_observation{owner.data, args[0], *choice};
            } else {
                const auto expected = record_type(layouts_, type);
""")
    replace("validate_choice_fields_in_actual_record_storage", """        if (!data.array_fields.empty() || !data.double_fields.empty() ||
            !data.enum_fields.empty() || !data.anything_fields.empty()) {
            refuse("record identity/type drift");
        }
""", """        if (!data.array_fields.empty() || !data.double_fields.empty() || !data.anything_fields.empty()) {
            refuse("record identity/type drift");
        }
        for (const auto &field : data.enum_fields) {
            const auto declared = layout.fields.find(field.first);
            const auto expected = declared == layout.fields.end() ? std::nullopt : enum_type(enums_, declared->second);
            if (!expected || !enum_shape_matches(field.second, enums_[*expected])) {
                refuse("stored choice field does not match its declared enum");
            }
            check_payload_records(field.second);
        }
""")
    replace("check_allocated_record_payload_provenance", """    std::optional<std::size_t> check_identity(const ny::Value &value) const {
        const auto *record = std::get_if<ny::StructValue>(&value);
""", """    void check_payload_records(const ny::EnumValue &choice) const {
        for (const auto &payload : choice.payloads) {
            if (const auto *record = std::get_if<ny::StructValue>(&payload)) {
                view_identity(*record);
            }
        }
    }
    std::optional<std::size_t> check_identity(const ny::Value &value) const {
        if (const auto *choice = std::get_if<ny::EnumValue>(&value)) {
            check_payload_records(*choice);
        }
        const auto *record = std::get_if<ny::StructValue>(&value);
""")
    replace("retain_choice_record_observer_state", """    const std::vector<record_layout> &layouts_;
    const std::vector<function_range> &functions_;
""", """    const std::vector<record_layout> &layouts_;
    const std::vector<enum_layout> &enums_;
    const std::vector<function_range> &functions_;
""")
    replace("retain_choice_field_boundaries", "    std::optional<text_read_observation> pending_text_read_;\n",
            "    std::optional<text_read_observation> pending_text_read_;\n"
            "    std::optional<text_read_observation> pending_enum_read_;\n"
            "    std::optional<enum_write_observation> pending_enum_write_;\n")
    replace("guard_new_variant_runtime_payload_kind", """                (stack.empty() || !std::holds_alternative<std::int64_t>(stack.back()))) {
                refuse("NEW_VARIANT requires i64 payload");
""", """                (stack.empty() || !enum_payload_matches(stack.back(), args[3]))) {
                refuse(args[3] == "i64" ? "NEW_VARIANT requires i64 payload" : "NEW_VARIANT choice payload type mismatch");
""")
    replace("require_exact_choice_variant_receiver", """                    nominal_base(layouts_[*actual].name) != nominal_base(layouts_[*expected].name)) {
""", """                    ((layouts_[*actual].stdlib_choice || layouts_[*expected].stdlib_choice) ?
                        *actual != *expected : layouts_[*actual].tag_base != layouts_[*expected].tag_base)) {
""")
    replace("typed_unwrap_preserves_observed_pinned_policy", """            } else {
                require_type(stack.back(), args[1]);
            }
            // No exact selected-shape assertion here: the actual VM owns
""", """            } else if (check_value(stack.back()) != enum_type(layouts_, args[1])) {
                refuse("enum receiver/argument/return nominal mismatch");
            }
            // No exact selected-shape assertion here: the actual VM owns
""")
    replace("use_actual_enum_shapes_for_typed_values", """        const auto *variant = layout ? enum_tag(layouts_[*layout], enumeration->variant_name) : nullptr;
        if (!variant || enumeration->payloads.size() != (variant->payload ? 1U : 0U) ||
            (variant->payload && !std::holds_alternative<std::int64_t>(enumeration->payloads[0]))) {
""", """        if (!layout || !enum_shape_matches(*enumeration, layouts_[*layout])) {
""")
    replace("require_actual_enum_in_short_signature", "if (check_value(value) != enum_type(layouts_, type)) {",
            "if (check_value(value) != enum_signature_type(layouts_, type)) {")
    replace("wire_choice_field_observer", "        record_provenance records(layouts, functions);",
            "        record_provenance records(layouts, enum_layouts, functions);")
    replace("account_for_actual_enum_text_copies", """            const auto account_text = [&live_text_bytes](const ny::Value &value) {
                if (const auto *text = std::get_if<std::string>(&value)) {
                    if (text->size() > maximum_live_text_bytes - live_text_bytes) {
                        throw std::runtime_error("reference text probe: live text limit");
                    }
                    live_text_bytes += text->size();
                }
            };
""", """            const auto charge_text = [&live_text_bytes](const std::string &text) {
                if (text.size() > maximum_live_text_bytes - live_text_bytes) {
                    throw std::runtime_error("reference text probe: live text limit");
                }
                live_text_bytes += text.size();
            };
            const auto account_text = [&charge_text](const ny::Value &value) {
                if (const auto *text = std::get_if<std::string>(&value)) {
                    charge_text(*text);
                } else if (const auto *choice = std::get_if<ny::EnumValue>(&value)) {
                    for (const auto &payload : choice->payloads) {
                        if (const auto *text = std::get_if<std::string>(&payload)) {
                            charge_text(*text);
                        }
                    }
                }
            };
""")
    replace("guard_and_observe_decoded_string_equality", """            if (instruction.op == ny::Opcode::STR_CONCAT) {
                const auto &stack = running.getStack();
""", """            switch (instruction.op) {
            case ny::Opcode::CMP_EQ: case ny::Opcode::CMP_NE:
            case ny::Opcode::CMP_LT: case ny::Opcode::CMP_LE:
            case ny::Opcode::CMP_GT: case ny::Opcode::CMP_GE:
                if (stack.size() >= 2) {
                    const auto *left = std::get_if<std::string>(&stack[stack.size() - 2]);
                    const auto *right = std::get_if<std::string>(&stack.back());
                    if (left || right) {
                        if (!left || !right || instruction.op != ny::Opcode::CMP_EQ) {
                            throw std::runtime_error("reference choice probe: text comparison requires two texts and CMP_EQ");
                        }
                        pending_text_equality = *left == *right;
                    }
                }
                break;
            default:
                break;
            }
            if (instruction.op == ny::Opcode::STR_CONCAT) {
                const auto &stack = running.getStack();
""")
    replace("wire_equality_observer", """        vm.setControlCallback([&steps, &computed_text_bytes, &array_literals,
                               &array_elements, &array_text_bytes, &provenance, &records, &enumerations, &globals, &floats, &output](ny::VM &running) {
            guard_classic_console(output);
""", """        std::optional<std::int64_t> pending_text_equality;
        const auto observe_text_equality = [&pending_text_equality](const ny::VM &running) {
            if (pending_text_equality) {
                const auto &stack = running.getStack();
                const auto *actual = stack.empty() ? nullptr : std::get_if<std::int64_t>(&stack.back());
                if (!actual || *actual != *pending_text_equality) {
                    throw std::runtime_error("reference choice probe: decoded text equality drift");
                }
                pending_text_equality.reset();
            }
        };
        vm.setControlCallback([&steps, &computed_text_bytes, &array_literals,
                               &array_elements, &array_text_bytes, &provenance, &records, &enumerations,
                               &globals, &floats, &output, &pending_text_equality, &observe_text_equality](ny::VM &running) {
            guard_classic_console(output);
            observe_text_equality(running);
""")
    replace("check_final_equality_boundary", "        vm.execute();\n        records.observed(vm);",
            "        vm.execute();\n        observe_text_equality(vm);\n        records.observed(vm);")
    return source, changes


def generate():
    parent_path = Path(__file__).resolve().with_name("program_disjoint_classes_reference.py")
    parent_bytes = parent_path.read_bytes()
    if digest(parent_bytes) != parent_adapter_sha256:
        raise ValueError("profile-19 reference adapter identity changed")
    spec = importlib.util.spec_from_file_location("pinned_disjoint_classes_reference", parent_path)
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
        "strategy": "exact_pinned_source_with_choice_payload_and_record_guards",
        **provenance, "adapter_source": record(adapter, adapter.read_bytes()),
        "generated_source": record(output, generated),
        "edition_bytes_rewritten": False, "prior_source_modified": False,
        "reference_execution": "Pinned parser and VM; observe choice storage, nominal identities and decoded CMP_EQ",
        "choice_scope": {"wrappers": ["Option", "Result"], "payloads": ["i64", "text", "plain record"],
                         "nesting": 1, "record_text_store_bytes": 16 * 1024 * 1024},
        "host_differences": ["unset record field reads zero", "unwrap reads actual payload regardless of type operand"],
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
