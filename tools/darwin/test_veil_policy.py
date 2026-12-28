#!/usr/bin/env python3
"""Check the Darwin veil's call policy, which lives in Ny.

Two routes, because they answer different questions. The interpreter route
exercises every outcome the policy can reach, so what the veil decides is
checked rather than assumed. The freestanding route builds the real vessel
object and inspects its import surface, because a vessel that needs a libc
name cannot be linked into the user window at all -- compiling is not enough.

Needs the optional Ny runtime. Without it both routes are skipped explicitly
rather than passing quietly.
"""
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
veil = root / "vessels/anomalous-darwin-veil/darwin_veil.ny"

# The outcomes the policy answers, matching the constants in the Ny source.
served, refused, retired, malformed = 0, 1, 2, 3

class_mach, class_unix, class_machdep, class_diagnostic = 1, 2, 3, 4
class_shift = 24
unix_exit, unix_write = 1, 4
# Any address in the guest will do; it only has to be nonzero.
buffer_address = 0x1_0000_0000

# Every case the policy distinguishes, with the outcome it must answer.
# An undefined class is deliberately separate from a declined one: on x86-64
# the class byte is the only thing distinguishing a Darwin BSD call from a
# bare Linux syscall number, so collapsing the two would hide a misrouted
# caller behind the same answer as a Mach trap we decline to serve.
cases = [
    ("write to standard output", (class_unix << class_shift) | unix_write,
     1, buffer_address, 10, served),
    ("exit", (class_unix << class_shift) | unix_exit, 0, 0, 0, served),
    ("write to another descriptor", (class_unix << class_shift) | unix_write,
     2, buffer_address, 10, refused),
    ("write from no buffer", (class_unix << class_shift) | unix_write,
     1, 0, 10, refused),
    ("write of nothing", (class_unix << class_shift) | unix_write,
     1, buffer_address, 0, refused),
    ("write past the bound", (class_unix << class_shift) | unix_write,
     1, buffer_address, 4097, refused),
    ("a Mach trap", (class_mach << class_shift) | 28, 0, 0, 0, retired),
    ("an unimplemented BSD call", (class_unix << class_shift) | 197,
     0, 0, 0, retired),
    ("a machdep call", (class_machdep << class_shift) | 4, 1, 1, 1, retired),
    ("a diagnostic call", (class_diagnostic << class_shift) | 1, 1, 1, 1, retired),
    ("an undefined class", (7 << class_shift) | 4, 1, 1, 1, malformed),
    ("a bare Linux syscall number", unix_write, 1, buffer_address, 10, malformed),
    ("a zero call number", class_unix << class_shift, 0, 0, 0, malformed),
    ("a selector with high bits set",
     (1 << 32) | (class_unix << class_shift) | unix_write,
     1, buffer_address, 10, malformed),
]


def runtime():
    """The optional Ny runtime, or None. See docs/optional-runtime.md."""
    sdk = Path(os.environ.get("ANOMALOUS_NY_RUNTIME", root / "runtime"))
    compiler = sdk / "nilcompiler"
    if not compiler.is_file() or not os.access(compiler, os.X_OK):
        return None
    return sdk


def run(command, cwd=None):
    return subprocess.run([str(part) for part in command], cwd=cwd,
                          stdin=subprocess.DEVNULL, capture_output=True,
                          text=True, timeout=180)


def check_policy(sdk, work):
    """Every outcome, through the interpreter."""
    source = work / "policy_probe.ny"
    body = veil.read_text(encoding="utf-8")
    # Replace the vessel's entry with a table driver. The policy itself is
    # taken verbatim, so this checks the shipped source and not a copy of it.
    require("fn main() -> i64" in body, "the veil declares an entry point")
    body = body.replace("fn main() -> i64", "fn vessel_main() -> i64", 1)
    lines = [body, "", "fn main() -> i64"]
    for _, selector, first, second, third, _ in cases:
        lines.append(f"    println(decide({selector}, {first}, {second}, {third}))")
    lines += ["    return 0", "end fn", ""]
    source.write_text("\n".join(lines), encoding="utf-8")

    nil = work / "policy_probe.nil"
    built = run([sdk / "nilcompiler", "-I", sdk / "nilstd", "--no-bundle",
                 "-o", nil, source])
    require(built.returncode == 0, f"the policy probe compiles: {built.stderr}")
    result = run([sdk / "nilinterpreter", nil])
    require(result.returncode == 0, f"the policy probe runs: {result.stderr}")

    answers = [int(line) for line in result.stdout.split()]
    require(len(answers) == len(cases),
            f"every case answered: {len(answers)} of {len(cases)}")
    for (name, _, _, _, _, expected), actual in zip(cases, answers):
        require(actual == expected,
                f"{name}: expected outcome {expected}, policy answered {actual}")
    return len(cases)


def check_vessel(sdk, work):
    """The real vessel object, and what it needs from whoever links it."""
    nil = work / "darwin_veil.nil"
    built = run([sdk / "nilcompiler", "--no-stdlib", "--no-bundle",
                 "--unmanaged", "-o", nil, veil])
    require(built.returncode == 0, f"the veil compiles: {built.stderr}")
    obj = work / "darwin_veil.o"
    # The flags the kernel's user window requires: see ny_vessel_artifact.rs.
    assembled = run([sdk / "nilassembler", "--unmanaged", "--freestanding",
                     "--no-red-zone", "--code-model", "large",
                     "--output", obj, nil])
    require(assembled.returncode == 0,
            f"the veil assembles freestanding: {assembled.stderr}")

    nm = shutil.which("nm")
    if nm is None:
        print("darwin-veil-policy: no nm, skipped the import surface")
        return 0
    listed = run([nm, "-u", obj])
    require(listed.returncode == 0, "the object's imports can be read")
    imports = {line.split()[-1] for line in listed.stdout.splitlines() if line.strip()}
    # A libc name here is the reverse-engineered-stub problem a vessel exists
    # to be free of, so it fails rather than being stubbed.
    libc = {name for name in imports
            if not name.startswith(("nyrt_", "__ny_", "anomalous_"))}
    require(not libc, f"the vessel imports no libc name: {sorted(libc)}")
    require("anomalous_darwin_request" in imports
            and "anomalous_darwin_complete" in imports
            and "anomalous_darwin_retire" in imports
            and "anomalous_darwin_exit" in imports,
            f"the vessel reaches its host boundary: {sorted(imports)}")
    # Receiving a sealed record at all needs NIL-0040's pointer argument, and
    # a buffer it owns needs the region rather than calloc.
    require("nyrt_alloc" in imports,
            "the vessel allocates its record buffer from the host's region")
    return len(imports)


def main():
    require(veil.is_file(), f"the veil source is present at {veil}")
    sdk = runtime()
    if sdk is None:
        print("darwin-veil-policy: no Ny runtime, skipped "
              "(see docs/optional-runtime.md)")
        return 0
    with tempfile.TemporaryDirectory(prefix="darwin-veil-") as scratch:
        work = Path(scratch)
        outcomes = check_policy(sdk, work)
        imports = check_vessel(sdk, work)
    print(f"darwin-veil-policy: {outcomes} policy outcomes checked through "
          f"the interpreter")
    print(f"darwin-veil-policy: the freestanding vessel needs {imports} "
          f"symbols and no libc name")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
