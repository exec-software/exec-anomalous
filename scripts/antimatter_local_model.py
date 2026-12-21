"""Opt-in Linux Qwen adapter for the native Antimatter preview.

The caller supplies trusted local files. Verify the pinned runtime and GGUF
before serving any turns. One private loopback and CPU worker per preview,
a fresh explicit prompt and hard deadline per turn. No model text on argv.
"""

from contextlib import contextmanager
from hashlib import file_digest, sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import resource
import shutil
import socket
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
max_http_bytes = 128 * 1024  # Includes SSE and JSON overhead for up to 256 tokens.
max_event_bytes = 16 * 1024
max_request_bytes = 16 * 1024
forbidden = ("<think>", "</think>", "<tool_call>", "</tool_call>", "<|im_start|>", "<|im_end|>")
turn_timeout = 60


def check(condition):
    if not condition:
        raise RuntimeError("Invalid local model turn.")


def plain_text(value, limit, *, partial=False):
    check(isinstance(value, str) and (partial or value.strip()) and len(value) <= limit)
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
                       "temperature": 0, "stream": True, "cache_prompt": False,
                       "chat_template_kwargs": {"enable_thinking": False}}).encode()


def unique_fields(pairs):
    data = dict(pairs)
    check(len(data) == len(pairs))
    return data


def chunks(response):
    """Parse only the pinned server's single-line SSE format, through an exact EOF."""
    remaining = max_http_bytes
    while True:
        line = response.readline(max_event_bytes + 1)
        remaining -= len(line) + 1
        check(remaining >= 0 and len(line) <= max_event_bytes and line.startswith(b"data: ")
              and line.endswith(b"\n") and response.readline(2) == b"\n")
        if line == b"data: [DONE]\n":
            check(not response.read(1))
            return
        data = json.loads(line[6:].decode(), object_pairs_hook=unique_fields)
        check(isinstance(data, dict) and data.get("model") == alias
              and data.get("object") == "chat.completion.chunk"
              and data.keys() <= {"id", "model", "object", "choices", "created",
                                  "system_fingerprint", "timings"})
        choices = data.get("choices")
        check(isinstance(choices, list) and len(choices) == 1)
        choice = choices[0]
        check(isinstance(choice, dict) and choice.keys() == {"index", "delta", "finish_reason"}
              and type(choice["index"]) is int and choice["index"] == 0)
        yield data.get("id"), choice["delta"], choice["finish_reason"]


def deltas(response):
    """Emit only safe growing text. Hold marker prefixes and split CRLF across events."""
    identity = None
    text = ""
    sent = 0
    stopped = False
    for token, delta, finish in chunks(response):
        if identity is None:
            check(isinstance(token, str) and 0 < len(token) <= 128 and finish is None
                  and delta == {"role": "assistant", "content": None})
            identity = token
            continue
        check(token == identity and not stopped)
        if finish is not None:
            check(finish == "stop" and delta == {})
            stopped = True
            continue
        check(isinstance(delta, dict) and delta.keys() == {"content"}
              and isinstance(delta["content"], str))
        text = (text + delta["content"]).replace("\r\n", "\n")
        visible = text.removesuffix("\r")
        plain_text(visible, max_reply_bytes, partial=True)
        lower = visible.lower()
        check(not any(marker in lower for marker in forbidden))
        start = visible.rfind("<")
        if start >= 0 and any(marker.startswith(visible[start:].lower()) for marker in forbidden):
            visible = visible[:start]
        if len(visible) > sent:
            yield visible[sent:]
            sent = len(visible)
    check(stopped)
    plain_text(text, max_reply_bytes)
    if sent < len(text):
        yield text[sent:]


def request(body=None, channel=None):
    conn = HTTPConnection("127.0.0.1", 17409, timeout=40 if body else 1)
    try:
        if body is None:
            conn.request("GET", "/health")
            return conn.getresponse().status == 200
        conn.request("POST", "/v1/chat/completions", body, {"Content-Type": "application/json"})
        response = conn.getresponse()
        check(response.status == 200 and response.getheader("Content-Type") == "text/event-stream")
        for delta in deltas(response):
            channel.sendall(delta.encode())
        # NUL is forbidden in content. Only emit the commit marker after
        # the stop event, [DONE], EOF and complete text validation.
        channel.sendall(b"\0")
    finally:
        conn.close()


def worker(model_fd, channel):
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
               "--device", "none", "--n-gpu-layers", "0", "--reasoning", "off", "--no-webui",
               "--no-cache-prompt", "--cache-ram", "0", "--no-slots"]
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
            while body := channel.recv(max_request_bytes + 1):
                check(len(body) <= max_request_bytes and server.poll() is None)
                request(body, channel)
        finally:
            server.kill()


class local_provider:
    max_messages = max_messages
    max_prompt_bytes = max_prompt_bytes

    def __init__(self, directory, model):
        self.directory = directory
        self.model = model
        self.process = None
        self.channel = None
        self.active = False

    def start(self, child):
        command = ["unshare", "--user", "--map-current-user", "--keep-caps", "--net",
                   "--pid", "--fork", "--mount-proc", "--kill-child=KILL", "/bin/sh", "-ec",
                   'ip link set lo up && exec setpriv --inh-caps=-all --ambient-caps=-all '
                   '--bounding-set=-all --no-new-privs "$@"', "local-model",
                   sys.executable, "-I", "-B", Path(__file__).resolve(), str(self.model.fileno()),
                   str(child.fileno())]
        env = {"HOME": self.directory, "TMPDIR": self.directory, "XDG_RUNTIME_DIR": self.directory,
               "PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "LANG": "C.UTF-8"}
        return subprocess.Popen(command, cwd=self.directory, env=env,
                                pass_fds=(self.model.fileno(), child.fileno()),
                                stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def close(self):
        if self.channel is not None:
            self.channel.close()
            self.channel = None
        if self.process is not None:
            # unshare --kill-child tears down PID 1 and its entire server tree.
            self.process.kill()
            self.process.wait()
            self.process = None

    def complete(self, messages):
        return self.stream(messages, lambda _: True)

    def stream(self, messages, progress):
        """Call progress synchronously on each prefix and while waiting. False cancels."""
        check(not self.active and not self.model.closed)
        self.active = True
        try:
            deadline = time.monotonic() + turn_timeout
            body = prompt(messages)
            check(len(body) <= max_request_bytes)
            try:
                if self.process is None:
                    self.channel, child = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
                    with child:
                        self.process = self.start(child)
                self.channel.setblocking(False)
                check(self.channel.send(body) == len(body))
            except (OSError, subprocess.SubprocessError):
                raise RuntimeError("Local inference unavailable.") from None
            text = ""
            while True:
                if time.monotonic() >= deadline:
                    raise RuntimeError("Local inference unavailable.")
                if not progress(text):
                    raise RuntimeError("Local inference cancelled.")
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise RuntimeError("Local inference unavailable.")
                try:
                    self.channel.settimeout(min(remaining, .1))
                    packet = self.channel.recv(max_reply_bytes + 1)
                    if not packet or len(packet) > max_reply_bytes or time.monotonic() >= deadline:
                        raise RuntimeError("Local inference unavailable.")
                    if packet == b"\0":
                        plain_text(text, max_reply_bytes)
                        return text
                    text += packet.decode()
                    plain_text(text, max_reply_bytes, partial=True)
                except TimeoutError:
                    continue
                except (OSError, UnicodeError):
                    raise RuntimeError("Local inference unavailable.") from None
        except BaseException:
            # A cancelled or failed turn can leave unread data on the channel.
            # Never use that worker again, even when the callback itself raised.
            self.close()
            raise
        finally:
            self.active = False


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
            provider = local_provider(directory, stream)
            try:
                yield provider
            finally:
                provider.close()


if __name__ == "__main__":
    with socket.socket(fileno=int(sys.argv[2])) as channel:
        worker(int(sys.argv[1]), channel)
