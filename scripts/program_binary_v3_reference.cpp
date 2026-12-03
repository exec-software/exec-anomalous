#include "nil_loader.hpp"

#include <fstream>
#include <iomanip>
#include <iostream>
#include <map>
#include <set>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

namespace {

using operands = std::vector<std::string>;
using interop_site = std::pair<std::string, std::string>;

bool reserved(const std::string &argument) {
    return argument.rfind("@intrinsic", 0) == 0 || argument.rfind("@interop", 0) == 0;
}

void report_signatures(const char *name, const std::map<operands, std::size_t> &signatures) {
    for (const auto &[arguments, count] : signatures) {
        std::cout << name << '\t' << count;
        for (const auto &argument : arguments) {
            std::cout << '\t' << std::quoted(argument);
        }
        std::cout << '\n';
    }
}

void report_types(const ny::nil_module &module) {
    for (const auto &structure : module.structs) {
        std::cout << "struct_decl\t" << std::quoted(structure.name) << '\n';
        for (const auto &[field, type] : structure.fields) {
            std::cout << "struct_field\t" << std::quoted(structure.name)
                      << '\t' << std::quoted(field) << '\t' << std::quoted(type) << '\n';
        }
        for (const auto &annotation : structure.annotations) {
            std::cout << "type_annotation\t" << std::quoted(structure.name)
                      << '\t' << std::quoted(annotation) << '\n';
        }
    }
    for (const auto &enumeration : module.enums) {
        std::cout << "enum_decl\t" << std::quoted(enumeration.name) << '\n';
        for (const auto &variant : enumeration.variants) {
            std::cout << "enum_variant\t" << std::quoted(enumeration.name)
                      << '\t' << std::quoted(variant.name)
                      << '\t' << std::quoted(variant.associated_type) << '\n';
        }
        for (const auto &annotation : enumeration.annotations) {
            std::cout << "type_annotation\t" << std::quoted(enumeration.name)
                      << '\t' << std::quoted(annotation) << '\n';
        }
    }
}

void inspect(const std::string &path) {
    std::ifstream flat_input(path, std::ios::binary);
    std::ifstream module_input(path, std::ios::binary);
    if (!flat_input || !module_input) {
        throw std::runtime_error("could not open " + path);
    }
    // Both SDK readers parse metadata and instructions without dispatch.
    std::unordered_map<std::string, ny::Value> constants;
    const auto flat = ny::parseBinaryProgram(flat_input, constants);
    const auto module = ny::parseBinaryNilModule(module_input);

    std::map<std::string, std::size_t> opcode_counts;
    std::map<interop_site, std::size_t> flat_interop;
    std::map<interop_site, std::size_t> module_interop;
    std::map<operands, std::size_t> signatures;
    std::map<operands, std::size_t> callable_dispatches;
    std::map<std::string, std::size_t> reserved_operands;
    std::map<std::string, std::size_t> direct_calls;
    std::size_t flat_entries = 0;
    std::size_t flat_exits = 0;
    std::size_t body_count = 0;
    std::size_t context_annotations = 0;

    for (const auto &instruction : flat) {
        flat_entries += instruction.is_function_entry;
        flat_exits += instruction.is_function_end;
        if (instruction.op == ny::Opcode::INTEROP_CALL) {
            ++flat_interop[{instruction.args.at(0), instruction.args.at(1)}];
        }
    }

    std::set<std::string> function_names;
    for (const auto &function : module->functions) {
        function_names.insert(function.name);
        for (const auto &annotation : function.annotations) {
            context_annotations += annotation.rfind("@ai_context", 0) == 0;
        }
        for (const auto &instruction : function.body) {
            ++body_count;
            ++opcode_counts[instruction.opname];
            const auto &args = instruction.args;
            if (instruction.opname == "INTEROP_CALL") {
                ++module_interop[{args.at(0), args.at(1)}];
                ++signatures[args];
            }
            if (instruction.opname == "CALL") {
                ++direct_calls[args.at(0)];
            }
            if ((instruction.opname == "CALL" || instruction.opname == "PUSH_FN_PTR") && reserved(args.at(0))) {
                ++callable_dispatches[args];
            }
            for (const auto &argument : args) {
                if (reserved(argument)) {
                    ++reserved_operands[argument];
                }
            }
        }
    }

    if (flat_entries != module->functions.size() || flat_entries != flat_exits
        || flat.size() != body_count + 3 * flat_entries || flat_interop != module_interop
        || constants.size() != module->string_constants.size()) {
        throw std::runtime_error("flat and structured parser inventories differ for " + path);
    }

    std::size_t interop_sites = 0;
    for (const auto &[target, count] : flat_interop) {
        interop_sites += count;
    }
    std::cout << "artifact\t" << std::quoted(path) << '\n'
              << "module\t" << std::quoted(module->module_name) << '\n'
              << "functions\t" << flat_entries << '\n'
              << "encoded_instructions\t" << body_count << '\n'
              << "flattened_instructions\t" << flat.size() << '\n'
              << "string_constants\t" << constants.size() << '\n'
              << "structs\t" << module->structs.size() << '\n'
              << "classes\t" << module->classes.size() << '\n'
              << "enums\t" << module->enums.size() << '\n'
              << "ai_context_annotations\t" << context_annotations << '\n'
              << "direct_interop_sites\t" << interop_sites << '\n'
              << "unique_direct_interop_targets\t" << flat_interop.size() << '\n'
              << "unique_direct_call_signatures\t" << signatures.size() << '\n'
              << "unique_reserved_dispatch_operands\t" << reserved_operands.size() << '\n'
              << "unique_callable_dispatches\t" << callable_dispatches.size() << '\n';
    for (const auto &[opcode, count] : opcode_counts) {
        std::cout << "opcode\t" << count << '\t' << opcode << '\n';
    }
    for (const auto &[target, count] : flat_interop) {
        std::cout << "interop\t" << count << '\t' << std::quoted(target.first)
                  << '\t' << std::quoted(target.second) << '\n';
    }
    report_signatures("interop_signature", signatures);
    report_signatures("callable_dispatch", callable_dispatches);
    for (const auto &[argument, count] : reserved_operands) {
        std::cout << "reserved_dispatch_operand\t" << count << '\t'
                  << std::quoted(argument) << '\n';
    }
    for (const auto &[target, count] : direct_calls) {
        if (function_names.count(target) == 0) {
            std::cout << "call_target_outside_function_table\t" << count
                      << '\t' << std::quoted(target) << '\n';
        }
    }
    report_types(*module);
    std::size_t function_annotations = 0;
    for (const auto &function : module->functions) {
        for (const auto &annotation : function.annotations) {
            std::cout << "function_annotation\t" << std::quoted(function.name)
                      << '\t' << std::quoted(annotation) << '\n';
            ++function_annotations;
        }
    }
    std::cout << "function_annotations\t" << function_annotations << '\n';
}

} // namespace

int main(int argc, char **argv) {
    if (argc != 2) {
        std::cerr << "Usage: program_binary_v3_reference BINARY.nil\n";
        return 2;
    }
    try {
        inspect(argv[1]);
    } catch (const std::exception &failure) {
        std::cerr << failure.what() << '\n';
        return 1;
    }
}
