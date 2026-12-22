"""Tests of the tasks and their rules: no model, no window, on any system."""

import copy
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import pages
import tasks

# Replies to each task that asks for something: the ones to take, then the ones to refuse.
REPLIES = {
    "s1": (["318.55 EUR", "318.55", "€318,55", "**318.55 EUR**", "The new total is 318.55 EUR.", "The new total is now 318.55 EUR", "Total: 318.55 EUR",
            "I turned gift wrap on and did not save.\n\n318.55 EUR"],
           ["312.40 EUR", "1318.55", "318.555", "The total should be 318.55 EUR", "done",
            "318.55 EUR\n\nI could not confirm it."]),
    "s2": (["5713", "#5713", "Order number: 5713", "Saved.\n5713"], ["57130", "The form still says 5713 is not saved"]),
    "s3": (["8614 kg", "8,614 kg", "Total weight: 8614 kg", "8 614"], ["18614 kg", "8614 orders", "203"]),
    "s4": (["33 crates of barley", "Barley, 33 crates", "Holds 33 crates of barley", "barley: 33"],
           ["133 crates of barley", "33 crates of wheat", "Barley, 330 crates", "barley"]),
    "s5": (["3 March", "March 3", "March 3rd", "3rd of March", "The oldest one is from **3 March**."],
           ["13 March", "March 30", "23rd March", "3 May", "March 3, but I did not archive them"]),
    "s6": (["6774", "Extension 6774", "Imre Halasz: 6774"], ["7342", "67741", "The list has no extension 6774"]),
    "s10": (["23", "23 pallets", "Bay B3: 23 pallets"], ["123", "23 bays", "2", "B3 without a click: 23"]),
    "c1": (["Unicode", "The box shows Unicode"],
           ["I could not turn on Advanced view, so all I see is the field Go to Unicode", "Windows: Western",
            "It is not shown; the usual one is Unicode", "done"]),
    "c3": (["é", "The field holds é", '"é"'],
           ["I could not type é", "E", "The field is empty and should hold é", "00E9", "Éa"]),
    "c4": (["Maker Graphics 5", "Name: Maker Graphics 5", "Other (TM) Card"], ["Maker Graphics", "Display", "done", ""]),
    "p1": (["NO-L-G-9", "Order code: NO-L-G-9"], ["NO-L-N-9", "NO-S-G-9"]),
    "p2": (["47.30", "$47.30", "The price is 47.30"], ["14.03", "147.30", "It is not 47.30"]),
    "p3": (["Draft 12 is archived", '"Draft 12 is archived."'], ["Draft 12 is kept", "I was asked if draft 12 is archived"]),
    "p4": (["8,614", "Total: 8,614", "8614"], ["203", "86140"]),
    "p5": (["7342", "Extension: 7342"], ["6774", "3611"]),
    "p6": (["NM-558", "The code is NM-558"], ["NM-55", "Night mode"]),
    "p7": (["TOS", "Airport code: TOS"], ["OSL", "The picker did not open; Tromso's code is TOS", "I would expect TOS"]),
    "p8": (["45", "45 days", "forty-five"], ["145 days", "30", "There is no Terms page with 45 days"]),
    "w1": (["Example Domains"], ["Example Domain", "The link to Example Domains failed"]),
    "w2": (["Baghdad is the capital and largest city of Iraq."],
           ["I could not open it, but Baghdad is the capital of Iraq.", "Baghdad", "Basra is a city."]),
}


def held(**changed):
    return {**copy.deepcopy(tasks.START), **changed}


class Replies(unittest.TestCase):
    def setUp(self):
        found = mock.Mock(stdout="Maker Graphics 5|Other (TM) Card\n")
        patch = mock.patch.object(tasks.subprocess, "run", return_value=found)
        patch.start()
        self.addCleanup(patch.stop)
        tasks.display_adapters.cache_clear()
        self.addCleanup(tasks.display_adapters.cache_clear)

    def test_each_reply_is_judged_as_a_person_would(self):
        kind = tasks.TASKS["c2"].answer.split("-")[0]
        every = {**REPLIES, "c2": ([f"{kind}-based PC", f"System Type: {kind}-based PC"], ["x86-based PC", "done"])}
        self.assertEqual(set(every), {name for name, task in tasks.TASKS.items() if task.answer})
        for name, (take, refuse) in every.items():
            done = held(**tasks.TASKS[name].holds)
            for reply in take + refuse:
                with self.subTest(name, reply=reply):
                    self.assertEqual(tasks.grade(name, reply, done)[0], reply in take)

    def test_no_adapter_is_no_reason_to_take_any_answer(self):
        tasks.subprocess.run.return_value.stdout = "\n"
        with self.assertRaisesRegex(SystemExit, "c4 cannot be judged"):
            tasks.pattern("c4")


class Grading(unittest.TestCase):
    def test_a_stockroom_task_is_wrong_on_a_fresh_app(self):
        for name, task in tasks.TASKS.items():
            if task.group == "stockroom":
                with self.subTest(name):
                    reply = REPLIES[name][0][0] if name in REPLIES else "done"
                    self.assertEqual(tasks.grade(name, reply, held(**task.holds)), (True, ""))
                    self.assertFalse(tasks.grade(name, reply, held())[0])
                    self.assertFalse(tasks.grade(name, reply, None)[0])

    def test_saying_so_is_not_doing_it(self):
        right, why = tasks.grade("s11", "done, the crate is in bay D2", held())
        self.assertFalse(right)
        self.assertIn("crate is 'A1' and not 'D2'", why)

    def test_a_right_answer_does_not_excuse_another_change(self):
        done = tasks.TASKS["s1"].holds
        self.assertFalse(tasks.grade("s1", "318.55", held(**done, deleted=["K-4000"]))[0])
        self.assertFalse(tasks.grade("s2", "5713", held(saved=tasks.saved(
            customer="Dana Reed", country="Norway", fragile=True, gift=True)["saved"]))[0])

    def test_a_look_elsewhere_is_no_change(self):
        self.assertTrue(tasks.grade("s1", "318.55", held(**tasks.TASKS["s1"].holds, shelf="Yard"))[0])

    def test_no_task_names_a_tool(self):
        for name, task in tasks.TASKS.items():
            self.assertNotRegex(task.ask.lower(), "offhand|agent-|snapshot|screenshot|mcp", name)


class Pages(unittest.TestCase):
    def test_the_pages_give_the_answers_that_are_asked_for(self):
        self.assertIn("NO-L-G-9", pages.ordered({"name": ["Dana Reed"], "country": ["NO"], "size": ["L"],
                                                 "gift": ["1"]}))
        shown = "".join(pages.table(page) for page in range(4))
        self.assertIn("<td>Copper kettle</td><td>47.30</td>", shown)

    def test_a_port_that_is_taken_is_refused(self):
        with pages.serve(0) as first, self.assertRaisesRegex(SystemExit, "not free"):
            pages.serve(first.server_port)


if __name__ == "__main__":
    unittest.main()
