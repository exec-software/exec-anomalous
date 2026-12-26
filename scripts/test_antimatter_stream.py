"""Exercise the launcher side of the opt-in method-12 exchange without QEMU."""

import struct
import unittest
from unittest.mock import Mock, patch

import preview_native_antimatter as preview


def ack(sequence, used, status=0, *, magic=b"ANMSA001", request=7, reserved=0):
    return struct.pack("<8sQHHHH", magic, request, sequence, used, status, reserved)


class stream_test(unittest.TestCase):
    def turn(self, *replies):
        self.bridge = Mock()
        self.bridge.recv.side_effect = [ack(0, 0), *replies]
        return preview.reply_stream(self.bridge, 7)

    def records(self):
        packets = b"".join(call.args[0] for call in self.bridge.sendall.call_args_list)
        records = []
        used = 0
        for seq, packet in enumerate(struct.iter_unpack("<8sQHHHH128s", packets), 1):
            magic, request, sequence, offset, opcode, size, body = packet
            self.assertEqual((magic, request, sequence, offset), (b"ANMST001", 7, seq, used))
            self.assertEqual(body[size:], bytes(128 - size))
            records.append((opcode, body[:size].decode()))
            used += size
        return records

    def test_flush_coalesced_prefix_at_scalar_boundaries(self):
        first = "a" * 127
        answer = first + "🪐" + "x"
        turn = self.turn(ack(1, 127), ack(2, 131), ack(3, 132), ack(4, 132, 3))

        def generate(messages, progress):
            self.assertTrue(progress(answer[:-1]))
            self.assertTrue(progress(answer))
            return answer

        with patch.object(preview.time, "monotonic", return_value=10):
            self.assertEqual(turn.generate(Mock(stream=generate), []), answer)
        self.assertEqual(self.records(), [(0, first), (0, "🪐"), (0, "x"), (1, "")])
        self.assertEqual(turn.updates, 3)

    def test_refuse_bad_receipt_before_another_record(self):
        for response in (ack(1, 1, magic=b"ANMRS001"), ack(1, 1, request=8), ack(2, 1),
                         ack(1, 2), ack(1, 1, 3), ack(1, 1, 4), ack(1, 1, reserved=1), b""):
            with self.subTest(response=response):
                turn = self.turn(response)
                with self.assertRaises(ValueError):
                    turn.progress("x")
                self.assertEqual(self.records(), [(0, "x")])

    def test_cancel_on_ready_or_heartbeat_never_finishes(self):
        bridge = Mock()
        bridge.recv.return_value = ack(0, 0, 1)
        provider = Mock()
        self.assertEqual(preview.reply_stream(bridge, 7).generate(provider, []), "")
        provider.stream.assert_not_called()
        bridge.sendall.assert_not_called()
        turn = self.turn(ack(1, 0, 1))
        self.assertFalse(turn.progress(""))
        self.assertFalse(turn.progress("late"))
        self.assertEqual(self.records(), [(0, "")])

    def test_cancel_on_finish_discards_all_text(self):
        turn = self.turn(ack(1, 1), ack(2, 1, 1))
        provider = Mock(stream=lambda _, progress: "x" if progress("x") else "")
        self.assertEqual(turn.generate(provider, []), "")
        self.assertEqual(turn.status, 1)
        self.assertEqual(self.records(), [(0, "x"), (1, "")])

    def test_failure_replacement_or_overflow_only_aborts(self):
        for bad in (None, "replace", "prefix" + "y" * 2048):
            turn = self.turn(ack(1, 6), ack(2, 6, 2))

            def generate(messages, progress):
                self.assertTrue(progress("prefix"))
                if bad is None:
                    raise RuntimeError()
                progress(bad)
                return bad

            self.assertEqual(turn.generate(Mock(stream=generate), []), "")
            self.assertEqual(self.records(), [(0, "prefix"), (2, "")])


if __name__ == "__main__":
    unittest.main()
