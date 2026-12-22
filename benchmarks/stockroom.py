"""Builds the test app Stockroom, lists it with Windows as an installer would,
and reads what it holds. Windows only; nothing is downloaded.

    python stockroom.py remove     takes away what a killed run left, of any folder

A tool opens an app by its name, and the tools look in different places: offhand
in the Start menu, agent-desktop under the registry's `App Paths`. An installer
fills both, so `installed` does too, for the person's account alone and for as
long as the run lasts."""

import contextlib
import ctypes
import getpass
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path, PureWindowsPath

HERE = Path(__file__).resolve().parent
BUILD = HERE / "build"
FOLDER = Path(os.environ.get("APPDATA", "")) / "Microsoft/Windows/Start Menu/Programs/Stockroom (offhand benchmark)"
KEYS = r"Software\Microsoft\Windows\CurrentVersion\App Paths"


def only_one(name="offhand-benchmark"):
    """Stops when another process of this account holds `name`. Windows ends the hold with the process, however it
    ends, so nothing is left to clear. Two runs would share the Start menu entry and the port of the pages."""
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateMutexW.restype = ctypes.c_void_p  # never closed: that is the hold
    held = kernel.CreateMutexW(None, False, rf"Global\{name}-{getpass.getuser()}")
    if not held or ctypes.get_last_error() == 183:  # ERROR_ALREADY_EXISTS
        sys.exit("Another benchmark is running on this account, here or in another folder. Wait until it is done, "
                 "or end it: one runs at a time.")


def names(copies):
    return ["Stockroom"] + [f"Stockroom {n}" for n in range(2, copies + 1)]


def program(name):
    return BUILD / f"{name}.exe"


def state_file(name):
    return BUILD / f"{name}.state.json"


def build(copies=1):
    """One program file per copy, since a tool may take two copies of one file for one app."""
    frameworks = Path(os.environ["WINDIR"]) / "Microsoft.NET"
    compilers = [p for p in (frameworks / f / "v4.0.30319/csc.exe" for f in ("Framework64", "Framework")) if p.exists()]
    if not compilers:
        sys.exit("The C# compiler of .NET Framework 4 is not on this computer, so Stockroom cannot be built.")
    BUILD.mkdir(exist_ok=True)
    for name in names(copies):
        subprocess.run([str(compilers[0]), "/nologo", "/target:winexe", "/optimize", f"/out:{program(name)}",
                        "/r:System.Web.Extensions.dll", str(HERE / "stockroom/Stockroom.cs")], check=True)


def shortcut(link, target):
    """Writes a .lnk through the shell's own IShellLinkW. The scripts' way, WScript.Shell, fails on a path with a
    letter outside the system's code page, such as the home of a user with an Arabic name."""
    ole, made = ctypes.OleDLL("ole32"), ctypes.c_void_p()

    def guid(text):
        value = (ctypes.c_byte * 16)()
        ole.CLSIDFromString(text, value)
        return value

    def call(thing, place, *args):  # a method by its place in the interface
        methods = ctypes.cast(thing, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p)))[0]
        kinds = [type(arg) for arg in args]
        return ctypes.WINFUNCTYPE(ctypes.HRESULT, ctypes.c_void_p, *kinds)(methods[place])(thing, *args)
    ole.CoInitialize(None)
    ole.CoCreateInstance(guid("{00021401-0000-0000-C000-000000000046}"), None, 1,  # ShellLink, in this process
                         guid("{000214F9-0000-0000-C000-000000000046}"), ctypes.byref(made))
    file = ctypes.c_void_p()
    call(made, 20, ctypes.c_wchar_p(str(target)))  # SetPath
    call(made, 0, ctypes.cast(guid("{0000010B-0000-0000-C000-000000000046}"), ctypes.c_void_p),  # IPersistFile
         ctypes.cast(ctypes.byref(file), ctypes.c_void_p))
    call(file, 6, ctypes.c_wchar_p(str(link)), ctypes.c_int(True))  # Save
    for thing in (file, made):
        call(thing, 2)  # Release


def listed(name):
    """The program the registry gives for `name`, which could be another maker's."""
    import winreg
    try:
        return winreg.QueryValue(winreg.HKEY_CURRENT_USER, rf"{KEYS}\{name}.exe")
    except FileNotFoundError:
        return None


def ours(name):
    """Whether `name` is listed as a Stockroom that this script built, in this folder or in another one."""
    return PureWindowsPath(listed(name) or "").parts[-2:] == ("build", f"{name}.exe")


def register(name):
    import winreg
    FOLDER.mkdir(parents=True, exist_ok=True)
    shortcut(FOLDER / f"{name}.lnk", program(name))
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"{KEYS}\{name}.exe") as key:
        winreg.SetValueEx(key, None, 0, winreg.REG_SZ, str(program(name)))


def remove(some):
    """Takes the listing of the apps called `some` away, and no other program's."""
    import winreg
    for name in some:
        (FOLDER / f"{name}.lnk").unlink(missing_ok=True)
        if ours(name):
            winreg.DeleteKey(winreg.HKEY_CURRENT_USER, rf"{KEYS}\{name}.exe")
    with contextlib.suppress(OSError):
        FOLDER.rmdir()


def left():
    """The names a killed run left listed, whatever their number and their folder."""
    import winreg
    found = {link.stem for link in FOLDER.glob("Stockroom*.lnk")}
    with contextlib.suppress(FileNotFoundError), winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEYS) as keys:
        for at in range(winreg.QueryInfoKey(keys)[0]):
            name = winreg.EnumKey(keys, at).removesuffix(".exe")
            if re.fullmatch(r"Stockroom( \d+)?", name) and ours(name):
                found.add(name)
    return sorted(found)


@contextlib.contextmanager
def installed(copies=1):
    """Lists the copies for as long as the `with` lasts, and takes away what it listed itself."""
    for name in names(copies):
        if listed(name) and not ours(name):
            sys.exit(f"{name}.exe is already listed as {listed(name)}, a program of yours. Nothing was changed.")
    build(copies)
    made = []
    try:
        for name in names(copies):
            made.append(name)
            register(name)
        time.sleep(3)  # the shell takes a moment to list a new Start menu entry
        yield
    finally:
        remove(made)


def held(name):
    """What the app wrote last, or None when it was never opened."""
    try:
        return json.loads(state_file(name).read_text(encoding="utf-8"))
    except FileNotFoundError:
        return None


def forget(name):
    state_file(name).unlink(missing_ok=True)


if __name__ == "__main__":
    if sys.argv[1:] != ["remove"]:
        sys.exit(__doc__)
    only_one()  # what a run that is going on listed is no leftover
    print("Removed:", ", ".join(gone := left()) or "nothing was left")
    remove(gone)
