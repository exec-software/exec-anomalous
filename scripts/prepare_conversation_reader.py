#!/usr/bin/env python3
"""Build the pinned profile 60 conversations.re from local Antimatter and NIL Git repositories.

Provide --app and --sdk for the repositories, --bin for the pinned nilcompiler
directory, and --output for a new private file outside the Anomalous checkout.
The build reads committed sources and runs offline without changing checkouts.
"""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from verify_conversation_matrix import (app_revision, extract, pinned, repo, require,
                                        sdk_revision, selections)


edition_sha256 = "0766d6e4bd5a10bd8cad454ec30543efdbee22fa48edb3610e21a6ac111a3ce2"
package_sha256 = "981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89"

# Preserve source line numbers. The reader needs one scoped intrinsic and
# console output. It has no input stream, filesystem provider or server.
reader_sources = {
    "nildata/nildata.ny": [(1, 37), (49, 55), (66, 68), (72, 80), (106, 108),
                           (114, 116), (127, 138)],
    "core/result.ny": selections["core/result.ny"],
    "core/option.ny": [(1, 1), (17, 17), (27, 30), (36, 36), (100, 105), (245, 245)],
    "io/console.ny": [(1, 2), (14, 16)],
    "core/convert.ny": selections["core/convert.ny"],
}
state = """module antimatter.state

import nil.std.core

@intrinsic("antimatter.conversation_state.read")
fn _conversation_state_read() -> Option<text>
end fn

pub fn read_conversation_state() -> Option<text>
    return _conversation_state_read()
end fn
"""


def compile_reader(args, work):
    compiler = args.bin / "nilcompiler"
    pinned(compiler)
    threads = extract(args.app, app_revision, "backend/antimatter/threads.matrix",
                      [(1, 5), (10, 22), (35, 55), (209, 230)],
                      {6: "read read-conversation-state from antimatter.state",
                       23: "    consider read-conversation-state with nothing",
                       24: "        when Option.Some holding snapshot then give Result.Ok holding snapshot",
                       25: "        when Option.None then give Result.Ok holding (empty-snapshot with nothing)",
                       26: "    end consider"})
    (work / "threads.matrix").write_bytes(threads)
    (work / "state.ny").write_text(state, encoding="utf-8")
    malformed, invalid = re.findall(r'give Result.Error holding ("[^"]+")', threads.decode())
    response = extract(args.app, app_revision, "backend/main.matrix", [(38, 38)]).decode().strip()
    response = response.replace("give json-response with", "evaluate nil.std.io::write with")
    (work / "main.matrix").write_text(f"""book antimatter.main

read everything from nil.std.core
read antimatter.threads
read nil.std.io

context "Read the scoped Antimatter conversation state."
main returns number begin paragraph
    consider antimatter.threads::load with "/antimatter-native-state"
        when Result.Ok holding encoded then
            {response}
            give 0
        when Result.Error holding failure then begin block
            when failure equals {malformed} then give 42 end when
            when failure equals {invalid} then give 43 end when
            give 44
        end block
    end consider
end paragraph
""", encoding="utf-8")
    inputs = ["main.matrix", "threads.matrix", "state.ny"]
    for name, spans in reader_sources.items():
        target = work / Path(name).name
        target.write_bytes(extract(args.sdk, sdk_revision, "nilstd/src/" + name, spans))
        inputs.append(target.name)
    env = dict(os.environ, HOME=str(work), TMPDIR=str(work), XDG_CACHE_HOME=str(work))
    edition = work / "conversations-text.nil"
    subprocess.run([compiler, "--no-stdlib", "--no-bundle", "--no-context-registration",
                    "-o", edition, *inputs], cwd=work, env=env, check=True, timeout=60,
                   stdout=subprocess.DEVNULL)
    require(sha256(edition.read_bytes()).hexdigest() == edition_sha256, "unexpected reader edition")


# Use the same encoder and admission checks as the guest proof. Build this
# tiny caller in private storage so the application never enters Cargo inputs.
encoder = """use anomalous_program_flow::{authority, preference_response::conversation, validation_workspace};

fn main() {
    let source = std::fs::read("conversations-text.nil").unwrap();
    let mut workspace = validation_workspace::new();
    let mut image = vec![0; conversation::maximum_image_bytes];
    let size = conversation::encode(&source, &mut image, &mut workspace).unwrap();
    let required = authority::console_write | authority::conversation_state_read;
    let admitted = conversation::admit(&image[..size], required, &mut workspace).unwrap();
    assert_eq!((admitted.profile(), admitted.required_services()), (60, required));
    std::fs::write("conversations.re", &image[..size]).unwrap();
}
"""


def package_reader(work):
    target = work / "target"
    subprocess.run(["cargo", "build", "--quiet", "--offline", "--locked", "--target-dir",
                    target, "-p", "anomalous-program-flow"], cwd=repo, check=True, timeout=240)
    library = target / "debug" / "libanomalous_program_flow.rlib"
    subprocess.run(["rustc", "--edition=2024", "-Cpanic=abort", "-L",
                    f"dependency={library.parent / 'deps'}", "--extern",
                    f"anomalous_program_flow={library}", "-o", work / "encode", "-"],
                   cwd=repo, input=encoder.encode(), check=True, timeout=60)
    subprocess.run([work / "encode"], cwd=work, check=True, timeout=30)
    package = (work / "conversations.re").read_bytes()
    require(len(package) == 53_521 and sha256(package).hexdigest() == package_sha256,
            "unexpected reader package")
    return package


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("app", "sdk", "bin"):
        parser.add_argument("--" + name, required=True, type=lambda path: Path(path).resolve())
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    output = args.output
    if output.resolve().is_relative_to(repo) or output.exists() or output.is_symlink():
        parser.error("--output must be a new private file outside the repository")
    with TemporaryDirectory(prefix="conversation-reader-", dir=output.parent.resolve()) as directory:
        work = Path(directory)
        compile_reader(args, work)
        package = package_reader(work)
    with output.open("xb") as stream:
        stream.write(package)
    print(json.dumps(dict(profile=60, bytes=len(package), package_sha256=package_sha256)))


if __name__ == "__main__":
    main()
