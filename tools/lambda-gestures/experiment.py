"""Project shared edges on a disposable nested provider only."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess

here = Path(__file__).resolve().parent

# Fingerprint just the two calculations. Do not guess how to rewrite a new
# implementation, or change the provider's line, text or other primitives.
edits = (
    ("rectangle", r"^\s+if\b",
     "927f9dafe30f95d97bcdf23009e51bd3003f260b8125a17c9348183fe3edc324",
     """    double left = floor((double)x * display.width / 1000);
    double top = floor((double)y * display.height / 1000);
    double right = floor((1000.0 * x + (double)fraction * w) * display.width / 1000000);
    double bottom = floor(((double)y + h) * display.height / 1000);
"""),
    ("per_mille", r"^\}",
     "390db4ae81e5eee516783015874cd0d5e92c9a2f93fcd9b61e96b3d1e2491a5d",
     """    if (extent < 1 || value < 0) return 0;
    if (value < extent) return (int)((1000LL * value + 999) / extent);
    return 1000;
"""),
)


def adjusted(source):
    for name, stop, digest, replacement in edits:
        pattern = rf"\b{name}\([^\n]*\)\s*\{{\n(.*?)(?={stop})"
        matches = list(re.finditer(pattern, source, re.S | re.M))
        if len(matches) != 1 or hashlib.sha256(matches[0][1].encode()).hexdigest() != digest:
            raise ValueError(f"Unsupported provider calculation in {name}")
        start, end = matches[0].span(1)
        source = source[:start] + replacement + source[end:]
    return source


def provider(display, destination, trial, commands=b""):
    """Only write inside a newly created scratch tree."""
    destination.mkdir(mode=0o700)
    native = destination / "native"
    shutil.copytree(display / "native", native)
    if trial:
        target = native / "src/linux_provider.c"
        target.write_text(adjusted(target.read_text()))
    return subprocess.check_output(
        [here / "capture.sh", destination / "run"], input=commands,
        env=dict(os.environ, DISPLAY_ROOT=str(destination)), timeout=120,
    )
