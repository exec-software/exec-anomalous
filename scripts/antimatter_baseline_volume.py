"""Private Linux LUKS disk for the Anomalous Antimatter preview.

Only QEMU and qemu-img inherit the sealed key descriptor. A persistent profile
uses the desktop Secret Service. Ephemeral runs never call the Secret Service.
"""

from contextlib import ExitStack
import fcntl
import json
import os
from pathlib import Path
import re
import secrets
import stat
import subprocess
import tempfile
import uuid


_size = 2048 * 512
_start = 32 * 512
_first_data = 33 * 512
_end = 291 * 512
# Match native_storage_device's 24 additional pages. Only the guest validates
# slot contents. Every 72-sector stride ends in six immutable guard sectors.
_history_start = 320 * 512
_history_stride = 72 * 512
_history_guards = tuple(slice(start + 66 * 512, start + _history_stride)
                        for start in range(_history_start, _size, _history_stride))
_app = "org.anomalous.antimatter.native-preview"
_qemu_img = "qemu-img"
_secret_tool = "secret-tool"


def _proc(fd):
    return f"/proc/self/fd/{fd}"


def _run(command, *, fds=(), data=None):
    # No inherited stdin, shell, secret material in argv, or tool output in
    # exceptions. The Secret Service may need to unlock the login keyring.
    result = subprocess.run(command, pass_fds=fds, input=data or b"",
                            capture_output=True, timeout=90, check=False)
    if result.returncode:
        if command[0] == _secret_tool:
            raise RuntimeError("Cannot access the preview key in the desktop Secret Service.")
        raise RuntimeError("QEMU could not open or validate the encrypted preview disk.")
    return result.stdout


def _keyring(disk_uuid, new_key=None):
    attributes = ["application", _app, "volume", disk_uuid]
    if new_key is not None:
        _run([_secret_tool, "store", "--label=Anomalous Antimatter preview", *attributes],
             data=new_key)
    key = _run([_secret_tool, "lookup", *attributes]).removesuffix(b"\n")
    if not re.fullmatch(rb"[0-9a-f]{64}", key) or (
            new_key is not None and not secrets.compare_digest(key, new_key)):
        raise RuntimeError("The desktop key for this preview disk is unavailable.")
    return key


def _memory(stack, name, data=None):
    fd = os.memfd_create(name, os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
    stack.callback(os.close, fd)
    if data is not None:
        if os.write(fd, data) != len(data):
            raise RuntimeError("Incomplete write to private memory.")
        os.lseek(fd, 0, os.SEEK_SET)
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS, fcntl.F_SEAL_WRITE | fcntl.F_SEAL_SHRINK
                    | fcntl.F_SEAL_GROW | fcntl.F_SEAL_SEAL)
    return fd


def _check_file(path, fd):
    meta = os.fstat(fd)
    if (not stat.S_ISREG(meta.st_mode) or meta.st_uid != os.getuid()
            or meta.st_nlink != 1 or meta.st_mode & 0o077
            or not os.path.samestat(meta, path.lstat())):
        raise RuntimeError("Expected a private, owner-only preview file.")


def _open(stack, path, *, create=False):
    flags = os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC
    fd = os.open(path, flags | (os.O_CREAT if create else 0), 0o600)
    stack.callback(os.close, fd)
    _check_file(path, fd)
    return fd


def _identify(fd):
    result = _run([_qemu_img, "info", "-f", "luks", "--output=json", _proc(fd)], fds=(fd,))
    info = json.loads(result)
    details = info["format-specific"]["data"]
    if (info["format"] != "luks" or info["virtual-size"] != _size
            or details["payload-offset"] + _size != os.fstat(fd).st_size
            or details["cipher-alg"] != "aes-256" or details["cipher-mode"] != "xts"):
        raise RuntimeError("Unexpected encrypted preview geometry or format.")
    return str(uuid.UUID(details["uuid"]))


class encrypted_volume:
    """Use with a private parent directory. Only the guest writes the conversation slots."""

    def __init__(self, path, *, persistent, history=False):
        self.path = Path(path)
        self.lock_path = self.path.with_name(self.path.name + ".lock")
        # Same nonzero guard sectors as the native-renderer-baseline smoke.
        # A new volume has only the v2 marker and empty publication slots.
        self.seed = (b"\xa5" * _start + b"ANMCVOL2" + bytes(_end - _start - 8)
                     + b"\xa5" * (_size - _end))
        self.persistent = persistent
        self.history = history
        self._stack = ExitStack()

    def __enter__(self):
        try:
            parent = self.path.parent.lstat()
            if (not stat.S_ISDIR(parent.st_mode) or parent.st_uid != os.getuid()
                    or parent.st_mode & 0o077):
                raise RuntimeError("Expected a private, owner-only preview directory.")
            self._lock = _open(self._stack, self.lock_path, create=True)
            try:
                fcntl.flock(self._lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise RuntimeError("This preview profile is already in use.") from None
            try:
                self._disk = _open(self._stack, self.path)
            except FileNotFoundError:
                self._provision()
                self.initial = self.seed
            else:
                if not self.persistent:
                    raise RuntimeError("An ephemeral run requires a fresh temporary volume.")
                key = _keyring(_identify(self._disk))
                self._key = _memory(self._stack, "preview-key", key)
                self.initial = self.read()
            return self
        except BaseException:
            self._stack.close()
            raise

    def __exit__(self, *exc):
        self._stack.close()

    def _provision(self):
        key = secrets.token_hex(32).encode("ascii")
        self._key = _memory(self._stack, "preview-key", key)
        with ExitStack() as temporary:
            seed = _memory(temporary, "preview-template", self.seed)
            image = temporary.enter_context(tempfile.NamedTemporaryFile(dir=self.path.parent))
            self._disk = image.fileno()
            _run([_qemu_img, "convert", "--object", self._secret, "-f", "raw", "-O", "luks",
                  "-o", "key-secret=preview", _proc(seed), _proc(self._disk)],
                 fds=(*self.pass_fds, seed))
            os.fsync(self._disk)
            disk_uuid = _identify(self._disk)
            if self.read() != self.seed:
                raise RuntimeError("Encrypted preview provisioning did not verify.")
            if self.persistent:
                _keyring(disk_uuid, key)
            os.link(image.name, self.path)
        # Publication never replaces a concurrent file. Persist the new
        # directory entry after removing the temporary name.
        directory = os.open(self.path.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        try:
            os.fsync(directory)
        finally:
            os.close(directory)
        self._disk = _open(self._stack, self.path)

    @property
    def _secret(self):
        return f"secret,id=preview,file={_proc(self._key)}"

    @property
    def pass_fds(self):
        return self._key, self._disk

    @property
    def qemu_args(self):
        return ["-object", self._secret, "-drive",
                f"if=none,id=proof_data,file={_proc(self._disk)},format=luks,key-secret=preview,"
                "cache=writeback,cache.no-flush=off,werror=report,rerror=report"]

    def read(self):
        """Check immutable sectors on open and after guest exit, using anonymous memory."""
        with ExitStack() as temporary:
            out = _memory(temporary, "preview-readback")
            image = f"driver=luks,key-secret=preview,file.driver=file,file.filename={_proc(self._disk)}"
            _run([_qemu_img, "convert", "--object", self._secret, "--image-opts",
                  "-O", "raw", image, _proc(out)], fds=(*self.pass_fds, out))
            raw = os.pread(out, _size + 1, 0)
        if (len(raw) != _size or raw[:_first_data] != self.seed[:_first_data]
                or raw[_end:_history_start] != self.seed[_end:_history_start]
                or any(raw[guard] != self.seed[guard] for guard in _history_guards)):
            raise RuntimeError("The encrypted preview disk failed its guard checks.")
        if not self.history and raw[_history_start:] != self.seed[_history_start:]:
            raise RuntimeError("The encrypted preview disk failed its guard checks. "
                               "If this profile uses paged history, reopen it with --history.")
        return raw
