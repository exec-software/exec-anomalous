#!/usr/bin/env python3
"""Build an Android API 35 CLI and check the inert host plans without running it.

Set ANDROID_NDK_HOME to the NDK root. For process checks also set
ANOMALOUS_ANDROID_RUNTIME to a directory containing linker64, libc.so and libdl.so.
All test inputs and reports are temporary. No host runtime is substituted.
"""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

tools = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(tools))
from verify_linux_process import check_disjoint, check_image, check_stack, read_bounded, require

guest_path = b'/data/local/tmp/anomalous-hello'
linker_path = '/system/bin/linker64'


def inspect(kind, *arguments, reject=False):
    result = subprocess.run(['cargo', 'xtask', f'android-{kind}-inspect', *arguments],
                            cwd=tools.parent, capture_output=True, text=True)
    if reject:
        require(result.returncode == 1 and 'xtask: ' in result.stderr and
                'owns the shared build artifacts' not in result.stderr and not result.stdout,
                f'expected {kind} rejection for {arguments}: {result.stderr}')
        if kind == 'process':
            require(not os.path.lexists(arguments[-1]), 'rejected plan published an output')
        return result.stderr
    require(result.returncode == 0, result.stderr)
    report = json.loads(result.stdout if kind == 'image' else
                        (arguments[-1] / 'report.json').read_text())
    require(report['scope'] == f'host-only-inert-android-{kind}-plan' and
            report['executed'] is False and report['admitted'] is False and
            report['api_level'] == 35, 'inert API 35 Android report')
    return report


def check_program(program):
    report = inspect('image', program)
    require(report['interpreter'] == linker_path and
            sorted(report['needed']) == ['libc.so', 'libdl.so'], 'Bionic dependencies')
    image = report['image']
    require(image['elf_type'] == 'ET_DYN' and image['role'] == 'executable' and
            image['interpreter_hex'] == linker_path.encode().hex(), 'Android PIE')
    check_image(image, program)


def changed(source, output, original, replacement):
    data = read_bounded(source, 512 * 1024 * 1024)
    require(len(original) == len(replacement) and data.count(original) == 1,
            f'expected one fixed-width field {original!r} in {source}')
    output.write_bytes(data.replace(original, replacement))
    return output


def check_process(directory, program, runtime, invalid):
    linker, libc, libdl = [runtime / name for name in ('linker64', 'libc.so', 'libdl.so')]
    random = directory / 'random.bin'
    random.write_bytes(bytes(range(16)))
    output = directory / 'plan'
    inputs = [program, linker, libc, libdl, random]
    report = inspect('process', *inputs, output)
    require(report['argv_hex'] == [guest_path.hex()] and report['envp_hex'] == [],
            'guest path and empty environment')
    ranges = [(report['stack']['base'], report['stack']['end'])]
    for name, path in zip(('program', 'interpreter', 'libc', 'libdl'), inputs):
        image = report[name]
        role = 'executable' if name in ('program', 'interpreter') else 'shared-object'
        require(image['role'] == role and image['elf_type'] == 'ET_DYN', f'{name} role')
        check_image(image, path)
        ranges.extend(tuple(load['mapped']) for load in image['loads'])
    check_disjoint(ranges)
    check_stack(report, read_bounded(output / 'stack.bin', 65536), random.read_bytes(), guest_path)

    # One byte over the residual budget must fail before reading the sparse
    # file or interpreting any library metadata.
    budget = 512 * 1024 * 1024 - sum(path.stat().st_size for path in inputs[:3])
    oversized = directory / 'oversized'
    with oversized.open('xb') as stream:
        stream.truncate(budget + 1)
    reason = inspect('process', *inputs[:3], oversized, random, directory / 'rejected', reject=True)
    require(f'{budget}-byte inspection budget' in reason, 'aggregate input limit')
    ld_node, c_node, dl_node = report['runtime']
    require(ld_node == {'soname': 'ld-android.so', 'needed': []}
            and c_node['soname'] == 'libc.so'
            and sorted(c_node['needed']) == ['ld-android.so', 'libdl.so']
            and dl_node == {'soname': 'libdl.so', 'needed': ['ld-android.so']},
            'Bionic runtime dependency graph')

    # Reject an otherwise usable ELF in the wrong role and a changed linker
    # SONAME even when the file still has the expected basename.
    altered = changed(linker, directory / 'linker64', b'ld-android.so\0', b'ld-android.sx\0')
    for index, wrong in [(1, program), (1, altered), (2, libdl), (3, libc)]:
        bad = inputs.copy()
        bad[index] = wrong
        inspect('process', *bad, directory / 'rejected', reject=True)
    for wrong in invalid:
        inspect('process', wrong, *inputs[1:], directory / 'rejected', reject=True)
    for count in (15, 17):
        random.write_bytes(bytes(range(count)))
        inspect('process', *inputs, directory / 'rejected', reject=True)


def main():
    if not os.environ.get('ANDROID_NDK_HOME'):
        raise SystemExit('ANDROID_NDK_HOME must point to the NDK root')
    compiler = (Path(os.environ['ANDROID_NDK_HOME']).resolve() /
                'toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android35-clang')
    runtime = os.environ.get('ANOMALOUS_ANDROID_RUNTIME')
    with tempfile.TemporaryDirectory(prefix='anomalous-android-') as temporary:
        directory = Path(temporary)

        def build(name, *flags):
            output = directory / name
            subprocess.run([compiler, '-Os', '-fPIE', '-pie', tools / 'android-ndk/hello.c',
                            *flags, '-o', output], cwd=directory, check=True)
            return output

        program = build('anomalous-hello')
        check_program(program)
        note = struct.pack('<III8sI', 8, 132, 1, b'Android', 35)
        invalid = [
            changed(program, directory / 'bad-note', note,
                    struct.pack('<III8sI', 8, 0xffffffff, 1, b'Android', 35)),
            changed(program, directory / 'bad-interp', b'/system/bin/linker64\0',
                    b'/system/bin/linker63\0'),
            changed(program, directory / 'bad-needed', b'libdl.so\0', b'libdx.so\0'),
            build('missing', '-nodefaultlibs', '-lc'),
            build('extra', '-Wl,--no-as-needed', '-lm'),
        ]
        for wrong in invalid:
            inspect('image', wrong, reject=True)
        print('PASS Android image inspection and malformed input checks')
        if runtime:
            check_process(directory, program, Path(runtime).resolve(), invalid)
            print('PASS Android runtime identities, mappings, startup stack and rejection checks')
        else:
            print('SKIP Android process checks (ANOMALOUS_ANDROID_RUNTIME unset)')


if __name__ == '__main__':
    main()
