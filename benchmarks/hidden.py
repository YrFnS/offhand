"""A desktop nobody sees, and a job that ends what was started on it. Windows only.

    with Desktop() as desktop:
        process = desktop.start(["notepad.exe"])
        while desktop.ended(process) is None:
            ...

The desktop is made with CreateDesktopW and is never switched to, so a window
opened there never reaches the person's screen, and nothing there takes their
pointer, keyboard or front window. A job object holds every process started
there and all it starts; leaving the `with` ends them and waits until they are
gone. `Desktop(shown=True)` keeps the job and works on the person's own screen."""

import ctypes
import itertools
import os
import subprocess
import threading
import time
from ctypes import wintypes as w

import msvcrt

k = ctypes.WinDLL("kernel32", use_last_error=True)
u = ctypes.WinDLL("user32", use_last_error=True)


class STARTUPINFO(ctypes.Structure):
    _fields_ = [
        ("cb", w.DWORD), ("lpReserved", w.LPWSTR), ("lpDesktop", w.LPWSTR), ("lpTitle", w.LPWSTR),
        ("dwX", w.DWORD), ("dwY", w.DWORD), ("dwXSize", w.DWORD), ("dwYSize", w.DWORD),
        ("dwXCountChars", w.DWORD), ("dwYCountChars", w.DWORD), ("dwFillAttribute", w.DWORD),
        ("dwFlags", w.DWORD), ("wShowWindow", w.WORD), ("cbReserved2", w.WORD),
        ("lpReserved2", ctypes.c_void_p), ("hStdInput", w.HANDLE), ("hStdOutput", w.HANDLE),
        ("hStdError", w.HANDLE),
    ]


class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [("hProcess", w.HANDLE), ("hThread", w.HANDLE), ("pid", w.DWORD), ("tid", w.DWORD)]


class LIMITS(ctypes.Structure):  # JOBOBJECT_EXTENDED_LIMIT_INFORMATION
    _fields_ = [
        ("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
        ("LimitFlags", w.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
        ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", w.DWORD),
        ("Affinity", ctypes.c_size_t), ("PriorityClass", w.DWORD), ("SchedulingClass", w.DWORD),
        ("IoCounters", ctypes.c_uint64 * 6), ("ProcessMemoryLimit", ctypes.c_size_t),
        ("JobMemoryLimit", ctypes.c_size_t), ("PeakProcessMemoryUsed", ctypes.c_size_t),
        ("PeakJobMemoryUsed", ctypes.c_size_t),
    ]


class COUNTS(ctypes.Structure):  # JOBOBJECT_BASIC_ACCOUNTING_INFORMATION
    _fields_ = [("times", ctypes.c_int64 * 4), ("faults", w.DWORD), ("total", w.DWORD),
                ("active", w.DWORD), ("ended", w.DWORD)]


u.CreateDesktopW.restype = w.HANDLE
u.CreateDesktopW.argtypes = [w.LPCWSTR, w.LPCWSTR, ctypes.c_void_p, w.DWORD, w.DWORD, ctypes.c_void_p]
u.CloseDesktop.argtypes = [w.HANDLE]
k.CreateJobObjectW.restype = w.HANDLE
k.CreateJobObjectW.argtypes = [ctypes.c_void_p, w.LPCWSTR]
k.AssignProcessToJobObject.argtypes = [w.HANDLE, w.HANDLE]
k.SetInformationJobObject.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.DWORD]
k.QueryInformationJobObject.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.DWORD, ctypes.c_void_p]
k.TerminateJobObject.argtypes = [w.HANDLE, w.UINT]
k.TerminateProcess.argtypes = [w.HANDLE, w.UINT]
k.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
k.ResumeThread.argtypes = [w.HANDLE]
k.CloseHandle.argtypes = [w.HANDLE]
k.GetExitCodeProcess.argtypes = [w.HANDLE, ctypes.POINTER(w.DWORD)]

MADE = itertools.count(1)
# Handles are inheritable only while one process is being started.
STARTING = threading.Lock()


def checked(result):
    if not result:
        raise ctypes.WinError(ctypes.get_last_error())
    return result


class Desktop:
    def __init__(self, shown=False):
        # Runs at the same time need desktops apart, so each gets its own name.
        self.name = None if shown else f"benchmark-{os.getpid()}-{next(MADE)}"
        # Every right to a desktop but DESKTOP_SWITCHDESKTOP.
        self.desktop = None if shown else checked(u.CreateDesktopW(self.name, None, None, 0, 0x00FF, None))
        self.processes = []
        self.job = checked(k.CreateJobObjectW(None, None))
        limits = LIMITS(LimitFlags=0x2000)  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        checked(k.SetInformationJobObject(self.job, 9, ctypes.byref(limits), ctypes.sizeof(limits)))

    def __enter__(self):
        return self

    def start(self, command, out=os.devnull, cwd=None, env=None, said=None):
        """Starts a program and gives the handle of its process. It reads the open file `said`, or nothing."""
        block = None
        if env is not None:
            text = "".join(f"{name}={value}\0" for name, value in sorted(env.items(), key=lambda e: e[0].upper()))
            block = ctypes.create_unicode_buffer(text + "\0")
        line = ctypes.create_unicode_buffer(subprocess.list2cmdline(command))
        pi = PROCESS_INFORMATION()
        with STARTING, open(os.devnull, "rb") as nul, open(out, "wb") as told, \
                open(os.devnull if out == os.devnull else f"{out}.err", "wb") as err:
            handles = [msvcrt.get_osfhandle(f.fileno()) for f in (said or nul, told, err)]
            for handle in handles:
                os.set_handle_inheritable(handle, True)
            si = STARTUPINFO(cb=ctypes.sizeof(STARTUPINFO), lpDesktop=self.name, dwFlags=0x100,
                             hStdInput=handles[0], hStdOutput=handles[1], hStdError=handles[2])
            # CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW
            checked(k.CreateProcessW(None, line, None, None, True, 0x4 | 0x400 | 0x08000000, block,
                                     None if cwd is None else str(cwd), ctypes.byref(si), ctypes.byref(pi)))
            os.set_handle_inheritable(handles[0], False)  # `said` stays open here
        joined = k.AssignProcessToJobObject(self.job, pi.hProcess)
        error = ctypes.get_last_error()
        if joined:
            k.ResumeThread(pi.hThread)
        else:  # it has run nothing, and nothing else would end it
            k.TerminateProcess(pi.hProcess, 1)
        k.CloseHandle(pi.hThread)
        if not joined:
            k.CloseHandle(pi.hProcess)
            raise ctypes.WinError(error)
        self.processes.append(pi.hProcess)
        return pi.hProcess

    def ended(self, process):
        """The exit code, or None when it still runs a fifth of a second from now."""
        if k.WaitForSingleObject(process, 200):
            return None
        code = w.DWORD()
        k.GetExitCodeProcess(process, ctypes.byref(code))
        return code.value

    def __exit__(self, *_):
        k.TerminateJobObject(self.job, 1)
        # An app that is still ending counts as open to the next run.
        counts, until = COUNTS(), time.monotonic() + 15
        while time.monotonic() < until:
            k.QueryInformationJobObject(self.job, 1, ctypes.byref(counts), ctypes.sizeof(counts), None)
            if not counts.active:
                break
            time.sleep(0.05)
        for handle in [*self.processes, self.job]:
            k.CloseHandle(handle)
        if self.desktop:
            u.CloseDesktop(self.desktop)
