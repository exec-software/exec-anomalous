from __future__ import annotations

import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest

from reference.codec import (
    crc32c,
    decode_trace,
    encode_trace,
    file_header,
    frame_header,
    mode_pixel_rle,
    pixel_run,
    tile_header,
)


eidolon_root = Path(__file__).parents[1]
fixture_path = Path(__file__).parent / "fixtures" / "tiny_trace.json"

block_names = {
    "KEY_PAYLOAD",
    "KEY_MODES",
    "DELTA_PAYLOAD",
    "DELTA_MODES",
    "RLE_PAYLOAD",
    "RLE_MODES",
    "DECODED_KEY",
    "DECODED_DELTA",
    "DECODED_RLE",
}

scalar_names = {
    "CRC32C_STANDARD",
    "KEY_STATUS",
    "KEY_PAYLOAD_CRC32C",
    "DELTA_STATUS",
    "DELTA_PAYLOAD_CRC32C",
    "RLE_STATUS",
    "DECODED_KEY_STATUS",
    "DECODED_DELTA_STATUS",
    "DECODED_RLE_STATUS",
    "MALFORMED_RAW_STATUS",
    "ZERO_RUN_STATUS",
    "RUN_OVERFLOW_STATUS",
    "UNKNOWN_MODE_STATUS",
    "TRAILING_STATUS",
    "TEMPORAL_KEY_STATUS",
}


def _fixture() -> tuple[int, int, list[bytes]]:
    document = json.loads(fixture_path.read_text(encoding="utf-8"))
    return (
        document["width"],
        document["height"],
        [bytes.fromhex(value) for value in document["frames_hex"]],
    )


def _resolve_tool(environment_name: str, executable_name: str) -> Path | None:
    configured = os.environ.get(environment_name)
    candidates = [] if configured is None else [Path(configured)]
    candidates.extend(
        (
            eidolon_root / "sdk" / executable_name,
            eidolon_root.parent.parent
            / "exec-ny"
            / "build"
            / "cmake"
            / "bin"
            / executable_name,
        )
    )
    for candidate in candidates:
        if candidate.is_file() and os.access(candidate, os.X_OK):
            return candidate.resolve()
    return None


def _parse_evidence(stdout: str) -> dict[str, int | bytes | tuple[int, ...]]:
    lines = stdout.splitlines()
    parsed: dict[str, int | bytes | tuple[int, ...]] = {}
    offset = 0
    while offset < len(lines):
        label = lines[offset]
        offset += 1
        if label in parsed:
            raise AssertionError(f"Ny evidence repeats {label}")
        if label not in block_names and label not in scalar_names:
            raise AssertionError(f"Ny evidence contains unknown label {label!r}")
        if offset >= len(lines):
            raise AssertionError(f"Ny evidence omits the value for {label}")
        value = int(lines[offset], 10)
        offset += 1
        if label in block_names:
            if value < 0 or value > len(lines) - offset:
                raise AssertionError(f"Ny evidence gives an invalid length for {label}")
            values = tuple(int(item, 10) for item in lines[offset : offset + value])
            if any(item < 0 or item > 255 for item in values):
                raise AssertionError(f"Ny evidence gives a non-octet in {label}")
            offset += value
            parsed[label] = values if label.endswith("_MODES") else bytes(values)
        else:
            parsed[label] = value

    expected_names = block_names | scalar_names
    if parsed.keys() != expected_names:
        missing = sorted(expected_names - parsed.keys())
        raise AssertionError(f"Ny evidence omits labels: {missing}")
    return parsed


def _oracle_payloads() -> tuple[list[bytes], list[tuple[int, ...]], list[bytes]]:
    width, height, frames = _fixture()
    encoded = encode_trace(
        width,
        height,
        frames,
        tile_width=4,
        tile_height=2,
        timestamps=(0, 16),
        durations=(16, 16),
    )
    decoded = decode_trace(encoded)
    payloads: list[bytes] = []
    offset = file_header.size
    for _ in frames:
        fields = frame_header.unpack(encoded[offset : offset + frame_header.size])
        offset += frame_header.size
        payload_size = fields[7]
        payloads.append(encoded[offset : offset + payload_size])
        offset += payload_size
    return payloads, [frame.tile_modes for frame in decoded.frames], frames


def _run_ny_route(
    compiler: Path, interpreter: Path, directory: Path, binary: bool
) -> dict[str, int | bytes | tuple[int, ...]]:
    route_name = "binary" if binary else "text"
    output = directory / f"eidolon-{route_name}.nil"
    command = [
        str(compiler),
        "--no-stdlib",
        "--no-bundle",
    ]
    if binary:
        command.append("--emit-binary-nil")
    command.extend(
        (
            "-o",
            str(output),
            str(eidolon_root / "src" / "main.ny"),
            str(eidolon_root / "src" / "codec.ny"),
        )
    )
    subprocess.run(command, cwd=eidolon_root, check=True, capture_output=True, text=True)
    completed = subprocess.run(
        [str(interpreter), str(output)],
        cwd=eidolon_root,
        check=True,
        capture_output=True,
        text=True,
    )
    if completed.stderr:
        raise AssertionError(f"{route_name} nyinterpreter wrote stderr: {completed.stderr}")
    return _parse_evidence(completed.stdout)


class ny_codec_tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        compiler = _resolve_tool("NY_COMPILER", "nycompiler")
        interpreter = _resolve_tool("NY_INTERPRETER", "nyinterpreter")
        if compiler is None or interpreter is None:
            raise unittest.SkipTest(
                "a project SDK or sibling Ny build is required for Ny conformance"
            )
        temporary = tempfile.TemporaryDirectory(prefix="eidolon-ny-")
        cls.addClassCleanup(temporary.cleanup)
        directory = Path(temporary.name)
        cls.text_evidence = _run_ny_route(compiler, interpreter, directory, False)
        cls.binary_evidence = _run_ny_route(compiler, interpreter, directory, True)

    def test_text_and_binary_nil_are_identical(self) -> None:
        self.assertEqual(self.text_evidence, self.binary_evidence)

    def test_crc32c_matches_oracle(self) -> None:
        evidence = self.binary_evidence
        self.assertEqual(evidence["CRC32C_STANDARD"], crc32c(b"123456789"))
        self.assertEqual(evidence["CRC32C_STANDARD"], 0xE3069283)
        self.assertEqual(
            evidence["KEY_PAYLOAD_CRC32C"], crc32c(evidence["KEY_PAYLOAD"])
        )
        self.assertEqual(
            evidence["DELTA_PAYLOAD_CRC32C"], crc32c(evidence["DELTA_PAYLOAD"])
        )

    def test_key_and_delta_payloads_match_oracle_byte_for_byte(self) -> None:
        payloads, modes, _ = _oracle_payloads()
        evidence = self.binary_evidence
        self.assertEqual(evidence["KEY_PAYLOAD"], payloads[0])
        self.assertEqual(evidence["DELTA_PAYLOAD"], payloads[1])
        self.assertEqual(evidence["KEY_MODES"], modes[0])
        self.assertEqual(evidence["DELTA_MODES"], modes[1])
        self.assertEqual(evidence["KEY_STATUS"], 0)
        self.assertEqual(evidence["DELTA_STATUS"], 0)

    def test_pixel_rle_payload_matches_oracle_layout(self) -> None:
        pixel_payload = pixel_run.pack(3, b"\x01\x02\x03") + pixel_run.pack(
            1, b"\x04\x05\x06"
        )
        expected = tile_header.pack(mode_pixel_rle, len(pixel_payload)) + pixel_payload
        self.assertEqual(self.binary_evidence["RLE_PAYLOAD"], expected)
        self.assertEqual(self.binary_evidence["RLE_MODES"], (mode_pixel_rle,))
        self.assertEqual(self.binary_evidence["RLE_STATUS"], 0)

    def test_ny_decoder_reconstructs_exact_oracle_frames(self) -> None:
        _, _, frames = _oracle_payloads()
        evidence = self.binary_evidence
        self.assertEqual(evidence["DECODED_KEY"], frames[0])
        self.assertEqual(evidence["DECODED_DELTA"], frames[1])
        self.assertEqual(
            evidence["DECODED_RLE"],
            bytes((1, 2, 3, 1, 2, 3, 1, 2, 3, 4, 5, 6)),
        )
        self.assertEqual(evidence["DECODED_KEY_STATUS"], 0)
        self.assertEqual(evidence["DECODED_DELTA_STATUS"], 0)
        self.assertEqual(evidence["DECODED_RLE_STATUS"], 0)

    def test_ny_decoder_rejects_malformed_tile_records(self) -> None:
        evidence = self.binary_evidence
        self.assertEqual(evidence["MALFORMED_RAW_STATUS"], 6)
        self.assertEqual(evidence["ZERO_RUN_STATUS"], 7)
        self.assertEqual(evidence["RUN_OVERFLOW_STATUS"], 8)
        self.assertEqual(evidence["UNKNOWN_MODE_STATUS"], 5)
        self.assertEqual(evidence["TRAILING_STATUS"], 12)
        self.assertEqual(evidence["TEMPORAL_KEY_STATUS"], 10)


if __name__ == "__main__":
    unittest.main()
