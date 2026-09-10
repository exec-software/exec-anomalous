#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
eidolon_root="$(cd "${script_dir}/.." && pwd -P)"
anomalous_root="$(cd "${eidolon_root}/.." && pwd -P)"
ny_repo_dir="${NY_REPO_DIR:-${anomalous_root}/../exec-ny}"

if [[ ! -x "${ny_repo_dir}/scripts/build-sdk.sh" ]]; then
    printf 'Ny SDK builder is missing or not executable: %s\n' \
        "${ny_repo_dir}/scripts/build-sdk.sh" >&2
    exit 2
fi

NY_SDK_DIR="${eidolon_root}/sdk" \
NY_SDK_STORE_DIR="${eidolon_root}/.sdk" \
    "${ny_repo_dir}/scripts/build-sdk.sh"

sdk_dir="${eidolon_root}/sdk"
if [[ ! -L "${sdk_dir}" || ! -d "${sdk_dir}" ]]; then
    printf 'Ny SDK activation is not a live symlink: %s\n' "${sdk_dir}" >&2
    exit 2
fi

required_tools=(
    nycompiler
    nyinterpreter
    nyassembler
    nylinker
    nylsp
    nydebugger
    nyschema
    nyagent
)

for tool in "${required_tools[@]}"; do
    if [[ ! -x "${sdk_dir}/${tool}" ]]; then
        printf 'Ny SDK root tool is missing or not executable: %s\n' "${tool}" >&2
        exit 2
    fi
done

for directory in nylib nystd docs; do
    if [[ ! -d "${sdk_dir}/${directory}" ]]; then
        printf 'Ny SDK directory is missing: %s\n' "${directory}" >&2
        exit 2
    fi
done

if [[ ! -f "${sdk_dir}/manifest.json" ]]; then
    printf 'Ny SDK manifest is missing\n' >&2
    exit 2
fi
if [[ -e "${sdk_dir}/bin" ]]; then
    printf 'Ny SDK has a forbidden bin/ indirection\n' >&2
    exit 2
fi
retired_runtime_name="ny""vm"
if find -L "${sdk_dir}" -type f -name "${retired_runtime_name}*" -print -quit | grep -q .; then
    printf 'Ny SDK contains a retired runtime alias\n' >&2
    exit 2
fi

while IFS= read -r -d '' source; do
    relative="${source#"${sdk_dir}/nystd/"}"
    binary="${sdk_dir}/nylib/${relative%.ny}.nil"
    if [[ ! -f "${binary}" ]]; then
        printf 'Ny SDK has no compiled module for %s\n' "${relative}" >&2
        exit 2
    fi
done < <(find -L "${sdk_dir}/nystd" -type f -name '*.ny' -print0)

python3 "${ny_repo_dir}/scripts/validate-sdk.py" "${sdk_dir}"
printf 'Eidolon Ny SDK refreshed at %s\n' "${sdk_dir}"
