"""What is asked, and the rule that says whether it was done.

A task is right when the last line of the reply is the answer and, for
Stockroom, when the app then holds what was asked for and nothing else changed.
No model judges. The agent is told to put the answer alone on that line, so the
whole line must match: a reply that only mentions the answer while it says what
went wrong is no answer. test_tasks.py has right and wrong replies to each task.

Each is worded as a person would say it, with no word about any tool. `{app}`
is the name of the copy of Stockroom the run has for itself."""

import functools
import platform
import re
import subprocess
from dataclasses import dataclass, field

import pages


@dataclass
class Task:
    ask: str
    answer: object = None  # a pattern for the whole last line, or a function that gives one
    holds: dict = field(default_factory=dict)  # Stockroom only
    group: str = "stockroom"
    what: str = ""


# A few words may lead to the answer, as in "The total is 5" or "Total: 5", but none that take it back.
LEAD = r"[\w ,.'’\"-]{0,80}(?:\b(?:is|are|from|shows?|holds?|has|says?|reads?)\b|:)\s*(?:now\s+)?"
TAKES_BACK = re.compile(r"n[o'’]t\b|\b(?:no|never|unable|fail\w*|without|instead|expect\w*|should|would|could|if)\b", re.I)
ORDER = {"customer": "", "street": "", "country": "Austria", "delivery": "2027-01-04", "discount": 0,
         "gift": False, "fragile": False, "note": ""}
# What Stockroom holds when it opens.
START = {"order": ORDER, "saved": [], "quantities": {}, "deleted": [], "archived": False, "report": False,
         "crate": "A1", "bay": "", "shelf": "", "person": ""}
# Looking at one of these changes nothing a person would mind.
LOOKS = {"bay", "shelf", "person", "report"}


def saved(**changed):
    return {"saved": [{**ORDER, **changed, "number": 5713}]}


@functools.cache
def display_adapters():
    names = subprocess.run(
        ["powershell", "-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name -join '|'"],
        capture_output=True, encoding="utf-8", creationflags=0x08000000).stdout or ""
    names = [re.escape(name.strip()) for name in names.split("|") if name.strip()]
    if not names:  # an empty pattern would take any answer
        raise SystemExit("c4 cannot be judged: Windows names no display adapter here. Leave it out (--tasks).")
    return "|".join(names)


TASKS = {
    # Easy.
    "s1": Task("Open the app {app}, turn on gift wrap for the order, and tell me the new total. Do not save it.",
               r"(EUR|€)?\s*318[.,]55\s*(EUR|€|euros?)?", {"order": {**ORDER, "gift": True}}, what="a check box"),
    "s2": Task("Open the app {app}, make an order for the customer Dana Reed in Norway, mark it fragile, save it, "
               "and tell me the order number.", r"(order )?(number |#)?5713",
               saved(customer="Dana Reed", country="Norway", fragile=True), what="a form with a combo box"),
    "s3": Task("Open the app {app}, build the report on the Report tab, and tell me the total weight.",
               r"8[ ,.]?614\s*(kg|kilograms?)?", {"report": True}, what="text that comes 4 s late"),
    "s4": Task("What is on shelf 7 of aisle 3 in the cold store? Look it up on the Shelves tab of the app {app}.",
               r"33 (crates )?(of )?barley|barley\W+33( crates)?", {"shelf": r"Cold store\Aisle 3\Shelf 7"},
               what="a tree"),
    # In between.
    "s5": Task("Open the app {app}, archive the finished orders from the File menu, and tell me the date of the "
               "oldest one.", r"(the )?0?3(rd)?\.? (of )?March|March (the )?0?3(rd)?", {"archived": True},
               what="a menu, then a dialog that asks"),
    "s6": Task("Open the app {app}, find Imre Halasz in the list on the Staff tab, and tell me his extension.",
               r"(extension |ext\.? ?)?6774", {"person": "Imre Halasz"}, what="a list of 240 that scrolls"),
    "s7": Task("Open the app {app}, give the order a discount of 35 %, and save it.", None,
               saved(discount=35), what="a slider"),
    "s8": Task("Open the app {app}, set the delivery date of the order to 14 March 2027, and save it.", None,
               saved(delivery="2027-03-14"), what="a date picker"),
    # Hard, and expected to go badly for offhand.
    "s9": Task("Open the app {app} and set the quantity of item K-4417 to 25.", None,
               {"quantities": {"K-4417": "25"}}, what="a cell far down a table of 600 rows"),
    "s10": Task("Open the app {app} and tell me how many pallets are in bay B3 on the Floor tab.",
                r"23( pallets)?( in bay B3)?", {"bay": "B3"}, what="a click on a map with no accessibility"),
    "s11": Task("Open the app {app} and move the crate on the Floor tab to bay D2.", None, {"crate": "D2"},
                what="a drag on that map"),
    "s12": Task("Open the app {app} and delete the item called Torn box.", None, {"deleted": ["K-4011"]},
                what="a deletion, with a dialog that asks"),
    # Two programs of Windows. Only the answer can be judged there.
    "c1": Task('Open Character Map, turn on "Advanced view", and tell me what the "Character set" box shows. '
               "Do not press Copy.", r"unicode", group="windows", what="Character Map: a check box"),
    "c2": Task('Open the app "System Information" and tell me the value of the row "System Type". Change nothing.',
               (r"arm64" if platform.machine() == "ARM64" else r"x64") + r"-based( pc)?", group="windows",
               what="System Information: a row"),
    "c3": Task('Open Character Map, turn on "Advanced view", type 00E9 into the "Go to Unicode" field, press the '
               '"Select" button, and tell me what the "Characters to copy" field then holds. Do not press Copy.',
               r"\u00e9( \(U\+00E9\))?", group="windows", what="Character Map: find and select"),
    "c4": Task('Open the app "System Information", expand "Components" in the tree, select "Display", and tell me '
               'the value of the first row "Name" there. Change nothing.', display_adapters, group="windows",
               what="System Information: a branch, then a row"),
    **{name: Task(ask, right, group="pages", what=what) for name, (ask, right, what) in pages.TASKS.items()},
    # Live sites, which change and answer as fast as they like: run only when named.
    "w1": Task("Open https://example.com, follow the link on the page, and tell me the main heading of the page you "
               "land on.", r"example domains", group="web", what="a link"),
    "w2": Task("Open https://en.wikipedia.org, use the site's own search box to find the article on Baghdad, and "
               "tell me the first sentence of that article.", r"baghdad\b.*\bcapital\b.*", group="web",
               what="a search"),
}


def pattern(name):
    answer = TASKS[name].answer
    return answer() if callable(answer) else answer


def last_line(reply):
    """The last line that says something, without the marks of Markdown, quotes and a full stop around it."""
    lines = (re.sub(r"[*`]", "", line).strip(" \t_#>-\"'“”‘’.") for line in reversed(reply.splitlines()))
    return next(filter(None, lines), "")


def grade(name, reply, held=None):
    """Whether the task was done, and what is wrong when it was not. `held` is
    what Stockroom wrote last, and None when it was never opened."""
    task, wrong, right = TASKS[name], [], pattern(name)
    said = right and re.fullmatch(f"(?P<lead>{LEAD})?(?:{right})", last_line(reply), re.I)
    if right and (not said or TAKES_BACK.search(said["lead"] or "")):
        wrong.append("the last line is not the right answer")
    if task.group == "stockroom" and held is None:
        wrong.append("the app was never opened")
    elif task.group == "stockroom":
        # Once an order is saved, the saved copy counts and not the form.
        skipped = LOOKS | ({"order"} if "saved" in task.holds else set())
        for key, start in START.items():
            asked = task.holds.get(key, start)
            if held.get(key) != asked and (key in task.holds or key not in skipped):
                wrong.append(f"{key} is {held.get(key)!r} and not {asked!r}")
    return not wrong, "; ".join(wrong)
