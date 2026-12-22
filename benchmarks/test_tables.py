"""Tests of the rows and the tables: no model, no window, on any system."""

import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import rows
import tables

HEAD = {"machine": {"windows": "11, build 1", "cpu": "a CPU", "threads": 8, "memory_gb": 32, "memory_free_gb": 20,
                    "cpu_busy_percent": 3}, "date": "2027-01-01", "note": ""}


def row(tool="offhand", task="s1", right=True, seconds=5.0, **more):
    return {"kind": "tasks", "round": 1, "tool": tool, "tool_version": "1 (ab)", "task": task, "right": right,
            "why": "" if right else "crate is 'A1' and not 'D2'", "seconds": seconds, "model": "m-1", "harness": "h 1",
            "calls": 2, "failed_calls": 0, "tokens_read": int(seconds * 1000), "tokens_new": 10, "tokens_written": 5,
            "cost_usd": seconds / 1000, "model_seconds": 1.0, "hidden_wait_seconds": 0.0, "date": "2027-01-01",
            "real_screen": False, "void": "", "tools_called": [], "answer": "x", **more}


def runs(tool, times, **more):
    return [row(tool, seconds=seconds, round=n, **more) for n, seconds in enumerate(times, 1)]


def published(lines):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "one.jsonl"
        path.write_text("\n".join(json.dumps(line) for line in [HEAD, *lines]), encoding="utf-8")
        return tables.written(f"# Top\n{tables.MARKS[0]}\nold\n{tables.MARKS[1]}\nend", [path])


class Tables(unittest.TestCase):
    def test_ranges_that_overlap_are_no_difference(self):
        self.assertEqual(tables.lower([1, 2, 3], [4, 5, 6]), -1)
        self.assertEqual(tables.lower([4, 5, 6], [1, 2, 3]), 1)
        self.assertEqual(tables.lower([1, 2, 4], [4, 5, 6]), 0)
        self.assertEqual(tables.lower([1, 2], [4, 5, 6]), 0, "two runs are too few")

    def test_a_median_stands_between_its_lowest_and_highest(self):
        self.assertEqual(tables.spread([3000, 1000, 2000]), "2,000 (1,000 to 3,000)")
        self.assertEqual(tables.spread([]), "–")

    def test_what_offhand_loses_is_listed(self):
        text = published(runs("offhand", [9, 10, 11]) + runs("other", [1, 2, 3])
                         + runs("offhand", [1, 1, 1], task="s11", right=False) + runs("other", [5, 6, 7], task="s11"))
        self.assertIn("| s1: a check box | seconds | 10.0 (9.0 to 11.0) | other 2.0 (1.0 to 3.0) |", text)
        self.assertIn("| s11: a drag on that map | wrong | 0 of 3 right | other 3 of 3 |", text)
        self.assertIn("| s1: a check box | other | other lower | other lower | other lower |", text)

    def test_a_run_with_no_loss_says_so(self):
        text = published(runs("offhand", [1, 2, 3]) + runs("other", [4, 5, 6]))
        self.assertIn("offhand lost nothing", text)
        self.assertNotIn("could not be compared", text)
        text = published(runs("offhand", [1, 2]) + runs("other", [4, 5]))
        self.assertIn("On 1 tasks one side had fewer than 3 right runs", text)

    def test_a_wrong_run_that_ended_early_is_not_a_fast_one(self):
        text = published(runs("offhand", [9, 10, 11]) + runs("other", [1, 1, 1], right=False))
        self.assertIn("| s1: a check box | other | no clear difference |", text)

    def test_a_cost_nobody_knows_is_not_nothing(self):
        text = published([row(seconds=10.0), row(right=False, seconds=180.0, cost_usd=None)])
        self.assertIn("| stockroom | offhand | 1 of 2 | at least 1.00 | 190.0 |", text)
        self.assertNotIn("at least", published([row(), row(right=False)]))

    def test_check_fails_on_a_number_changed_by_hand(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(tables, "RESULTS", Path(folder)), \
                mock.patch.object(tables, "README", Path(folder) / "README.md"):
            tables.README.write_text(f"{tables.MARKS[0]}{tables.MARKS[1]}", encoding="utf-8")
            (tables.RESULTS / "a.jsonl").write_text("\n".join(map(json.dumps, [HEAD, row()])), encoding="utf-8")
            with mock.patch.object(sys, "argv", ["tables.py"]):
                tables.main()
            with mock.patch.object(sys, "argv", ["tables.py", "--check"]):
                with self.assertRaises(SystemExit) as same:
                    tables.main()
                text = tables.README.read_text(encoding="utf-8")
                tables.README.write_text(text.replace("5.0", "4.0"), encoding="utf-8")
                with self.assertRaises(SystemExit) as changed:
                    tables.main()
        self.assertEqual(same.exception.code, 0)
        self.assertIn("run `python tables.py`", changed.exception.code)

    def test_the_readme_says_what_the_rows_say(self):
        readme = tables.README.read_text(encoding="utf-8")
        self.assertEqual(readme, tables.written(readme, sorted(tables.RESULTS.glob("*.jsonl"))))
        self.assertIn(tables.NONE_YET, tables.written(readme, []))
        self.assertNotEqual(published([row()]), published([row(seconds=6.0)]))


class Together(unittest.TestCase):
    @staticmethod
    def lines(**odd):
        """Two jobs, both ways, three rounds. `odd` changes the row of s2 in round 1 of the jobs at once."""
        return [row(seconds=seconds, task=task, way=way, kind="together", round=number,
                    **(odd if (number, way, task) == (1, tables.WAYS[1], "s2") else {}))
                for number in (1, 2, 3) for way in tables.WAYS for task, seconds in (("s1", 5.0), ("s2", 7.0))]

    def test_jobs_at_once_take_as_long_as_the_slowest(self):
        text = published(self.lines())
        self.assertIn("| offhand | one after another | 2 | 6 of 6 | 3 of 3 | 12.0 (12.0 to 12.0) |", text)
        self.assertIn("| offhand | all at once | 2 | 6 of 6 | 3 of 3 | 7.0 (7.0 to 7.0) |", text)
        self.assertIn("the time: all at once is lower", text)

    def test_a_round_with_a_wrong_job_counts_for_no_time_and_no_cost(self):
        text = published(self.lines(right=False, cost_usd=None))
        self.assertIn("| offhand | all at once | 2 | 5 of 6 | 2 of 3 | 7.0 (7.0 to 7.0) |", text)
        self.assertIn("the time: no clear difference", text, "two good rounds are too few")

    def test_nor_does_a_round_where_a_job_was_run_again(self):
        text = published(self.lines() + [row(task="s2", way=tables.WAYS[1], kind="together", right=False, void="529")])
        self.assertIn("| offhand | all at once | 2 | 6 of 6 | 2 of 3 |", text)


class Void(unittest.TestCase):
    def test_a_void_run_is_told_and_not_counted(self):
        text = published([row(), row(right=False, void="the model's service failed (529)")])
        self.assertIn("failed in 1 runs", text)
        self.assertNotIn("twice in a row", text)
        self.assertIn("| stockroom | offhand | 1 of 1 |", text)

    def test_a_task_that_ended_early_is_listed(self):
        text = published([row()] + [row(task="s2", round=4, right=False, void="529")] * 2)
        self.assertIn("Failed twice in a row, so without a result: s2 with offhand in round 4.", text)


class Privacy(unittest.TestCase):
    PRIVATE = [("the user name", "dana"), ("the machine name", "DESKTOP-7Q"), ("the home path", r"C:\Users\dana")]

    def test_personal_texts_are_refused_wherever_they_are(self):
        for text in ("saved by Dana", "on desktop-7q", r"C:\Users\someone\x", "C:\\\\Users\\\\x", "/home/x/y",
                     "/c/Users/x", "write to a.b@example.com", r"in \\DESKTOP-7Q\share"):
            for line in ({"answer": text}, {"why": ["a", text]}, {"deep": [{"new": text}]}, {"note": text}):
                with self.subTest(line), self.assertRaises(rows.Personal):
                    rows.check(line, self.PRIVATE)
        for path in (r"C:\Users\someone\x", "a.b@example.com"):
            with self.subTest(path), self.assertRaises(rows.Personal):
                rows.check({"tools_called": [path]}, self.PRIVATE)

    def test_a_name_inside_a_longer_word_is_not_the_name(self):
        rows.check({"answer": "bandana, 12 @ 3.60GHz, https://example.com/home/page"}, self.PRIVATE)

    def test_a_user_may_be_called_like_a_program(self):
        line = row(harness="Claude Code 2", model="claude-small", tools_called=["list_windows"], answer="23",
                   void="the model's service failed")
        for name in ("claude", "windows", "offhand", "tasks", "user", "cpu", "model", "intel", "stockroom"):
            with self.subTest(name):
                file = io.StringIO()
                for one in ({**HEAD, "machine": {**HEAD["machine"], "cpu": "Intel(R) CPU"}}, line):
                    rows.write(file, one, [("the user name", name)])
                self.assertEqual(json.loads(file.getvalue().splitlines()[1]), line)
                rows.write(file, row(answer=f"by {name}"), [("the user name", name)])
                self.assertNotIn(f"by {name}", file.getvalue())

    def test_this_computer_is_looked_up(self):
        for what, text in rows.personal():
            with self.subTest(what), self.assertRaises(rows.Personal):
                rows.check({"answer": f"it is {text}."})

    def test_a_run_counts_though_its_answer_is_left_out(self):
        file = io.StringIO()
        rows.write(file, row(answer="Dana's window", right=False), self.PRIVATE)
        got = json.loads(file.getvalue())
        self.assertEqual((got["answer"], got["why"]), ("(left out: `answer` holds the user name)", "(left out)"))

    def test_nothing_is_written_when_another_field_is_personal(self):
        file = io.StringIO()
        for line in (row(tool_version="dana"), {**HEAD, "note": "dana"}):
            with self.assertRaises(rows.Personal):
                rows.write(file, line, self.PRIVATE)
        self.assertEqual(file.getvalue(), "")


if __name__ == "__main__":
    unittest.main()
