#!/usr/bin/env python3
"""Build the self-built Mach-O fixture and check the inert host plan.

No Apple input is used or required: the fixture is written by this project.
When an llvm-readobj is reachable the geometry is additionally compared
against that independent reader, which is what keeps this from checking our
writer only against our own reader. All inputs and reports are temporary.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

tools = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(tools))
from verify_linux_process import require

root = tools.parent


def xtask(*arguments, reject=False):
    result = subprocess.run(['cargo', 'xtask', *arguments],
                            cwd=root, capture_output=True, text=True)
    if reject:
        require(result.returncode == 1 and 'xtask: ' in result.stderr and
                'owns the shared build artifacts' not in result.stderr,
                f'expected a rejection for {arguments}: {result.stderr}')
        return result.stderr
    require(result.returncode == 0, result.stderr)
    return json.loads(result.stdout)


def build(path):
    report = xtask('darwin-fixture-build', str(path))
    require(report['scope'] == 'host-generated-inert-darwin-fixture' and
            report['executed'] is False and report['admitted'] is False and
            report['apple_inputs'] == 0, 'inert fixture report')
    return report


def inspect(path):
    report = xtask('darwin-image-inspect', str(path))
    require(report['scope'] == 'host-only-inert-darwin-image-plan' and
            report['executed'] is False and report['admitted'] is False,
            'inert Darwin image report')
    return report


def find_readobj():
    """Prefer a readobj on PATH; fall back to the NDK's, which ships one."""
    found = shutil.which('llvm-readobj')
    if found:
        return found
    ndk = os.environ.get('ANDROID_NDK_HOME')
    if ndk:
        candidate = Path(ndk) / 'toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readobj'
        if candidate.is_file():
            return str(candidate)
    return None


def compare_with_readobj(readobj, path, report):
    """An independent reader must agree with us field for field."""
    text = subprocess.run([readobj, '--file-headers', '--macho-segment', str(path)],
                          capture_output=True, text=True, check=True).stdout
    require('Magic64' in text and 'X86-64' in text and 'Executable' in text,
            f'independent reader disagreed on the header:\n{text}')
    require(f'NumOfLoadCommands: {3}' in text, 'load command count')
    segments = [line.split(':', 1) for line in text.splitlines() if ':' in line]
    fields = {}
    order = []
    for key, value in segments:
        key, value = key.strip(), value.strip()
        if key == 'Name':
            order.append(value)
            fields[value] = {}
        elif order and key in ('vmaddr', 'vmsize', 'fileoff', 'filesize',
                               'maxprot', 'initprot'):
            fields[order[-1]][key] = value
    require(order == [s['name'] for s in report['segments']],
            f'segment order {order} against {[s["name"] for s in report["segments"]]}')
    for ours in report['segments']:
        theirs = fields[ours['name']]
        require(theirs['vmaddr'] == ours['vmaddr'] and
                theirs['vmsize'] == ours['vmsize'] and
                int(theirs['fileoff']) == ours['fileoff'] and
                int(theirs['filesize']) == ours['filesize'] and
                theirs['maxprot'] == ours['maxprot'] and
                theirs['initprot'] == ours['initprot'],
                f'{ours["name"]}: we read {ours}, the independent reader read {theirs}')
    return len(report['segments'])


def check_refusals(work, image):
    """Each refusal is named, so each must be provoked separately."""
    cases = {
        # 0xcafebabe little-endian: a universal archive.
        'fat_binary': bytes.fromhex('bebafeca') + image[4:],
        # 0xfeedfacf written big-endian, which is what a big-endian image is.
        'byte_order': bytes.fromhex('feedfacf') + image[4:],
        'cpu_type': image[:4] + (0x0100000c).to_bytes(4, 'little') + image[8:],
        'magic': b'\x7fELF' + image[4:],
        'truncated': image[:16],
    }
    for name, bytes_ in cases.items():
        path = work / f'reject-{name}'
        path.write_bytes(bytes_)
        message = xtask('darwin-image-inspect', str(path), reject=True)
        require(name in message, f'expected {name} in: {message.strip()}')


def universal(slices, wide=False):
    """Build a universal archive. Its table of contents is always big-endian,
    whatever the slices inside it are."""
    magic = 0xcafebabf if wide else 0xcafebabe
    stride = 32 if wide else 20
    header = magic.to_bytes(4, 'big') + len(slices).to_bytes(4, 'big')
    table, body, cursor = b'', b'', 4096
    for cpu, payload in slices:
        table += cpu.to_bytes(4, 'big') + (3).to_bytes(4, 'big')
        if wide:
            table += cursor.to_bytes(8, 'big') + len(payload).to_bytes(8, 'big')
            table += (12).to_bytes(4, 'big') + (0).to_bytes(4, 'big')
        else:
            table += cursor.to_bytes(4, 'big') + len(payload).to_bytes(4, 'big')
            table += (12).to_bytes(4, 'big')
        body += b'\0' * (cursor - (len(header) + len(slices) * stride + len(body))) + payload
        cursor += (len(payload) + 4095) // 4096 * 4096
    return header + table + body


def check_universal(work, image, readobj):
    """A binary from install media is usually universal, so the inspector has
    to see through the container rather than refuse it."""
    x86_64, arm64 = 0x01000007, 0x0100000c
    path = work / 'universal.macho'
    path.write_bytes(universal([(x86_64, image), (arm64, b'\xa5' * 64)]))
    report = inspect(path)
    container = report['universal']
    require(container is not None and container['wide'] is False and
            container['selected'] == 'x86_64', f'universal container: {container}')
    require([a['cpu_type'] for a in container['architectures']] ==
            ['0x1000007', '0x100000c'], 'both architectures are reported')
    # The selected slice is byte-for-byte the thin image we wrapped.
    require(report['bytes'] == len(image), 'selected slice length')
    require(report['entry']['kind'] == 'unixthread', 'the slice is the program')
    if readobj:
        # An independent reader must find the same Mach-O at the same offset.
        text = subprocess.run([readobj, '--file-headers', str(path)],
                              capture_output=True, text=True, check=True).stdout
        require('Magic64' in text and 'X86-64' in text and 'Executable' in text,
                f'independent reader did not find the slice:\n{text}')

    wide_path = work / 'universal64.macho'
    wide_path.write_bytes(universal([(x86_64, image)], wide=True))
    require(inspect(wide_path)['universal']['wide'] is True, '64-bit offsets')

    # An archive carrying no slice we admit is refused by name.
    absent = work / 'universal-arm64-only.macho'
    absent.write_bytes(universal([(arm64, image)]))
    message = xtask('darwin-image-inspect', str(absent), reject=True)
    require('architecture_absent' in message, f'expected an absent arch: {message.strip()}')

    # Two entries for one architecture would make selection ambiguous.
    duplicate = work / 'universal-duplicate.macho'
    duplicate.write_bytes(universal([(x86_64, image), (x86_64, image)]))
    message = xtask('darwin-image-inspect', str(duplicate), reject=True)
    require('duplicate_architecture' in message, f'expected a duplicate: {message.strip()}')
    return len(container['architectures'])


def main():
    readobj = find_readobj()
    with tempfile.TemporaryDirectory(prefix='anomalous-darwin-') as directory:
        work = Path(directory)
        image_path = work / 'fixture.macho'
        built = build(image_path)
        report = inspect(image_path)

        require(built['sha256'] == report['sha256'], 'fixture digest changed when read back')
        require(report['position_independent'] is False,
                'an LC_UNIXTHREAD entry names an address and must not claim to slide')
        require(report['requires_dylinker'] is False and report['dylibs'] == 0,
                'the fixture must need no dynamic linker')
        require(report['entry']['kind'] == 'unixthread', 'entry kind')
        reserved = [s for s in report['segments'] if s['reservation']]
        require(len(reserved) == 1 and reserved[0]['name'] == '__PAGEZERO',
                'exactly __PAGEZERO is a reservation')
        require(report['reserved_bytes'] == 0x100000000,
                'the reservation is four gibibytes and is not zero fill')
        require(report['zeroed_bytes'] < 0x10000,
                'zero fill must exclude the reservation')

        # Determinism: a second build of the same fixture is the same bytes.
        again = work / 'fixture-again.macho'
        require(build(again)['sha256'] == built['sha256'], 'fixture is not byte stable')

        # The command refuses to overwrite an existing path.
        xtask('darwin-fixture-build', str(image_path), reject=True)

        image = image_path.read_bytes()
        require(report['universal'] is None, 'a thin image has no container')
        architectures = check_universal(work, image, readobj)
        check_refusals(work, image)

        if readobj:
            count = compare_with_readobj(readobj, image_path, report)
            print(f'darwin-image-inspect: {count} segments agreed with {Path(readobj).name}')
        else:
            print('darwin-image-inspect: skipped the independent reader; '
                  'no llvm-readobj on PATH or in ANDROID_NDK_HOME')
        print(f'darwin-image-inspect: read a universal archive of '
              f'{architectures} architectures and selected x86_64')
    print('darwin-image-inspect: inert fixture and plan checks passed')


if __name__ == '__main__':
    main()
