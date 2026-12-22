"""Tests of how runs are started, ended, read and undone: no model and no window.
Two need Windows and are skipped elsewhere."""

import contextlib
import copy
import itertools
import json
import subprocess
import sys
import tempfile
import tomllib
import unittest
from collections import Counter
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import agent
import run
import stockroom
import tasks

INIT = {"type": "system", "subtype": "init", "model": "m-1", "claude_code_version": "9",
        "mcp_servers": [{"name": "tool", "status": "connected"}]}
END = {"type": "result", "result": " D2 ", "total_cost_usd": 0.01, "duration_api_ms": 2500,
       "modelUsage": {"m-1-exact": {}},
       "usage": {"input_tokens": 1, "cache_creation_input_tokens": 20, "cache_read_input_tokens": 300,
                 "output_tokens": 7}}
RETRY = {"type": "system", "subtype": "api_retry", "error_status": 529, "error": "overloaded"}


def second(number):
    return f"2027-01-01T00:{number // 60:02}:{number % 60:02}.000Z"


def called(name, number, since, until=None, failed=False):
    """The messages of one call, which is still going on without `until`."""
    asked = {"type": "assistant", "timestamp": second(since),
             "message": {"content": [{"type": "tool_use", "id": number, "name": f"mcp__tool__{name}"}]}}
    return [asked] if until is None else [asked, {
        "type": "user", "timestamp": second(until),
        "message": {"content": [{"type": "tool_result", "tool_use_id": number, "is_error": failed}]}}]


def read(*events, waits=(), now=None):
    return agent.measured([json.dumps(event) for event in events] + ["not json", "7"], waits, now)


def verdict(task, *events, code=0, held=None):
    got = agent.judged(task, read(*events), code, held, 180)
    return got["right"], got["why"], got["void"]


class Streams(unittest.TestCase):
    def test_a_stream_gives_its_numbers(self):
        got = read(INIT, *called("launch", 1, 2, 32), *called("click", 2, 33, 34, True), END, waits=["launch"])
        self.assertEqual((got["calls"], got["failed_calls"], got["hidden_wait_seconds"]), (2, 1, 30.0))
        self.assertEqual((got["tokens_read"], got["tokens_new"], got["tokens_written"]), (321, 21, 7))
        self.assertEqual((got["model"], got["model_seconds"], got["void"], got["blame"]), ("m-1-exact", 2.5, "", ""))

    def test_two_waits_at_once_pass_once(self):
        first, second_one = called("launch", 1, 2, 32), called("launch", 2, 12, 42)
        self.assertEqual(read(INIT, first[0], second_one[0], first[1], second_one[1], END,
                              waits=["launch"])["hidden_wait_seconds"], 40.0)
        self.assertEqual(agent.covered([(0, 10), (2, 5), (20, 30)]), 20)

    def test_a_wait_that_goes_on_counts_until_now(self):
        now = agent.moment({"timestamp": second(20)})
        self.assertEqual(read(INIT, *called("launch", 1, 5), waits=["launch"], now=now)["hidden_wait_seconds"], 15.0)


class Blame(unittest.TestCase):
    CALL = called("click", 1, 1, 2)
    RIGHT = {**END, "result": "Unicode"}

    def test_a_good_run_is_right(self):
        self.assertEqual(verdict("c1", INIT, *self.CALL, self.RIGHT), (True, "", ""))

    def test_what_the_tool_did_wrong_counts_against_it(self):
        broken = {**INIT, "mcp_servers": [{"name": "tool", "status": "failed"}]}
        for said, events in (("its server did not start (failed)", [broken, self.RIGHT]),
                             ("refused what it sent (400)", [INIT, *self.CALL, {**END, "api_error_status": 400}]),
                             ("no call of its tools succeeded", [INIT, *called("click", 1, 1, 2, True), self.RIGHT]),
                             ("no call of its tools succeeded", [INIT, self.RIGHT])):
            with self.subTest(said):
                right, why, void = verdict("c1", *events)
                self.assertEqual((right, void), (False, ""))
                self.assertIn(said, why)

    def test_what_the_model_service_did_wrong_does_not(self):
        def failed(error, **end):
            return [INIT, {"type": "assistant", "error": error, "message": {"content": []}},
                    {**END, "terminal_reason": "api_error", **end}]
        for said, events in (("429", failed("rate_limit", api_error_status=429)),
                             ("529", failed("overloaded", api_error_status=529)),
                             ("authentication_failed", failed("authentication_failed", api_error_status=None)),
                             ("400", failed("billing_error", api_error_status=400)),
                             ("no result", [INIT, *self.CALL])):
            with self.subTest(said):
                right, _, void = verdict("c1", *events, code=1)
                self.assertFalse(right)
                self.assertIn(said, void)

    def test_a_run_out_of_time_is_wrong_unless_the_model_service_was_out(self):
        self.assertIn("ran out of its 180 s", verdict("c1", INIT, *self.CALL, code=None)[1])
        self.assertEqual(verdict("c1", INIT, *self.CALL, code=None)[2], "")
        self.assertEqual(verdict("c1", INIT, RETRY, *self.CALL, code=None)[2], "", "it had come back")
        self.assertIn("529", verdict("c1", INIT, *self.CALL, RETRY, code=None)[2])
        self.assertIn("never answered", verdict("c1", INIT, code=None)[2])


class Start(unittest.TestCase):
    def test_no_secret_and_no_setting_reaches_the_agents(self):
        mine = {"Path": "p", "GH_TOKEN": "x", "AWS_SECRET_ACCESS_KEY": "x", "CLAUDE_EFFORT": "max", "MCP_X": "1",
                "SOME_NEW_KEY": "x", "CLAUDE_CODE_OAUTH_TOKEN": "t", "TEMP": "theirs"}
        with mock.patch.dict("os.environ", mine, clear=True):
            kept = agent.environment(Path("run"))
        self.assertEqual({name.upper() for name in kept}, {"PATH", "CLAUDE_CODE_OAUTH_TOKEN", "TEMP", "TMP"})
        self.assertEqual(kept["TEMP"], str(Path("run/temp")))

    def test_nothing_is_started_through_a_cmd_script(self):
        native = '@ECHO off\nCALL :find_dp0\n"%dp0%\\node_modules\\claude\\bin\\claude.exe"   %*\n'
        script = '@ECHO off\nendLocal & goto x || title %COMSPEC% & "%_prog%"  "%dp0%\\node_modules\\claude\\cli.js" %*\n'
        with tempfile.TemporaryDirectory() as folder:
            shim, modules = Path(folder) / "claude.cmd", Path(folder) / "node_modules/claude"
            (modules / "bin").mkdir(parents=True)
            for made in (modules / "bin/claude.exe", modules / "cli.js", Path(folder) / "node.exe"):
                made.touch()
            for said, wanted in ((native, [modules / "bin/claude.exe"]),
                                 (native.replace("%dp0%", "%~dp0"), [modules / "bin/claude.exe"]),
                                 (script, [Path(folder) / "node.exe", modules / "cli.js"])):
                shim.write_text(said, encoding="utf-8")
                self.assertEqual([Path(part) for part in agent.behind(shim)], wanted)
            shim.write_text("@call something-else %*", encoding="utf-8")
            self.assertIsNone(agent.behind(shim))
            with mock.patch.object(agent.shutil, "which", return_value=str(shim)), \
                    self.assertRaisesRegex(SystemExit, "was not found"):
                agent.harness()

    def test_each_run_has_settings_and_a_profile_of_its_own(self):
        for name, tool in tomllib.loads((HERE / "tools.toml").read_text(encoding="utf-8")).items():
            with self.subTest(name), agent.run_folder() as folder:
                start = agent.server({"name": name, **tool}, folder)
                texts = [*start["args"], *start["env"].values(), *(p.read_text() for p in folder.glob("*.*"))]
                self.assertNotIn("{", "".join(texts).replace("{}", ""), "something was not filled in")
                if name == "offhand":
                    said = tomllib.loads((folder / "offhand.toml").read_text(encoding="utf-8"))
                    self.assertEqual(Path(said["browser"]["profile"]), folder / "browser")
        self.assertFalse(folder.exists())

    def test_a_denied_name_the_server_does_not_have_stops_the_start(self):
        tool = {"name": "fake", "denied": ["sandbox", "clip"]}
        with mock.patch.object(agent, "offered", return_value={"sandbox_start", "clip"}), \
                self.assertRaisesRegex(SystemExit, "no tool called sandbox,"):
            agent.check_denied(tool)
        with mock.patch.object(agent, "offered", return_value={"sandbox", "clip", "click"}):
            agent.check_denied(tool)


class End(unittest.TestCase):
    def test_a_folder_is_removed_when_windows_lets_go_of_it(self):
        with tempfile.TemporaryDirectory() as top, mock.patch.object(agent.time, "sleep"), \
                mock.patch("builtins.print") as said:
            folder, real, tries = Path(top) / "run", agent.shutil.rmtree, itertools.count(1)
            folder.mkdir()
            with mock.patch.object(agent.shutil, "rmtree",
                                   lambda path, **how: next(tries) > 2 and real(path, **how)):
                agent.clear(folder)
            self.assertFalse(folder.exists() or said.called)
            folder.mkdir()
            with mock.patch.object(agent.shutil, "rmtree"):
                agent.clear(folder, patience=0)
            self.assertIn("could not be removed", said.call_args[0][0])

    def test_time_a_hidden_desktop_costs_is_added_to_the_limit(self):
        clock = itertools.count()  # each look at the clock is a second
        desktop = mock.Mock(**{"ended.return_value": None})
        with mock.patch.object(agent.time, "monotonic", lambda: next(clock)):
            short = agent.finished(desktop, [], "", 10)
            long = agent.finished(desktop, [], "", 10, lambda: 30)
        self.assertEqual([code for code, _ in (short, long)], [None, None])
        self.assertAlmostEqual(long[1] - short[1], 30, delta=1)

    def test_ctrl_c_ends_a_run_that_is_going_on(self):
        self.addCleanup(agent.STOP.clear)
        desktop, looks = mock.Mock(**{"ended.return_value": None}), itertools.count()

        def wait(*_, **__):
            if next(looks) == 3:
                raise KeyboardInterrupt
            return mock.Mock(not_done=True)
        with mock.patch.object(run.futures, "wait", wait), self.assertRaises(KeyboardInterrupt):
            run.at_once([lambda: agent.finished(desktop, [], "", 1000)] * 2, 2)


class Fake(unittest.TestCase):
    """A whole run with a tool that says it did the task and did nothing."""

    def test_a_tool_that_answers_wrong_gets_a_wrong_row(self):
        said, seen = [INIT, *called("click", 1, 1, 2), {**END, "result": "done"}], {}

        class Desktop(contextlib.nullcontext):
            def start(self, command, out, cwd, env, said=None):
                seen.update(command=command, asked=said.read().decode(), folder=cwd)
                Path(out).write_text("\n".join(json.dumps(event) for event in events), encoding="utf-8")

            def __enter__(self):
                return self

            def ended(self, process):
                return 0
        events = said
        tool = {"name": "fake", "version": "0 (00)", "command": ["fake"], "does": ["stockroom"]}
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict("sys.modules", hidden=mock.Mock(Desktop=Desktop)), \
                mock.patch.object(agent.stockroom, "held", return_value=copy.deepcopy(tasks.START)), \
                mock.patch.object(agent.stockroom, "forget"), mock.patch.object(agent.shutil, "which", lambda name: name):
            got = agent.one(tool, "s11", Path(folder) / "raw.jsonl")
        self.assertEqual((got["right"], got["why"], got["void"]), (False, "crate is 'A1' and not 'D2'", ""))
        self.assertTrue(seen["asked"].endswith("move the crate on the Floor tab to bay D2."))
        self.assertFalse([part for part in seen["command"] if "\n" in part], "a line's end would cut the command")
        self.assertFalse(seen["folder"].exists())


class Turns(unittest.TestCase):
    def test_each_tool_goes_first_equally_often_on_each_task(self):
        for many in (2, 3):
            tools = [{"name": name, "does": ["stockroom", "pages"]} for name in "abc"[:many]]
            tools.append({"name": "other", "does": ["windows"]})
            names, first = [*(f"s{n}" for n in range(1, 13)), "p1", "p2"], Counter()
            for number in range(1, 7):
                order = run.turns(names, tools, number)
                self.assertEqual(len(order), many * len(names))
                first.update((name, tool["name"]) for name, tool in order[::many])
            self.assertEqual(set(first.values()), {6 // many}, first)
            self.assertEqual(len(first), many * len(names))

    def test_every_other_round_takes_the_tasks_backwards(self):
        tools = [{"name": "a", "does": ["stockroom"]}]
        self.assertEqual([[name for name, _ in run.turns(["s1", "s2"], tools, number)] for number in (1, 2)],
                         [["s1", "s2"], ["s2", "s1"]])

    def test_two_voids_in_a_row_end_that_task_and_no_other(self):
        done = []

        def one(tool, name, *_):
            done.append(name)
            return {"tool": tool["name"], "task": name, "right": True, "why": "", "calls": 1, "tokens_read": 1,
                    "cost_usd": None, "seconds": 1.0, "void": "529" if name == "s1" else ""}
        asked = mock.Mock(rounds=3)
        with mock.patch.object(agent, "one", one), mock.patch("builtins.print") as said, \
                mock.patch.object(run.stockroom, "installed", contextlib.nullcontext):
            run.run_tasks(asked, {"a": {"name": "a", "does": ["stockroom"]}}, ["s1", "s2"], Path("x"), mock.Mock())
        self.assertEqual(Counter(done), {"s1": 2, "s2": 3})
        self.assertIn("ended early, with no result for the rounds that were left: s1", said.call_args[0][0])

    def test_a_tool_that_needs_the_real_screen_waits_for_the_flag(self):
        def found(_):
            return {"seen": {"name": "seen", "needs_real_screen": True}}
        for allowed in (False, True):
            asked = mock.Mock(exe=[], tools=None, real_screen=allowed)
            with mock.patch.object(run.agent, "tools", found), mock.patch("builtins.print") as said:
                self.assertEqual("seen" in run.chosen_tools(asked), allowed)
            self.assertIn("screen you see", said.call_args[0][0])


class Listing(unittest.TestCase):
    """The Start menu and the registry, as a folder and a dictionary."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.menu, self.keys = Path(folder.name) / "menu", {}

        def value(_, path):
            if path not in self.keys:
                raise FileNotFoundError(path)
            return self.keys[path]
        registry = mock.Mock(
            QueryValue=value, OpenKey=lambda *_: contextlib.nullcontext(), DeleteKey=lambda _, path: self.keys.pop(path),
            CreateKey=lambda _, path: contextlib.nullcontext(path), QueryInfoKey=lambda _: (len(self.keys), 0, 0),
            SetValueEx=lambda key, name, zero, kind, text: self.keys.update({key: text}),
            EnumKey=lambda _, at: list(self.keys)[at].rsplit("\\", 1)[-1])
        for patch in (mock.patch.dict("sys.modules", winreg=registry), mock.patch.object(stockroom, "FOLDER", self.menu),
                      mock.patch.object(stockroom, "build"), mock.patch.object(stockroom.time, "sleep"),
                      mock.patch.object(stockroom, "program", lambda name: rf"C:\this\build\{name}.exe"),
                      mock.patch.object(stockroom, "shortcut", lambda link, target: link.write_text(target))):
            patch.start()
            self.addCleanup(patch.stop)

    def list(self, name, program):
        self.keys[rf"{stockroom.KEYS}\{name}.exe"] = program

    def test_all_that_was_listed_is_taken_away_whatever_its_number(self):
        with stockroom.installed(12):
            self.assertEqual((len(list(self.menu.iterdir())), len(self.keys)), (12, 12))
        self.assertEqual((self.menu.exists(), self.keys), (False, {}))

    def test_what_another_run_listed_stays(self):
        self.menu.mkdir()
        (self.menu / "Stockroom 2.lnk").touch()
        self.list("Stockroom 2", r"C:\other\build\Stockroom 2.exe")
        with contextlib.suppress(KeyboardInterrupt), stockroom.installed(1):
            raise KeyboardInterrupt
        self.assertEqual([link.name for link in self.menu.iterdir()], ["Stockroom 2.lnk"])
        self.assertEqual(list(self.keys.values()), [r"C:\other\build\Stockroom 2.exe"])

    def test_remove_finds_what_killed_runs_left_and_no_other_program(self):
        self.menu.mkdir()
        (self.menu / "Stockroom 12.lnk").touch()
        self.list("Stockroom 31", r"C:\other\build\Stockroom 31.exe")
        self.list("Stockroom", r"C:\Program Files\Stockroom\Stockroom.exe")
        self.list("Stockroom Pro", r"C:\x\build\Stockroom Pro.exe")
        self.assertEqual(stockroom.left(), ["Stockroom 12", "Stockroom 31"])
        stockroom.remove(stockroom.left())
        self.assertEqual((self.menu.exists(), len(self.keys)), (False, 2))

    def test_a_program_of_that_name_is_left_alone(self):
        self.list("Stockroom", r"C:\Program Files\Stockroom\Stockroom.exe")
        with self.assertRaisesRegex(SystemExit, "a program of yours"), stockroom.installed(1):
            pass
        self.assertEqual((self.menu.exists(), len(self.keys)), (False, 1))


@unittest.skipUnless(sys.platform == "win32", "it asks Windows")
class Windows(unittest.TestCase):
    def test_one_runs_at_a_time_and_its_end_frees_the_place(self):
        code = "import stockroom; stockroom.only_one('offhand-benchmark-test'); print('in', flush=True); input()"

        def start():
            return subprocess.Popen([sys.executable, "-c", code], cwd=HERE, text=True, stdin=subprocess.PIPE,
                                    stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        with start() as first:
            self.assertEqual(first.stdout.readline(), "in\n")
            with start() as second_one:
                self.assertIn("Another benchmark is running", second_one.communicate("\n")[1])
            first.kill()
        with start() as third:
            self.assertEqual(third.communicate("\n")[0], "in\n")

    def test_a_shortcut_may_have_any_letters(self):
        with tempfile.TemporaryDirectory() as folder:
            target, link = Path(folder) / "برنامج.exe", Path(folder) / "سارة.lnk"
            target.touch()
            stockroom.shortcut(link, target)
            self.assertIn(target.name.encode("utf-16-le"), link.read_bytes())


if __name__ == "__main__":
    unittest.main()
