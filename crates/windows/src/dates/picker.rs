//! What is asked of the window that is a date picker. Its messages carry a
//! pointer (`SYSTEMTIME`), and Windows copies nothing over for a control of
//! its own, so what it points to is put into the memory of the picker's app,
//! in a page made for that and given back after it. UI Automation asks such
//! controls the same way.

use std::cell::Cell;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::Duration;

use offhand_core::actions::{Key, NamedKey};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, SYSTEMTIME};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows::Win32::UI::Accessibility::UIA_E_INVALIDOPERATION;
use windows::Win32::UI::Controls::{
    DTM_GETMONTHCAL, DTM_GETRANGE, DTM_GETSYSTEMTIME, DTM_SETSYSTEMTIME, DTS_SHOWNONE, GDT_NONE,
    GDT_VALID, GDTR_MAX, GDTR_MIN,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::core::{Error, HRESULT, Result};

use super::moment::{Arrow, Date, Moment, Time};
use super::turning::{Kind, Seen, Step};
use crate::classic::Control;
use crate::classic::forms::Click;
use crate::post::pressed;

/// How much of the text on a picker is looked at.
const TEXT: usize = 256;

pub(super) struct Picker {
    window: HWND,
    wait: Duration,
    control: Control,
    process: HANDLE,
    /// Room for two `SYSTEMTIME` in the memory of the picker's app.
    room: *mut c_void,
    /// The app may still come to a message that points to the room, so that
    /// is left to it.
    late: Cell<bool>,
}

impl Drop for Picker {
    fn drop(&mut self) {
        // SAFETY: the room was made in this process by `open`, no message
        // that points to it is on its way, and the handle is closed once.
        unsafe {
            if !self.late.get() {
                _ = VirtualFreeEx(self.process, self.room, 0, MEM_RELEASE);
            }
            _ = CloseHandle(self.process);
        }
    }
}

pub(super) fn moment(time: &SYSTEMTIME) -> Moment {
    Moment {
        date: Date {
            year: time.wYear,
            month: time.wMonth,
            day: time.wDay,
        },
        time: Time {
            hour: time.wHour,
            minute: time.wMinute,
            second: time.wSecond,
            millis: time.wMilliseconds,
        },
    }
}

/// The day of the week is left for the picker to say.
fn system_time(Moment { date, time }: Moment) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: date.year,
        wMonth: date.month,
        wDayOfWeek: 0,
        wDay: date.day,
        wHour: time.hour,
        wMinute: time.minute,
        wSecond: time.second,
        wMilliseconds: time.millis,
    }
}

impl Picker {
    /// `wait` is how long the app may take over one message.
    pub(super) fn open(window: HWND, wait: Duration) -> Result<Self> {
        let access = PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
        let mut id = 0;
        // SAFETY: the first call fills `id`, and leaves it for a handle that
        // names no window. The second takes values, and fails for a process
        // that is gone or that offhand may not write to.
        let process = unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut id));
            OpenProcess(access, false, id)
        }?;
        let size = size_of::<[SYSTEMTIME; 2]>();
        // SAFETY: `process` is a live handle, and Windows picks the place.
        let room = unsafe {
            VirtualAllocEx(
                process,
                None,
                size,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if room.is_null() {
            let why = Error::from_thread();
            // SAFETY: the handle was opened above and is closed once.
            _ = unsafe { CloseHandle(process) };
            return Err(why);
        }
        Ok(Self {
            window,
            wait,
            control: Control::new(window, wait),
            process,
            room,
            late: Cell::new(false),
        })
    }

    /// Sends `message` with the room as its pointer.
    fn ask(&self, message: u32, w: usize) -> Result<isize> {
        let answer = self.control.send(message, w, self.room as isize);
        if answer.is_err() {
            self.late.set(true);
        }
        answer
    }

    /// The same, and the times that the app has put into the room.
    fn asked(&self, message: u32) -> Result<(isize, [SYSTEMTIME; 2])> {
        let answer = self.ask(message, 0)?;
        let mut times = [SYSTEMTIME::default(); 2];
        let (to, size) = ((&raw mut times).cast(), size_of::<[SYSTEMTIME; 2]>());
        // SAFETY: the room and `times` are both of `size` bytes, and any
        // bytes are a `SYSTEMTIME`.
        unsafe { ReadProcessMemory(self.process, self.room, to, size, None) }?;
        Ok((answer, times))
    }

    /// Whether its calendar is open, which takes the keys then.
    pub(super) fn is_open(&self) -> Result<bool> {
        Ok(self.control.send(DTM_GETMONTHCAL, 0, 0)? != 0)
    }

    pub(super) fn kind(&self) -> Result<Kind> {
        let (set, [least, most]) = self.asked(DTM_GETRANGE)?;
        let end = |flag: u32, time| (set as u32 & flag != 0).then(|| moment(time));
        Ok(Kind {
            range: (end(GDTR_MIN, &least), end(GDTR_MAX, &most)),
            boxed: self.control.style() as u32 & DTS_SHOWNONE != 0,
        })
    }

    pub(super) fn read(&self) -> Result<Seen> {
        let (answer, [time, _]) = self.asked(DTM_GETSYSTEMTIME)?;
        let moment = match answer {
            valid if valid == GDT_VALID.0 as isize => Some(moment(&time)),
            none if none == GDT_NONE.0 as isize => None,
            _ => return Err(HRESULT(UIA_E_INVALIDOPERATION as i32).into()),
        };
        Ok(Seen {
            moment,
            text: self.control.text(TEXT)?,
        })
    }

    pub(super) fn take(&self, step: Step) -> Result<Seen> {
        match step {
            Step::Hold(moment) => self.hold(moment)?,
            Step::Press(Arrow::Up) => self.press(NamedKey::Up)?,
            Step::Press(Arrow::Down) => self.press(NamedKey::Down)?,
            Step::Next => self.press(NamedKey::Right)?,
        }
        self.read()
    }

    /// What it answers is not asked: it says yes to a time outside its range
    /// too, and keeps the one it has.
    fn hold(&self, moment: Option<Moment>) -> Result<()> {
        let kind = if moment.is_some() {
            GDT_VALID
        } else {
            GDT_NONE
        };
        let time = moment.map(system_time).unwrap_or_default();
        let (from, size) = ((&raw const time).cast(), size_of::<SYSTEMTIME>());
        // SAFETY: `time` is of `size` bytes, and the room of twice that.
        unsafe { WriteProcessMemory(self.process, self.room, from, size, None) }?;
        self.ask(DTM_SETSYSTEMTIME, kind.0 as usize)?;
        Ok(())
    }

    /// What the app does on the news of a date runs inside this, so it is sent
    /// as a click is.
    fn press(&self, key: NamedKey) -> Result<()> {
        let messages = pressed(Key::Named(key)).expect("Windows has a code for each arrow key");
        Click::new(self.window, messages.to_vec(), self.wait).run()
    }
}
