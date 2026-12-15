#!/usr/bin/env python3
"""Generate the bounded cross-language oracle using the pinned NIL parser and VM."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path


parent_adapter_sha256 = "9f22a00b8c618e59c7f2527c63df8e0c71ee0df54189d19a4f5ffef9be509911"
parent_generated_sha256 = "cd4c49ee93b36a23ed5d2358ac68aad99178f7261948af5c3c0cbb7d364c4b4b"


def digest(data):
    return sha256(data).hexdigest()


def record(path, data):
    return {"path": str(path), "bytes": len(data), "sha256": digest(data)}


def adapt(source):
    if digest(source) != parent_generated_sha256:
        raise ValueError("profile-16 generated reference identity changed")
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

    class_start = source.index(b"    bool concrete_class;\n")
    class_end = source.index(b"std::vector<record_layout> guard_record_layouts(", class_start)
    replace("guard_class_metadata", source[class_start:class_end].decode(), """    bool concrete_class;
    std::string direct_base;
};

[[noreturn]] void refuse_class(const char *message) {
    throw std::runtime_error(std::string("reference cross-language probe: ") + message);
}

using class_schema = std::vector<std::pair<std::string, std::string>>;

const class_schema &class_fields(const ny::nil_module &module, const std::string &name) {
    const auto found = std::find_if(module.structs.begin(), module.structs.end(),
        [&name](const auto &schema) { return schema.name == name; });
    if (found == module.structs.end()) {
        refuse_class("class layout missing");
    }
    return found->fields;
}

void guard_classes(const ny::nil_module &module, const std::vector<ny::Instruction> &program) {
    const auto *vm_metadata = program.empty() ? nullptr : program.front().module_metadata.get();
    if (module.classes.size() > 64 ||
        module.classes.size() != (vm_metadata ? vm_metadata->classes.size() : 0)) {
        refuse_class("class count mismatch or limit");
    }
    std::unordered_set<std::string> classes;
    std::size_t method_count = 0;
    for (const auto &klass : module.classes) {
        if (!qualified_name(klass.name) || klass.is_abstract || !klass.annotations.empty() ||
            !classes.insert(klass.name).second || klass.bases.size() > 1 ||
            klass.methods.size() > 64 - method_count) {
            refuse_class("unsupported concrete class declaration");
        }
        method_count += klass.methods.size();
        const auto *vm_class = ny::find_nil_class(*vm_metadata, klass.name);
        const auto &fields = class_fields(module, klass.name);
        if (!vm_class || vm_class->is_abstract || !vm_class->annotations.empty() ||
            vm_class->bases != klass.bases || vm_class->methods.size() != klass.methods.size() ||
            class_fields(*vm_metadata, klass.name) != fields) {
            refuse_class("VM class metadata mismatch");
        }
        if (!klass.bases.empty()) {
            const auto &base_name = klass.bases.front();
            const auto *base = ny::find_nil_class(module, base_name);
            if (!base || base->name == klass.name || !base->bases.empty()) {
                refuse_class("single root base required");
            }
            for (const auto &field : class_fields(module, base_name)) {
                if (std::find(fields.begin(), fields.end(), field) == fields.end()) {
                    refuse_class("derived layout does not preserve base fields");
                }
            }
        }
        for (std::size_t index = 0; index < klass.methods.size(); ++index) {
            const auto &method = klass.methods[index];
            const auto &vm_method = vm_class->methods[index];
            if (!safe_name(method.name) || !qualified_name(method.implementation) ||
                method.implementation != klass.name + "::" + method.name ||
                method.receiver_type != klass.name || method.parameter_types.size() > 7 ||
                !method.is_virtual || method.is_abstract) {
                refuse_class("unsupported virtual method declaration");
            }
            if (!vm_method.is_virtual || vm_method.is_abstract || vm_method.name != method.name ||
                vm_method.implementation != method.implementation ||
                vm_method.receiver_type != method.receiver_type ||
                vm_method.return_type != method.return_type ||
                vm_method.parameter_types != method.parameter_types) {
                refuse_class("VM method metadata mismatch");
            }
        }
    }
}

""")
    replace("class_graph_guard", "    const auto classes = guard_empty_classes(module, program);\n",
            "    guard_classes(module, program);\n")
    replace("record_base_metadata", "        record_layout layout{schema.name, {}, classes.count(schema.name) == 1};\n",
            """        const auto *klass = ny::find_nil_class(module, schema.name);
        record_layout layout{schema.name, {}, klass != nullptr,
                             klass && !klass->bases.empty() ? klass->bases.front() : std::string{}};
""")
    replace("bounded_class_op_shapes", "    case Opcode::CALL:\n        return args.size() == 2 && local_name(args[0]) && argument_count(args[1]).has_value();\n",
            """    case Opcode::CALL:
        return args.size() == 2 && local_name(args[0]) && argument_count(args[1]).has_value();
    case Opcode::CLASS_UPCAST:
        return args.size() == 1 && qualified_name(args[0]);
    case Opcode::CALL_METHOD:
        return args.size() == 3 && qualified_name(args[0]) && safe_name(args[1]) &&
               argument_count(args[2]) && *argument_count(args[2]) != 0;
""")
    replace("method_names_from_metadata", "    std::vector<function_range> functions;\n    std::unordered_map<std::string, std::size_t> arities;\n",
            """    std::unordered_set<std::string> method_implementations;
    for (const auto &klass : module.classes) {
        for (const auto &method : klass.methods) {
            method_implementations.insert(method.implementation);
        }
    }
    std::vector<function_range> functions;
    std::unordered_map<std::string, std::size_t> arities;
""")
    replace("only_declared_method_implementations_qualified", "            entry.args.size() != 1 || !safe_name(entry.args[0]) ||\n",
            """            entry.args.size() != 1 ||
            (!safe_name(entry.args[0]) && method_implementations.count(entry.args[0]) != 1) ||
""")
    replace("guard_all_class_op_sites", "            } else if (instruction.op == Opcode::NEW_STRUCT && !record_type(layouts, args[0])) {\n",
            """            } else if (instruction.op == Opcode::CLASS_UPCAST) {
                if (!ny::find_nil_class(module, args[0])) {
                    refuse_class("CLASS_UPCAST has an unknown class");
                }
            } else if (instruction.op == Opcode::CALL_METHOD) {
                const auto slot = ny::resolve_nil_class_method(module, args[0], args[1]);
                if (!slot.method || *argument_count(args[2]) != slot.method->parameter_types.size() + 1) {
                    refuse_class("CALL_METHOD has an unknown slot or incorrect arity");
                }
            } else if (instruction.op == Opcode::NEW_STRUCT && !record_type(layouts, args[0])) {
""")
    replace("implementation_function_signatures", "    return functions;\n}\n\nstd::unordered_set<std::string> guard_global_names(",
            """    for (const auto &klass : module.classes) {
        for (const auto &method : klass.methods) {
            const auto found = std::find_if(functions.begin(), functions.end(),
                [&method](const auto &function) { return function.name == method.implementation; });
            if (found == functions.end() || found->parameters != method.parameter_types.size() + 1 ||
                found->return_type != method.return_type || found->parameter_types.front() != klass.name ||
                !std::equal(method.parameter_types.begin(), method.parameter_types.end(),
                            found->parameter_types.begin() + 1)) {
                refuse_class("method implementation signature mismatch");
            }
        }
    }
    return functions;
}

std::unordered_set<std::string> guard_global_names(""")
    replace("class_observer_state", """public:
    callable_provenance(const std::vector<function_range> &functions,
                        indexed_storage_observer &storage)
        : functions_(functions), storage_(storage) {}
""", """    struct pending_class_view {
        std::size_t stack_index;
        std::shared_ptr<ny::StructData> identity;
        std::string dynamic_type;
        std::string static_view;
    };

public:
    callable_provenance(const std::vector<function_range> &functions,
                        const ny::nil_module &module, indexed_storage_observer &storage)
        : functions_(functions), module_(module), storage_(storage) {}
""")
    replace("observe_actual_vm_view_change", "    bool before(ny::VM &running) {\n        dispatched_target_.reset();\n",
            """    bool before(ny::VM &running) {
        observe_class_view(running.getStack());
        dispatched_target_.reset();
""")
    replace("reuse_method_call_frame_observer", """                if (functions_[*target].parameters != count) {
                    refuse("callable arity mismatch");
                }
                if (depth == maximum_frames) {
                    refuse("frame limit");
                }
                // VM pushFrame leaves the arguments on the shared stack for
                // the callee's explicit STORE_LOCAL prologue.
                dispatched_target_ = target;
                entering_ = pending_call{*target, count};
""", """                expect_call(*target, count, depth);
""")
    replace("guard_class_transition_and_method_dispatch", """            return console_builtin(args[0]);
        }
        case Opcode::RET:
""", """            return console_builtin(args[0]);
        }
        case Opcode::CLASS_UPCAST: {
            require_noncallable(1);
            const auto index = actual.size() - 1;
            const auto *object = std::get_if<ny::StructValue>(&actual[index]);
            if (!object || !ny::nil_class_assignable(module_, args[0], object->static_class_view) ||
                !ny::nil_class_assignable(module_, object->static_class_view, object->type_name)) {
                refuse_class("invalid CLASS_UPCAST source view");
            }
            expect_class_view(*object, index, args[0]);
            break;
        }
        case Opcode::CALL_METHOD: {
            const auto count = *argument_count(args[2]);
            require_noncallable(count);
            const auto index = actual.size() - count;
            const auto *object = std::get_if<ny::StructValue>(&actual[index]);
            if (!object || object->static_class_view != args[0] ||
                !ny::nil_class_assignable(module_, args[0], object->type_name)) {
                refuse_class("CALL_METHOD receiver lacks the exact static view");
            }
            const auto target = ny::resolve_nil_class_method(module_, object->type_name, args[1]);
            if (!target.method || target.method->parameter_types.size() + 1 != count) {
                refuse_class("CALL_METHOD receiver has no approved implementation");
            }
            expect_call(find_function(target.method->implementation), count, depth);
            expect_class_view(*object, index, target.method->receiver_type);
            break;
        }
        case Opcode::RET:
""")
    replace("check_vm_call_and_view_observations", """    std::size_t find_function(const std::string &name) const {
""", """    void expect_call(std::size_t target, std::size_t count, std::size_t depth) {
        if (functions_[target].parameters != count) {
            refuse("callable arity mismatch");
        }
        if (depth == maximum_frames) {
            refuse("frame limit");
        }
        // The pinned VM leaves arguments on the stack for callee STORE_LOCALs.
        dispatched_target_ = target;
        entering_ = pending_call{target, count};
    }
    void expect_class_view(const ny::StructValue &object, std::size_t index, const std::string &view) {
        class_view_ = pending_class_view{index, object.data, object.type_name, view};
    }
    void observe_class_view(const std::vector<ny::Value> &stack) {
        if (!class_view_) {
            return;
        }
        const auto &expected = *class_view_;
        const auto *actual = expected.stack_index < stack.size() ?
            std::get_if<ny::StructValue>(&stack[expected.stack_index]) : nullptr;
        if (!actual || !actual->data || actual->data != expected.identity ||
            actual->type_name != expected.dynamic_type || actual->static_class_view != expected.static_view) {
            refuse_class("pinned VM class view, dynamic type, or storage identity drift");
        }
        class_view_.reset();
    }
    std::size_t find_function(const std::string &name) const {
""")
    replace("wire_class_call_observer", "    indexed_storage_observer &storage_;\n    std::vector<tag> stack_;",
            """    const ny::nil_module &module_;
    indexed_storage_observer &storage_;
    std::optional<pending_class_view> class_view_;
    std::vector<tag> stack_;""")
    replace("connect_class_metadata_to_observer", "        callable_provenance provenance(functions, storage);\n",
            "        callable_provenance provenance(functions, *declarations, storage);\n")
    replace("verify_root_or_direct_base_view", "    const bool valid_view = layout.concrete_class ? record.static_class_view == layout.name :\n                                                        record.static_class_view.empty();",
            """    const bool valid_view = layout.concrete_class
            ? record.static_class_view == layout.name ||
                (!layout.direct_base.empty() && record.static_class_view == layout.direct_base)
            : record.static_class_view.empty();""")
    replace("type_check_class_views_and_record_identity", """    std::optional<std::size_t> check_identity(const ny::Value &value) const {
        const auto *record = std::get_if<ny::StructValue>(&value);
        return record ? std::optional<std::size_t>(registered_identity(*record)) : std::nullopt;
    }
""", """    std::size_t view_identity(const ny::StructValue &record) const {
        const auto dynamic = registered_identity(record);
        return record.static_class_view.empty() ? dynamic : *record_type(layouts_, record.static_class_view);
    }
    std::optional<std::size_t> check_identity(const ny::Value &value) const {
        const auto *record = std::get_if<ny::StructValue>(&value);
        return record ? std::optional<std::size_t>(view_identity(*record)) : std::nullopt;
    }
""")
    replace("nested_read_uses_class_view", "registered_identity(*child) != pending_read_->layout",
            "view_identity(*child) != pending_read_->layout")
    replace("nested_write_uses_class_view", "registered_identity(*child->second) != pending_write_->layout",
            "view_identity(*child->second) != pending_write_->layout")
    replace("nested_stored_view_matches_field", "registered_identity(*field.second) != record_type(layouts_, expected->second)",
            "view_identity(*field.second) != record_type(layouts_, expected->second)")
    replace("inspect_method_record_arguments_after_receiver", """        case Opcode::CALL:
            if (target) {
                const auto &types = functions_[*target].parameter_types;
                require(types.size());
                for (std::size_t index = 0; index < types.size(); ++index) {
                    require_type(stack[stack.size() - types.size() + index], types[index]);
                }
            } else {
                reject_records(stack, *argument_count(args[1]));
""", """        case Opcode::CALL_METHOD:
        case Opcode::CALL:
            if (target) {
                const auto &types = functions_[*target].parameter_types;
                require(types.size());
                // The class observer checks the receiver before dispatch and
                // the VM's rebinding afterwards. Check all remaining arguments.
                const std::size_t first = instruction.op == Opcode::CALL_METHOD ? 1 : 0;
                for (std::size_t index = first; index < types.size(); ++index) {
                    require_type(stack[stack.size() - types.size() + index], types[index]);
                }
            } else {
                reject_records(stack, *argument_count(args[1]));
""")
    for monitor, end in (("enum_provenance", "class bounded_output"),
                         ("floating_observer", "int main(")):
        start = source.index(f"class {monitor} {{".encode())
        finish = source.index(end.encode(), start)
        fragment = source[start:finish].decode()
        call = "        case Opcode::CALL:\n"
        if fragment.count(call) != 1:
            raise ValueError("non-unique call observer: " + monitor)
        replace("method_arguments_" + monitor, fragment,
                fragment.replace(call, "        case Opcode::CALL_METHOD:\n" + call))
    return source, changes


def generate():
    parent_path = Path(__file__).resolve().with_name("program_cross_book_reference.py")
    parent_bytes = parent_path.read_bytes()
    if digest(parent_bytes) != parent_adapter_sha256:
        raise ValueError("profile-16 reference adapter identity changed")
    spec = importlib.util.spec_from_file_location("pinned_cross_book_reference", parent_path)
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
        "strategy": "exact_pinned_source_with_bounded_class_dispatch_guards",
        **provenance, "adapter_source": record(adapter, adapter.read_bytes()),
        "generated_source": record(output, generated),
        "edition_bytes_rewritten": False,
        "prior_source_modified": False,
        "reference_execution": "Pinned parser and VM; observe actual receiver storage, views and entered frame",
        "class_scope": {"classes": 64, "direct_root_bases_per_class": 1,
                         "virtual_concrete_methods": 64, "explicit_parameters": 7},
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
