"""Opt-in Linux Qwen adapter for the native Antimatter preview.

The caller supplies trusted local files. Verify the pinned runtime and GGUF
before serving any turns. Each turn gets a fresh loopback and process tree,
a clean environment and a hard deadline. No prompt or response on argv.
"""

from contextlib import contextmanager
from hashlib import file_digest, sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import resource
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time


runtime_pin = "3a02ecdd73b0be08957de94b0a89f5c132af9267dd02c95d2190847d9faf6293"
model_pin = "e150ed544dfe6016930c026a93913a5e3184181ebfe6ab2223ae01dd0491784c"
alias = "Qwen3-0.6B"
max_messages = 16
max_prompt_bytes = 3072
max_reply_bytes = 2048
max_http_bytes = 32768
turn_timeout = 60


def check(condition):
    if not condition:
        raise RuntimeError("Invalid local model turn.")


def plain_text(value, limit):
    check(isinstance(value, str) and value.strip() and len(value) <= limit)
    check(all(c in "\n\t" or (c >= " " and not "\x7f" <= c <= "\x9f") for c in value))
    try:
        size = len(value.encode("utf-8"))
    except UnicodeEncodeError:
        raise RuntimeError("Invalid local model text.") from None
    check(size <= limit)
    return size


def prompt(messages):
    check(isinstance(messages, list) and 1 <= len(messages) <= max_messages)
    remaining = max_prompt_bytes
    for message in messages:
        check(isinstance(message, dict) and message.keys() == {"role", "content"})
        check(message["role"] in ("user", "assistant"))
        remaining -= plain_text(message["content"], remaining)
    check(messages[-1]["role"] == "user")
    return json.dumps({"model": alias, "messages": messages, "max_tokens": 256,
                       "temperature": 0, "chat_template_kwargs": {"enable_thinking": False}}).encode()


def reply(data):
    check(isinstance(data, dict) and data.get("model") == alias)
    choices = data.get("choices")
    check(isinstance(choices, list) and len(choices) == 1)
    choice = choices[0]
    check(isinstance(choice, dict) and choice.get("finish_reason") == "stop")
    message = choice.get("message")
    check(isinstance(message, dict) and message.keys() == {"role", "content"})
    check(message["role"] == "assistant" and isinstance(message["content"], str))
    text = message["content"].replace("\r\n", "\n")
    plain_text(text, max_reply_bytes)
    check(not any(marker in text.lower() for marker in (
        "<think>", "</think>", "<tool_call>", "</tool_call>", "<|im_start|>", "<|im_end|>")))
    return text


def request(body=None):
    conn = HTTPConnection("127.0.0.1", 17409, timeout=40 if body else 1)
    try:
        if body is None:
            conn.request("GET", "/health")
            return conn.getresponse().status == 200
        conn.request("POST", "/v1/chat/completions", body, {"Content-Type": "application/json"})
        response = conn.getresponse()
        check(response.status == 200)
        raw = response.read(max_http_bytes + 1)
        check(len(raw) <= max_http_bytes)
        return reply(json.loads(raw))
    finally:
        conn.close()


def worker(model_fd):
    # PID 1 in a fresh PID namespace. Its exit also kills any descendants
    # if the outer deadline fires while the server is still starting.
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    check(os.getpid() == 1)
    check([item["ifname"] for item in json.loads(subprocess.check_output(["ip", "-j", "link"]))] == ["lo"])
    check(all(int(line.split()[1], 16) == 0 for line in Path("/proc/self/status").read_text().splitlines()
              if line.startswith("Cap")))
    runtime = Path.cwd() / "runtime"
    command = [runtime / "llama-server", "--model", f"/proc/self/fd/{model_fd}",
               "--alias", alias, "--host", "127.0.0.1", "--port", "17409",
               "--ctx-size", "4096", "--no-context-shift", "--threads", "4", "--parallel", "1",
               "--device", "none", "--n-gpu-layers", "0", "--reasoning", "off", "--no-webui"]
    with subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                          stderr=subprocess.DEVNULL, pass_fds=(model_fd,),
                          env=dict(os.environ, LD_LIBRARY_PATH=str(runtime))) as server:
        try:
            deadline = time.monotonic() + 15
            while server.poll() is None and time.monotonic() < deadline:
                try:
                    if request():
                        break
                except ConnectionRefusedError:
                    pass
                time.sleep(.1)
            else:
                raise RuntimeError("Local model did not become ready.")
            sys.stdout.buffer.write(request(sys.stdin.buffer.read()).encode())
        finally:
            server.kill()


class local_provider:
    max_messages = max_messages
    max_prompt_bytes = max_prompt_bytes

    def __init__(self, directory, model):
        self.directory = directory
        self.model = model

    def complete(self, messages):
        command = ["unshare", "--user", "--map-current-user", "--keep-caps", "--net",
                   "--pid", "--fork", "--mount-proc", "--kill-child=KILL", "/bin/sh", "-ec",
                   'ip link set lo up && exec setpriv --inh-caps=-all --ambient-caps=-all '
                   '--bounding-set=-all --no-new-privs "$@"', "local-model",
                   sys.executable, "-I", "-B", Path(__file__).resolve(), str(self.model.fileno())]
        env = {"HOME": self.directory, "TMPDIR": self.directory, "XDG_RUNTIME_DIR": self.directory,
               "PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "LANG": "C.UTF-8"}
        try:
            result = subprocess.run(command, input=prompt(messages), cwd=self.directory, env=env,
                                    pass_fds=(self.model.fileno(),), stdout=subprocess.PIPE,
                                    stderr=subprocess.DEVNULL, timeout=turn_timeout, check=True)
            text = result.stdout.decode()
        except (OSError, subprocess.SubprocessError, UnicodeError):
            raise RuntimeError("Local inference unavailable.") from None
        plain_text(text, max_reply_bytes)
        return text


def stage_runtime(source, target):
    # Load libraries only from the private, verified copy. The pin covers
    # sorted filenames, a NUL separator and each file's binary SHA-256.
    target.mkdir(mode=0o700)
    digest = sha256()
    remaining = 128 * 1024 * 1024
    for path in sorted(source.iterdir()):
        if path.name == "llama-server" or ".so" in path.name:
            remaining -= path.stat().st_size
            if remaining < 0 or not path.is_file():
                raise RuntimeError("Invalid local inference runtime file.")
            copy = target / path.name
            shutil.copyfile(path, copy)
            with copy.open("rb") as stream:
                digest.update(copy.name.encode() + b"\0" + file_digest(stream, "sha256").digest())
    if digest.hexdigest() != runtime_pin:
        raise RuntimeError("Unexpected local inference runtime.")
    (target / "llama-server").chmod(0o700)


@contextmanager
def local_model(runtime: Path, model: Path):
    # Keep the verified GGUF descriptor open across turns. The worker does
    # not reopen a caller-provided path or inherit the preview's volume key.
    with TemporaryDirectory(prefix="anomalous-model-", dir="/tmp") as directory:
        try:
            stage_runtime(runtime, Path(directory) / "runtime")
            if not model.is_file():
                raise RuntimeError("Invalid local inference model file.")
            stream = model.open("rb")
        except OSError:
            raise RuntimeError("Cannot prepare local model files.") from None
        with stream:
            if file_digest(stream, "sha256").hexdigest() != model_pin:
                raise RuntimeError("Unexpected local inference model.")
            yield local_provider(directory, stream)


if __name__ == "__main__":
    worker(int(sys.argv[1]))
