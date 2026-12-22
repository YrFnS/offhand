"""The rows of a run: a file whose first line tells of the machine, and then one
line per run. These files are public, so every line passes `check` first."""

import getpass
import json
import os
import platform
import re
import sys
import time
from pathlib import Path


# Fields whose text is ours or a program maker's. A person called `claude` or `windows` is not meant in them, and
# their name would block every line.
NOT_A_PERSON = {"kind", "tool", "task", "model", "harness", "way", "step", "window", "void", "date", "tools_called",
                "windows", "cpu"}


class Personal(Exception):
    """A line held something of the person whose computer this is."""


def personal():
    """What of this computer must reach no public file, and what to call it."""
    texts = [("the user name", os.environ.get("USERNAME", "")), ("the machine name", platform.node()),
             ("the home path", str(Path.home()))]
    try:
        texts.append(("the user name", getpass.getuser()))
    except (OSError, KeyError, ImportError):
        pass
    return [(what, text) for what, text in texts if len(text) > 1]


def texts_of(value, field=""):
    """Every text in `value`, with the name of the field it is in."""
    if isinstance(value, dict):
        return [pair for name, one in value.items() for pair in texts_of(one, name)]
    if isinstance(value, (list, tuple)):
        return [pair for one in value for pair in texts_of(one, field)]
    return [(field, value)] if isinstance(value, str) else []


def check(row, private=None):
    """Raises `Personal` when a text of `row` holds an e-mail address, a path under a
    folder of people's homes or, in a field that could name a person, what `personal`
    lists. A name counts as a whole word, whatever its case, so `sam` does not match
    `same`."""
    private = personal() if private is None else private
    for field, text in texts_of(row):
        plain = text.replace("\\\\", "\\").replace("\\", "/")
        for what, secret in [] if field in NOT_A_PERSON else private:
            secret = re.escape(secret.replace("\\", "/"))
            if re.search(rf"(?<![^\W_]){secret}(?![^\W_])", plain, re.I):
                raise Personal(f"`{field}` holds {what}")
        if re.search(r"[\w.+-]+@[\w-]+\.\w+", plain):
            raise Personal(f"`{field}` holds an e-mail address")
        if re.search(r"(?:\b[a-z]:|^|\s|/[a-z])/(?:users|home)/\w", plain, re.I):
            raise Personal(f"`{field}` holds a home path")


def write(file, row, private=None):
    """Adds `row` to the open `file`. An answer that holds something personal is
    left out and said to be, so that the run itself still counts; anything else
    personal stops here with nothing written."""
    try:
        check(row, private)
    except Personal as why:
        if "answer" not in row:
            raise
        check({**row, "answer": "", "why": ""}, private)
        row = {**row, "answer": f"(left out: {why})", "why": "(left out)" if row.get("why") else ""}
    file.write(json.dumps(row, ensure_ascii=False) + "\n")
    file.flush()


def machine(note=""):
    """The first line of a file. How busy the computer was is read over 3 s."""
    import ctypes
    import winreg

    class Memory(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint32), ("load", ctypes.c_uint32), ("sizes", ctypes.c_uint64 * 7)]

    def value(key, name):
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key) as opened:
            return str(winreg.QueryValueEx(opened, name)[0]).strip()

    def times():
        idle, kernel, user = (ctypes.c_uint64() for _ in range(3))
        ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
        return idle.value, kernel.value + user.value  # the kernel's time holds the idle time

    memory = Memory(size=ctypes.sizeof(Memory))
    ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(memory))
    idle, every = times()
    time.sleep(3)
    idle_then, every_then = times()
    system = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"
    return {
        "machine": {
            "windows": f"{platform.release()} {value(system, 'DisplayVersion')}, "
                       f"build {sys.getwindowsversion().build}.{value(system, 'UBR')}",
            "cpu": value(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"),
            "threads": os.cpu_count(),
            "memory_gb": round(memory.sizes[0] / 2**30),
            "memory_free_gb": round(memory.sizes[1] / 2**30),
            "cpu_busy_percent": round(100 * (1 - (idle_then - idle) / max(1, every_then - every))),
        },
        "date": time.strftime("%Y-%m-%d"),
        "note": note,
    }


def read(path):
    """The machine's line and the rows of a file."""
    lines = [json.loads(line) for line in Path(path).read_text(encoding="utf-8").splitlines() if line.strip()]
    return lines[0], lines[1:]
