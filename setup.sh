#!/bin/sh
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
set -eu
cd -P -- "$(dirname -- "$0")"
scanner=no
components=no
formatter=no
while [ "$#" -gt 0 ]; do
    case $1 in
        --name) [ "${2:-}" = anomalous ] || { echo "Expected --name anomalous" >&2; exit 2; }; shift ;;
        --debug) set -x ;;
        --components) components=yes ;;
        --scanner) scanner=yes ;;
        --formatter) formatter=yes ;;
        --tools) scanner=yes; formatter=yes ;;
        *) echo "Usage: ./setup.sh [--name anomalous] [--components] [--scanner|--formatter|--tools] [--debug]" >&2; exit 2 ;;
    esac
    shift
done
for path in .execute .execute/djinn-hoard .execute/djinn .execute/djinn/code .execute/djinn/code/scripts; do
    [ -d "$path" ] && [ ! -L "$path" ] || { echo "Restore $path from Git" >&2; exit 1; }
done
for area in djinn-void djinn-runtime djinn-runtime/logs djinn-runtime/audits djinn-runtime/warehouse djinn-runtime/tools; do
    [ ! -L ".execute/$area" ] || { echo "Refusing linked directory $area" >&2; exit 1; }
    mkdir -p ".execute/$area"
done
[ ! -L .execute/djinn.an ] || { echo "Refusing linked Djinn bundle" >&2; exit 1; }
if [ ! -x .execute/djinn.an ]; then
    sh .execute/djinn/code/scripts/build.sh
fi
sha256sum --check .execute/djinn.sha256
./djinn inspect
if [ "$components" = yes ]; then
    python3 -I -B tools/source_units.py init --components
else
    python3 -I -B tools/source_units.py init
fi
if [ "$scanner" = yes ] || [ "$formatter" = yes ]; then
    tools=.execute/djinn-runtime/tools
    work=$(mktemp -d "$tools/install.XXXXXXXX")
    trap 'rm -rf -- "$work"' EXIT
    trap 'exit 1' HUP INT TERM
    if [ "$scanner" = yes ]; then
        curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
            https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz \
            --output "$work/scanner.tar.gz"
        printf '%s  %s\n' 551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb "$work/scanner.tar.gz" | sha256sum --check -
        tar -xzf "$work/scanner.tar.gz" -C "$work" gitleaks
        mv -fT "$work/gitleaks" "$tools/gitleaks"
        "$tools/gitleaks" version
    fi
    if [ "$formatter" = yes ]; then
        printf '%s\n' 'ruff==0.14.10 --hash=sha256:59aabd2e2c4fd614d2862e7939c34a532c04f1084476d6833dddef4afab87e9f' >"$work/requirements.txt"
        python3 -m pip install --disable-pip-version-check --no-deps --only-binary=:all: \
            --require-hashes --target "$work/format" -r "$work/requirements.txt"
        mv -fT "$work/format/bin/ruff" "$tools/ruff"
        "$tools/ruff" --version
    fi
fi
