#!/usr/bin/env python3
"""Rebuild profile 61 and compare Anomalous to both NIL editions and the bounded Rust reference.

Use --app and --sdk for local Git repositories, --bin for the pinned SDK tools,
and --server for the packaged Linux server.nil. The optional --output is a
new private package outside this repository. No checkout or network is needed.
"""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

repo = Path(__file__).resolve().parents[1]
app_revision = "4fb1b37db9541263f059f74ee6d4ab9786c9c9d7"
sdk_revision = "4dad0512dfd3fa4e351f2816196cb48956f5442e"
pins = {
    "nilcompiler": "120f9db7c2ddebf6f91a80576da84d15c47109bbee54105fb16b85d62b4a1ed0",
    "nilinterpreter": "27b5ffe536b4bf4785a17782dea11dc9b50f722b9e0271296371b854cee117df",
    "server.nil": "8970f2dfe1cf907dbce108fb310f79a3fe361c807867d1fbe6b7735045d7eb95",
    "save-text.nil": "608d142feda0c2f7be03133ccded34d7062aaf4cd8c53dc3625a32e89f359113",
    "save-v3.nil": "e0d040ee193cb2f31645c5410bd6a447b3d508b437575d1ffa9ddf49325ed960",
    "save.re": "6aad5a4bfc0ebd9e7253b95e199e55e360fc0c54221b0c27d6aea394e604e723",
}

# Keep declaration and instruction line numbers identical to the release.
# Only the preloaded state adapter, output, and removal of durable I/O differ.
entry = """book antimatter.main

read everything from nil.std.core
read antimatter.threads
read nil.std.io

context "Reconcile preloaded conversation state with an incoming update."
main returns number begin paragraph
    value current is nil.std.io::read-line with nothing
    value patch is nil.std.io::read-line with nothing
    consider antimatter.threads::save with current, patch
        when Result.Ok holding encoded then begin block
            evaluate nil.std.io::write with encoded
            give 0
        end block
        when Result.Error holding failure then begin block
            evaluate nil.std.io::write with failure
            give 42
        end block
    end consider
end paragraph
"""
selections = {
    "nildata/nildata.ny": [(1, 37), (49, 55), (66, 68), (72, 80), (84, 86), (92, 116),
                           (127, 145), (162, 177), (188, 190)],
    "core/result.ny": [(18, 18), (28, 31), (37, 37), (57, 62), (65, 70), (98, 103),
                       (114, 119), (276, 276)],
    "core/option.ny": [(1, 1), (17, 17), (27, 30), (36, 36), (56, 61), (84, 89),
                       (100, 105), (245, 245)],
    "text/string_utils.ny": [(1, 6), (812, 813)],
    "io/console.ny": [(1, 16)],
    "core/convert.ny": [(1, 2), (4, 4), (28, 30), (119, 120), (122, 122), (149, 151), (299, 299)],
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def pinned(path):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == pins[path.name], f"unexpected {path.name} identity")
    return data


def extract(checkout, revision, path, spans, changes=None):
    raw = subprocess.check_output(["git", "-C", checkout, "show", f"{revision}:{path}"])
    changes = changes or {}
    return b"".join(changes[n].encode() + b"\n" if n in changes
                    else row if any(lo <= n <= hi for lo, hi in spans) else b"\n"
                    for n, row in enumerate(raw.splitlines(keepends=True), 1))


def compile_editions(args, work, env):
    (work / "main.matrix").write_text(entry, encoding="utf-8")
    (work / "threads.matrix").write_bytes(extract(
        args.app, app_revision, "backend/antimatter/threads.matrix",
        [(1, 5), (10, 16), (37, 222), (252, 252), (256, 321), (332, 333)],
        {7: "read byte_at from nil.std.text",
         22: "read-snapshot receives input as text returns Result of text, text begin paragraph",
         23: '    when input equals "" then give Result.Ok holding (empty-snapshot with nothing) end when',
         24: "    give Result.Ok holding input",
         25: "end paragraph",
         255: "    value loaded is read-snapshot with state-root"}))
    inputs = ["main.matrix", "threads.matrix"]
    for name, spans in selections.items():
        target = work / Path(name).name
        target.write_bytes(extract(args.sdk, sdk_revision, "nilstd/src/" + name, spans))
        inputs.append(target.name)
    for form in ("text", "v3"):
        target = work / f"save-{form}.nil"
        binary = ["--emit-binary-nil"] if form == "v3" else []
        subprocess.run([args.bin / "nilcompiler", "--no-stdlib", "--no-bundle",
                        "--no-context-registration", *binary, "-o", target, *inputs],
                       cwd=work, env=env, timeout=60, check=True, stdout=subprocess.DEVNULL)
        pinned(target)


def functions(data, flags):
    """Compare metadata and every instruction after resolving local constant indices."""
    require(struct.unpack_from("<4sIII", data) == (b"NIL\0", 3, flags, 5), "unexpected v3 header")
    sections = {}
    for index in range(5):
        tag, start, size = struct.unpack_from("<IQQ", data, 16 + 20 * index)
        sections[tag] = data[start:start + size]

    def number():
        nonlocal pos
        value, = struct.unpack_from("<I", block, pos)
        pos += 4
        return value

    def string():
        nonlocal pos
        size = number()
        pos += size
        return block[pos - size:pos].decode()

    def strings():
        return [string() for _ in range(number())]

    block, pos = sections[3], 0
    constants = {string(): string() for _ in range(number())}
    require(pos == len(block), "trailing constants")
    block, pos = sections[2], 0
    result = {}
    for _ in range(number()):
        name = string()
        signature = (strings(), strings(), string(), number(), number(), strings())
        body = []
        for _ in range(number()):
            op, operands, line = string(), strings(), number()
            if op == "PUSH_CONST_STR":
                operands = [constants[operands[0]]]
            body.append((op, operands, line))
        result[name] = (signature, body)
    require(pos == len(block), "trailing instructions")
    return result


def vectors():
    one = dict(id="a", createdAt=123, title="A", messages=[], revision=2, directory="/local")
    two = dict(id="two", createdAt=456, title="Two", messages=[], revision=5)
    granted = one | dict(workspaceBinding={"key": "host"})
    forged = one | dict(workspaceBinding={"key": "client"})
    current = dict(version=1, revision=4, activeThreadId="two", drafts={"two": {"text": "saved"}},
                   pinned=[{"threadId": "two"}], threads=[granted, two], hostExtra=True)
    for patch in ({}, {"threads": [forged]}, {"threads": [one, one]}, {"threads": [{}]},
                  {"revision": 1}, {"version": 2}, {"drafts": []}, {"threads": []}):
        yield None, patch
    for patch in ({}, {"threads": [forged, two]}, {"revision": 3, "threads": [forged]},
                  {"threads": [forged | dict(title='🐳\n"café"')]},
                  {"threads": [forged | dict(directory="/changed")]},
                  {"threads": [forged | dict(revision=1)]}, {"threads": [two]},
                  {"threads": []}, {"revision": 5}, {"activeThreadId": "missing"},
                  {"pinned": [{"threadId": "two"}, {"threadId": "gone"}, 1],
                   "drafts": {"two": {}, "gone": {}}}):
        yield current, patch
    # Exercise the largest permitted body and output beyond the console cap.
    large = current | dict(threads=[one], activeThreadId="a", drafts={}, pinned=[], padding="")
    large["padding"] = "x" * (16363 - len(encode(large)))
    yield large, {}
    many = [one | dict(id=str(i), title="x" * 1450) for i in range(10)]
    yield current | dict(threads=many), {"threads": [many[0] | dict(title="y" * 1450), *many[1:]]}


def encode(item):
    return json.dumps(item, ensure_ascii=False, separators=(",", ":")).encode()


def verify(args, work):
    env = dict(os.environ, HOME=str(work), TMPDIR=str(work), XDG_CACHE_HOME=str(work))
    for tool in ("nilcompiler", "nilinterpreter"):
        pinned(args.bin / tool)
    release = functions(pinned(args.server), 2)
    compile_editions(args, work, env)
    candidate = functions(pinned(work / "save-v3.nil"), 0)
    changed = {name for name in candidate if release.get(name) != candidate[name]}
    require(len(candidate) == 64 and changed == {"nil__std__io__write", "main",
            "antimatter__threads__read_snapshot", "antimatter__threads__save"},
            "release helper body or signature changed")
    cases = [(b"" if state is None else encode(state), encode(patch)) for state, patch in vectors()]
    lines = b"".join(state + b"\t" + patch + b"\n" for state, patch in cases)
    runner = subprocess.run(["cargo", "run", "--locked", "--offline", "--quiet", "-p",
                             "anomalous-program-executor", "--features", "native_renderer_baseline",
                             "--example", "conversation_matrix_probe", "--", work],
                            cwd=repo, input=lines, stdout=subprocess.PIPE, check=True, timeout=240)
    peak, accepted, largest, legacy = 0, 0, 0, 0
    for index, ((state, patch), row) in enumerate(zip(cases, runner.stdout.splitlines(), strict=True)):
        status, steps, output = row.split(b"\t", 2)
        peak = max(peak, int(steps))
        accepted += int(status) == 0
        largest = max(largest, len(output))
        legacy += len(state) <= 4096 and len(patch) <= 3072 and len(output) <= 3051
        for form in ("text", "v3"):
            sdk = subprocess.run([args.bin / "nilinterpreter", "--no-ai", work / f"save-{form}.nil"],
                                 env=env, cwd=work, input=state + b"\n" + patch + b"\n",
                                 capture_output=True, timeout=10)
            require((sdk.returncode, sdk.stdout, sdk.stderr) == (int(status), output, b""),
                    f"SDK {form} disagreed with Anomalous on vector {index}")
    require(largest == 16363 and accepted == 15 and legacy == 19, "differential coverage changed")
    package = pinned(work / "save.re")
    if args.output:
        require(not args.output.resolve().is_relative_to(repo), "keep the private package outside the repository")
        with args.output.open("xb") as stream:
            stream.write(package)
    print(json.dumps(dict(profile=61, release_function_matches=60, vectors=len(cases), accepted=accepted,
                          rejected=len(cases) - accepted, peak_steps=peak, rust_vectors=legacy, largest_bytes=largest,
                          package_sha256=pins["save.re"])))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("app", "sdk", "bin", "server"):
        parser.add_argument("--" + name, required=True, type=lambda arg: Path(arg).resolve())
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    with TemporaryDirectory(prefix="conversation-matrix-") as directory:
        verify(args, Path(directory))


if __name__ == "__main__":
    main()
