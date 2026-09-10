from __future__ import annotations

from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest

from reference.codec import (
    file_header,
    file_header_prefix,
    frame_header,
    frame_header_prefix,
    mode_pixel_rle,
    mode_raw,
    mode_unchanged,
    mode_xor_rle,
    pixel_run,
    tile_header,
    default_limits,
    eidolon_error,
    crc32c,
    decode_trace,
    encode_trace,
    read_ppm,
    write_ppm,
)


fixture_path = Path(__file__).parent / "fixtures" / "tiny_trace.json"
eidolon_root = Path(__file__).parents[1]


def _fixture() -> tuple[int, int, list[bytes], str]:
    document = json.loads(fixture_path.read_text(encoding="utf-8"))
    return (
        document["width"],
        document["height"],
        [bytes.fromhex(value) for value in document["frames_hex"]],
        document["expected_sha256"],
    )


def _replace_file_header(encoded: bytes, field: int, value: int) -> bytes:
    fields = list(file_header.unpack(encoded[: file_header.size]))
    fields[field] = value
    prefix = file_header_prefix.pack(*fields[:-1])
    return prefix + struct.pack("<I", crc32c(prefix)) + encoded[file_header.size :]


def _replace_first_frame_payload(encoded: bytes, payload: bytes) -> bytes:
    frame_offset = file_header.size
    fields = list(
        frame_header.unpack(encoded[frame_offset : frame_offset + frame_header.size])
    )
    old_payload_size = fields[7]
    fields[7] = len(payload)
    fields[8] = crc32c(payload)
    prefix = frame_header_prefix.pack(*fields[:-1])
    packed_header = prefix + struct.pack("<I", crc32c(prefix))
    old_payload_end = frame_offset + frame_header.size + old_payload_size
    return encoded[:frame_offset] + packed_header + payload + encoded[old_payload_end:]


class codec_tests(unittest.TestCase):
    def test_crc32c_standard_vector(self) -> None:
        self.assertEqual(crc32c(b"123456789"), 0xE3069283)

    def test_fixture_round_trip_and_golden_digest(self) -> None:
        width, height, frames, expected_sha256 = _fixture()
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
        self.assertEqual([frame.pixels for frame in decoded.frames], frames)
        self.assertEqual(hashlib.sha256(encoded).hexdigest(), expected_sha256)

    def test_encoding_is_deterministic(self) -> None:
        width, height, frames, _ = _fixture()
        arguments = {
            "tile_width": 4,
            "tile_height": 2,
            "timestamps": (3, 19),
            "durations": (16, 16),
        }
        self.assertEqual(
            encode_trace(width, height, frames, **arguments),
            encode_trace(width, height, frames, **arguments),
        )

    def test_edge_tiles_and_temporal_modes_round_trip(self) -> None:
        width = 19
        height = 17
        first = bytes(
            component
            for y in range(height)
            for x in range(width)
            for component in ((x * 13) & 0xFF, (y * 17) & 0xFF, (x ^ y) & 0xFF)
        )
        second = bytearray(first)
        for y in range(8):
            for x in range(8):
                offset = (y * width + x) * 3
                second[offset] ^= 0xFF
        encoded = encode_trace(
            width,
            height,
            (first, bytes(second), bytes(second)),
            tile_width=8,
            tile_height=8,
            keyframe_interval=20,
        )
        decoded = decode_trace(encoded)
        self.assertEqual(
            [frame.pixels for frame in decoded.frames],
            [first, bytes(second), bytes(second)],
        )
        temporal_modes = decoded.frames[1].tile_modes + decoded.frames[2].tile_modes
        self.assertTrue(
            mode_unchanged in temporal_modes or mode_xor_rle in temporal_modes
        )

    def test_header_corruption_is_rejected(self) -> None:
        width, height, frames, _ = _fixture()
        encoded = bytearray(encode_trace(width, height, frames))
        encoded[20] ^= 1
        with self.assertRaisesRegex(eidolon_error, "header CRC32C"):
            decode_trace(encoded)

    def test_payload_corruption_is_rejected(self) -> None:
        width, height, frames, _ = _fixture()
        encoded = bytearray(encode_trace(width, height, frames))
        encoded[-1] ^= 1
        with self.assertRaisesRegex(eidolon_error, "payload CRC32C"):
            decode_trace(encoded)

    def test_decoded_crc_detects_validly_reframed_corruption(self) -> None:
        pixels = bytes(range(3 * 4 * 4))
        encoded = encode_trace(4, 4, (pixels,), tile_width=4, tile_height=4)
        payload_offset = file_header.size + frame_header.size
        frame_fields = frame_header.unpack(
            encoded[file_header.size : payload_offset]
        )
        payload_size = frame_fields[7]
        payload = bytearray(encoded[payload_offset : payload_offset + payload_size])
        self.assertEqual(payload[0], mode_raw)
        payload[-1] ^= 1
        corrupted = _replace_first_frame_payload(encoded, bytes(payload))
        with self.assertRaisesRegex(eidolon_error, "decoded CRC32C"):
            decode_trace(corrupted)

    def test_unknown_tile_mode_is_rejected_after_crc_validation(self) -> None:
        pixels = bytes(range(3 * 4 * 4))
        encoded = encode_trace(4, 4, (pixels,), tile_width=4, tile_height=4)
        payload_offset = file_header.size + frame_header.size
        frame_fields = frame_header.unpack(
            encoded[file_header.size : payload_offset]
        )
        payload_size = frame_fields[7]
        payload = bytearray(encoded[payload_offset : payload_offset + payload_size])
        payload[0] = 0xFF
        corrupted = _replace_first_frame_payload(encoded, bytes(payload))
        with self.assertRaisesRegex(eidolon_error, "unknown tile mode"):
            decode_trace(corrupted)

    def test_zero_length_xor_run_is_rejected(self) -> None:
        first = bytes((10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120))
        second = bytearray(first)
        second[0] = 11
        encoded = encode_trace(2, 2, (first, second), tile_width=2, tile_height=2)
        first_header_offset = file_header.size
        first_fields = frame_header.unpack(
            encoded[first_header_offset : first_header_offset + frame_header.size]
        )
        second_header_offset = first_header_offset + frame_header.size + first_fields[7]
        second_payload_offset = second_header_offset + frame_header.size
        second_fields = list(
            frame_header.unpack(
                encoded[second_header_offset : second_payload_offset]
            )
        )
        payload = bytearray(
            encoded[second_payload_offset : second_payload_offset + second_fields[7]]
        )
        self.assertEqual(payload[0], mode_xor_rle)
        struct.pack_into("<H", payload, 5, 0)
        second_fields[8] = crc32c(payload)
        prefix = frame_header_prefix.pack(*second_fields[:-1])
        new_header = prefix + struct.pack("<I", crc32c(prefix))
        corrupted = (
            encoded[:second_header_offset]
            + new_header
            + payload
            + encoded[second_payload_offset + second_fields[7] :]
        )
        with self.assertRaisesRegex(eidolon_error, "zero-length run"):
            decode_trace(corrupted)

    def test_unknown_file_flags_are_rejected(self) -> None:
        width, height, frames, _ = _fixture()
        encoded = encode_trace(width, height, frames)
        with self.assertRaisesRegex(eidolon_error, "unknown flags"):
            decode_trace(_replace_file_header(encoded, 3, 1))

    def test_declared_resource_limit_is_enforced(self) -> None:
        width, height, frames, _ = _fixture()
        encoded = encode_trace(width, height, frames)
        with self.assertRaisesRegex(eidolon_error, "frame count"):
            decode_trace(encoded, limits=replace(default_limits, max_frames=1))
        with self.assertRaisesRegex(eidolon_error, "container"):
            decode_trace(
                encoded,
                limits=replace(default_limits, max_container_bytes=len(encoded) - 1),
            )
        with self.assertRaisesRegex(eidolon_error, "container"):
            encode_trace(
                width,
                height,
                frames,
                limits=replace(default_limits, max_container_bytes=64),
            )

    def test_aggregate_budget_precedes_frame_materialization(self) -> None:
        class forbidden_frame:
            def __bytes__(self) -> bytes:
                raise AssertionError("an over-budget frame was materialized")

        with self.assertRaisesRegex(eidolon_error, "total decoded bytes"):
            encode_trace(
                1,
                1,
                (forbidden_frame(), forbidden_frame()),
                limits=replace(default_limits, max_total_decoded_bytes=5),
            )

    def test_encoder_rejects_non_integer_wire_values(self) -> None:
        with self.assertRaisesRegex(eidolon_error, "width.*u32"):
            encode_trace(1.0, 1, (bytes(3),))  # type: ignore[arg-type]
        with self.assertRaisesRegex(eidolon_error, "duration.*u32"):
            encode_trace(1, 1, (bytes(3),), durations=(True,))
        with self.assertRaisesRegex(eidolon_error, "keyframe interval"):
            encode_trace(
                1,
                1,
                (bytes(3),),
                keyframe_interval=1.5,  # type: ignore[arg-type]
            )

    def test_pixel_rle_run_bounds_are_rejected(self) -> None:
        pixels = bytes((1, 2, 3)) * 4
        encoded = encode_trace(2, 2, (pixels,), tile_width=2, tile_height=2)
        cases = (
            (0, "zero-length run"),
            (3, "does not fill"),
            (5, "exceeds"),
        )
        for run, message in cases:
            with self.subTest(run=run):
                run_payload = pixel_run.pack(run, b"\x01\x02\x03")
                payload = (
                    tile_header.pack(mode_pixel_rle, len(run_payload)) + run_payload
                )
                corrupted = _replace_first_frame_payload(encoded, payload)
                with self.assertRaisesRegex(eidolon_error, message):
                    decode_trace(corrupted)

    def test_truncation_and_trailing_data_are_rejected(self) -> None:
        width, height, frames, _ = _fixture()
        encoded = encode_trace(width, height, frames)
        with self.assertRaisesRegex(eidolon_error, "truncated"):
            decode_trace(encoded[:-1])
        with self.assertRaisesRegex(eidolon_error, "trailing"):
            decode_trace(encoded + b"x")

    def test_ppm_round_trip_and_comment_header(self) -> None:
        width, height, frames, _ = _fixture()
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "frame.ppm"
            write_ppm(path, width, height, frames[0])
            self.assertEqual(read_ppm(path), (width, height, frames[0]))
            path.write_bytes(
                f"P6\n# qemu-compatible comment\n{width} {height}\n255\n".encode(
                    "ascii"
                )
                + frames[0]
            )
            self.assertEqual(read_ppm(path), (width, height, frames[0]))

    def test_ppm_noncanonical_number_and_oversized_header_are_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "bad.ppm"
            path.write_bytes(b"P6\n1_0 1\n255\n" + bytes(30))
            with self.assertRaisesRegex(eidolon_error, "non-decimal"):
                read_ppm(path)
            path.write_bytes(b"P6\n#" + b"x" * 5000 + b"\n1 1\n255\n\x00\x00\x00")
            with self.assertRaisesRegex(eidolon_error, "header exceeds"):
                read_ppm(path)

    @unittest.skipUnless(hasattr(os, "mkfifo"), "FIFO test requires POSIX")
    def test_ppm_rejects_special_files_without_blocking(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "frame.fifo"
            os.mkfifo(path)
            with self.assertRaisesRegex(eidolon_error, "not a regular file"):
                read_ppm(path)

    def test_cli_failure_does_not_echo_input_path(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            private_path = Path(directory) / "sensitive-frame-trace.eidolon"
            rejected = subprocess.run(
                [
                    sys.executable,
                    "-m",
                    "reference.cli",
                    "inspect",
                    str(private_path),
                ],
                cwd=eidolon_root,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertEqual(rejected.returncode, 2)
            self.assertNotIn(str(private_path), rejected.stderr)

    def test_cli_encode_inspect_decode(self) -> None:
        width, height, frames, _ = _fixture()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            inputs = []
            for index, pixels in enumerate(frames):
                path = root / f"input-{index}.ppm"
                write_ppm(path, width, height, pixels)
                inputs.append(path)
            encoded = root / "trace.eidolon"
            subprocess.run(
                [
                    sys.executable,
                    "-m",
                    "reference.cli",
                    "encode",
                    str(encoded),
                    *(str(path) for path in inputs),
                    "--tile-width",
                    "4",
                    "--tile-height",
                    "2",
                ],
                cwd=eidolon_root,
                check=True,
                capture_output=True,
                text=True,
            )
            inspected = subprocess.run(
                [sys.executable, "-m", "reference.cli", "inspect", str(encoded)],
                cwd=eidolon_root,
                check=True,
                capture_output=True,
                text=True,
            )
            self.assertEqual(json.loads(inspected.stdout)["frames"], 2)
            output = root / "decoded"
            subprocess.run(
                [
                    sys.executable,
                    "-m",
                    "reference.cli",
                    "decode",
                    str(encoded),
                    str(output),
                ],
                cwd=eidolon_root,
                check=True,
                capture_output=True,
                text=True,
            )
            self.assertEqual(read_ppm(output / "frame-000000.ppm")[2], frames[0])
            self.assertEqual(read_ppm(output / "frame-000001.ppm")[2], frames[1])

            dangling_output = root / "dangling-output"
            dangling_output.symlink_to("missing-target", target_is_directory=True)
            rejected = subprocess.run(
                [
                    sys.executable,
                    "-m",
                    "reference.cli",
                    "decode",
                    str(encoded),
                    str(dangling_output),
                ],
                cwd=eidolon_root,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertEqual(rejected.returncode, 2)
            self.assertIn("destination already exists", rejected.stderr)
            self.assertTrue(dangling_output.is_symlink())


if __name__ == "__main__":
    unittest.main()
