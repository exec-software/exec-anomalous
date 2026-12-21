"""Run with python3 -B -m unittest discover -s scripts -p test_antimatter_local_model.py."""

from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import MagicMock, Mock, patch

import antimatter_local_model as model


def user(content):
    return {"role": "user", "content": content}


def event(delta, finish=None, **extra):
    data = {"model": model.alias, "id": "turn", "object": "chat.completion.chunk",
            "choices": [{"index": 0, "finish_reason": finish, "delta": delta}], **extra}
    return b"data: " + json.dumps(data).encode() + b"\n\n"


opening = event({"role": "assistant", "content": None})
ending = event({}, "stop")
done = b"data: [DONE]\n\n"


def content(*values):
    return b"".join(event({"content": value}) for value in values)


def parse(events):
    return "".join(model.deltas(BytesIO(events)))


class model_test(unittest.TestCase):
    def test_prompt_is_only_bounded_role_content(self):
        messages = [user("a"), {"role": "assistant", "content": "b"}, user("c")]
        body = json.loads(model.prompt(messages))
        self.assertEqual(body["messages"], messages)
        self.assertEqual(body["model"], model.alias)
        self.assertFalse(body["chat_template_kwargs"]["enable_thinking"])
        self.assertNotIn("tools", body)
        self.assertTrue(body["stream"])
        self.assertFalse(body["cache_prompt"])
        model.prompt([user("é" * (model.max_prompt_bytes // 2))])
        for invalid in ([], [user("\n")], [user("c\x00")], [user("bad\ud800")],
                        [{"role": "assistant", "content": "text"}],
                        [{"role": "system", "content": "text"}, user("question")],
                        [dict(user("a"), attachments=[])], [user("a")] * (model.max_messages + 1),
                        [user("é" * (model.max_prompt_bytes // 2)), user("x")]):
            with self.subTest(invalid=invalid), self.assertRaises(RuntimeError):
                model.prompt(invalid)

    def test_bounded_stream_and_split_crlf(self):
        limit = "é" * (model.max_reply_bytes // 2)
        for fragments, expected in [([limit], limit), (["a\r", "\nb\tc"], "a\nb\tc"),
                                    (["a", " <", "thin", "k is literal <"], "a <think is literal <")]:
            self.assertEqual(parse(opening + content(*fragments) + ending + done), expected)
        for text in (limit + "x", "", " ", "\x00x", "x\x7f", "\x80", "x\r", "\ud800", 2, None):
            with self.subTest(text=text), self.assertRaises(RuntimeError):
                parse(opening + content(text) + ending + done)

    def test_no_tool_fields_or_fragmented_internal_markers(self):
        for marker in model.forbidden:
            stream = model.deltas(BytesIO(opening + content("safe", *marker.upper()) + ending + done))
            self.assertEqual(next(stream), "safe")
            with self.assertRaises(RuntimeError):
                next(stream)
        for fields in ({"reasoning_content": "secret"}, {"tool_calls": [{}]}, {"role": "user"},
                       {"function_call": {}}, {"role": "tool"}):
            with self.subTest(fields=fields), self.assertRaises(RuntimeError):
                parse(opening + event({"content": "text", **fields}) + ending + done)

    def test_no_partial_ambiguous_or_uncorrelated_result(self):
        answer = content("Hi")
        valid = opening + answer + ending + done
        for invalid in (b"", valid[:-1], valid + b"extra", valid + done, opening + answer + done,
                        answer + ending + done, opening + opening + answer + ending + done,
                        opening + answer + event({}, "length") + done,
                        opening + answer + ending + answer + done,
                        opening + event({"content": "x"}, id="other") + ending + done,
                        opening + event({"content": "x"}, model="other") + ending + done,
                        opening + event({}, choices=[]) + ending + done,
                        valid.replace(b'"index": 0', b'"index": 1'),
                        valid.replace(b'"index": 0', b'"index": 1, "index": 0'),
                        content("x" * model.max_event_bytes),
                        opening + content(*(["x"] * 1000)) + ending + done):
            with self.subTest(size=len(invalid)), self.assertRaises(RuntimeError):
                parse(invalid)

    def test_stop_marker_only_after_clean_done_and_eof(self):
        with patch.object(model, "HTTPConnection") as connection:
            response = connection.return_value.getresponse.return_value
            response.status = 302
            with self.assertRaises(RuntimeError):
                model.request(b"{}")
            response.readline.assert_not_called()
            response.status = 200
            response.getheader.return_value = "text/event-stream"
            for suffix in [b"", done + b"extra", done]:
                stream = BytesIO(opening + content("Paris") + ending + suffix)
                response.readline.side_effect = stream.readline
                response.read.side_effect = stream.read
                channel = Mock()
                if suffix == done:
                    model.request(b"{}", channel)
                    self.assertEqual([call.args[0] for call in channel.sendall.call_args_list],
                                     [b"Paris", b"\0"])
                else:
                    with self.assertRaises(RuntimeError):
                        model.request(b"{}", channel)
                    channel.sendall.assert_called_once_with(b"Paris")
            self.assertEqual(connection.return_value.close.call_count, 4)

    def test_pin_both_inputs_and_clean_up(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "llama-server").write_bytes(b"fake")
            gguf = root / "test.gguf"
            gguf.write_bytes(b"weights")
            with self.assertRaisesRegex(RuntimeError, "runtime"), model.local_model(root, gguf):
                self.fail()
            pin = sha256(b"llama-server\0" + sha256(b"fake").digest()).hexdigest()
            with patch.object(model, "runtime_pin", pin):
                with self.assertRaisesRegex(RuntimeError, "model"), model.local_model(root, gguf):
                    self.fail()
                with patch.object(model, "model_pin", sha256(b"weights").hexdigest()):
                    with model.local_model(root, gguf) as provider:
                        private_copy = Path(provider.directory) / "runtime" / "llama-server"
                        (root / "llama-server").write_bytes(b"changed")
                        self.assertEqual(private_copy.read_bytes(), b"fake")
                        self.assertFalse(provider.model.closed)
                    self.assertTrue(provider.model.closed)
                    self.assertFalse(private_copy.parent.parent.exists())

    def test_warm_worker_keeps_prompts_off_argv_and_reports_idle(self):
        with tempfile.TemporaryFile() as stream, patch.object(model.subprocess, "Popen") as launch, \
                patch.object(model.socket, "socketpair") as pair:
            channel, child = pair.return_value = (Mock(), MagicMock())
            provider = model.local_provider("/tmp/test", stream)
            channel.send.side_effect = len
            channel.recv.side_effect = [TimeoutError, b"Pa", b"ris", b"\0", b"Rome", b"\0"]
            updates = []
            self.assertEqual(provider.stream([user("private question")],
                                             lambda text: updates.append(text) is None), "Paris")
            self.assertEqual(updates, ["", "", "Pa", "Paris"])
            self.assertEqual(provider.complete([user("next")]), "Rome")
            launch.assert_called_once()
            command, = launch.call_args.args
            options = launch.call_args.kwargs
            self.assertIn("--net", command)
            self.assertIn("--kill-child=KILL", command)
            self.assertNotIn("private question", str(command))
            self.assertEqual([json.loads(call.args[0])["messages"] for call in channel.send.call_args_list],
                             [[user("private question")], [user("next")]])
            self.assertEqual(options["pass_fds"], (stream.fileno(), child.fileno()))
            self.assertEqual(set(options["env"]), {"PATH", "HOME", "TMPDIR", "XDG_RUNTIME_DIR", "LANG"})
            provider.close()
            launch.return_value.kill.assert_called_once()
            launch.return_value.wait.assert_called_once()
            channel.close.assert_called_once()

    def test_cancel_callback_error_timeout_and_eof_discard_the_worker(self):
        with tempfile.TemporaryFile() as stream, patch.object(model.subprocess, "Popen") as launch, \
                patch.object(model.socket, "socketpair") as pair:
            provider = model.local_provider("/tmp/test", stream)
            channel, child = pair.return_value = (Mock(), MagicMock())
            channel.send.side_effect = len
            channel.recv.side_effect = [b"first", b""]
            with self.assertRaisesRegex(RuntimeError, "cancelled"):
                provider.stream([user("x")], lambda text: not text)
            error = OSError("transport error")
            with self.assertRaises(OSError) as caught:
                provider.stream([user("y")], Mock(side_effect=error))
            self.assertIs(caught.exception, error)
            with patch.object(model, "turn_timeout", 0), self.assertRaises(RuntimeError):
                provider.complete([user("z")])
            with self.assertRaises(RuntimeError):
                provider.complete([user("w")])
            self.assertEqual(launch.call_count, 4)
            self.assertEqual(launch.return_value.kill.call_count, 4)
            self.assertEqual(launch.return_value.wait.call_count, 4)
            self.assertEqual(channel.close.call_count, 4)
            self.assertIsNone(provider.process)
            self.assertIsNone(provider.channel)
            launch.side_effect = FileNotFoundError()
            with self.assertRaisesRegex(RuntimeError, "unavailable"):
                provider.complete([user("no server")])
            self.assertEqual(channel.close.call_count, 5)


if __name__ == "__main__":
    unittest.main()
