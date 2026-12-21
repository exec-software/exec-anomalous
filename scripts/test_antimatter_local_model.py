"""Run with python3 -B -m unittest discover -s scripts -p test_antimatter_local_model.py."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import antimatter_local_model as model


def user(content):
    return {"role": "user", "content": content}


def completion(text="Paris", **fields):
    return {"model": model.alias, "choices": [{"finish_reason": "stop", "message": {
        "role": "assistant", "content": text, **fields}}]}


class model_test(unittest.TestCase):
    def test_prompt_is_only_bounded_role_content(self):
        messages = [user("a"), {"role": "assistant", "content": "b"}, user("c")]
        body = json.loads(model.prompt(messages))
        self.assertEqual(body["messages"], messages)
        self.assertEqual(body["model"], model.alias)
        self.assertFalse(body["chat_template_kwargs"]["enable_thinking"])
        self.assertNotIn("tools", body)
        model.prompt([user("é" * (model.max_prompt_bytes // 2))])
        for invalid in ([], [user("\n")], [user("c\x00")], [user("bad\ud800")],
                        [{"role": "assistant", "content": "text"}],
                        [{"role": "system", "content": "text"}, user("question")],
                        [dict(user("a"), attachments=[])], [user("a")] * (model.max_messages + 1),
                        [user("é" * (model.max_prompt_bytes // 2)), user("x")]):
            with self.subTest(invalid=invalid), self.assertRaises(RuntimeError):
                model.prompt(invalid)

    def test_bounded_complete_text_only(self):
        limit = "é" * (model.max_reply_bytes // 2)
        self.assertEqual(model.reply(completion(limit)), limit)
        self.assertEqual(model.reply(completion("a\r\nb\tc")), "a\nb\tc")
        for text in (limit + "x", "", " ", "\x00x", "x\x7f", "\x80", "x\r", "\ud800", 2, None,
                     "<Think>secret</think>", "hidden</think>ok", "<tool_call>", "<|im_end|>"):
            with self.subTest(text=text), self.assertRaises(RuntimeError):
                model.reply(completion(text))
        for fields in ({"reasoning_content": "secret"}, {"tool_calls": [{}]}, {"role": "user"},
                       {"function_call": {}}, {"role": "tool"}):
            with self.subTest(fields=fields), self.assertRaises(RuntimeError):
                model.reply(completion(**fields))

    def test_no_partial_or_ambiguous_result(self):
        choice = completion()["choices"][0]
        for invalid in (None, {}, dict(completion(), model="foreign"), {"choices": [choice]},
                        dict(completion(), choices=[]), dict(completion(), choices=[choice, choice]),
                        dict(completion(), choices=[dict(choice, finish_reason="length")])):
            with self.subTest(invalid=invalid), self.assertRaises(RuntimeError):
                model.reply(invalid)

    def test_no_redirect_or_oversized_http_body(self):
        with patch.object(model, "HTTPConnection") as connection:
            response = connection.return_value.getresponse.return_value
            response.status = 302
            with self.assertRaises(RuntimeError):
                model.request(b"{}")
            response.read.assert_not_called()
            response.status = 200
            response.read.return_value = b"x" * (model.max_http_bytes + 1)
            with self.assertRaises(RuntimeError):
                model.request(b"{}")
            response.read.assert_called_once_with(model.max_http_bytes + 1)
            self.assertEqual(connection.return_value.close.call_count, 2)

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

    def test_private_request_and_finite_deadline(self):
        with tempfile.TemporaryFile() as stream, patch.object(model.subprocess, "run") as run:
            provider = model.local_provider("/tmp/test", stream)
            run.return_value.stdout = b"Paris"
            self.assertEqual(provider.complete([user("private question")]), "Paris")
            command, = run.call_args.args
            options = run.call_args.kwargs
            self.assertIn("--net", command)
            self.assertIn("--kill-child=KILL", command)
            self.assertNotIn("private question", str(command))
            self.assertIn(b"private question", options["input"])
            self.assertEqual(options["pass_fds"], (stream.fileno(),))
            self.assertEqual(set(options["env"]), {"PATH", "HOME", "TMPDIR", "XDG_RUNTIME_DIR", "LANG"})
            self.assertEqual(options["timeout"], model.turn_timeout)
            for error in (FileNotFoundError(), subprocess.CalledProcessError(1, command),
                          subprocess.TimeoutExpired(command, 1)):
                run.reset_mock()
                run.side_effect = error
                with self.assertRaisesRegex(RuntimeError, "unavailable"):
                    provider.complete([user("private question")])
                run.assert_called_once()


if __name__ == "__main__":
    unittest.main()
