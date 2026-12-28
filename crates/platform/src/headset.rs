//! The battery of the Corsair VOID MAX WIRELESS headset, asked of its HID control interface.
use crate::util::reg_keys;
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const CLASS: &str = r"SYSTEM\CurrentControlSet\Control\DeviceClasses\{4d1e55b2-f16f-11cf-88cb-001111000030}";
/// How long the headset gets to answer.
const TIMEOUT: u32 = 1500;

/// The col04 interface of the headset's receiver, whose instance suffix can change.
fn path() -> Option<String> {
    reg_keys(HKEY_LOCAL_MACHINE, CLASS).into_iter().find_map(|k| {
        let l = k.to_lowercase();
        let ours = l.contains("vid_1b1c&pid_2a12") && l.contains("col04") && k.starts_with("##?#");
        ours.then(|| [r"\\?\", &k[4..]].concat())
    })
}

fn pending(r: &windows::core::Result<()>) -> bool {
    r.is_ok() || r.as_ref().err().map(|e| e.code()) == Some(ERROR_IO_PENDING.to_hresult())
}

/// Waits for an overlapped operation that has started; cancels it when it takes too long.
unsafe fn finish(h: HANDLE, ov: &OVERLAPPED, started: &windows::core::Result<()>, n: &mut u32) -> bool {
    if started.is_err() {
        if WaitForSingleObject(ov.hEvent, TIMEOUT) != WAIT_OBJECT_0 {
            let _ = CancelIoEx(h, Some(ov as *const _));
            // The buffers must stay alive until the cancellation is done.
            let _ = GetOverlappedResult(h, ov, n, true);
            return false;
        }
    }
    GetOverlappedResult(h, ov, n, false).is_ok()
}

/// The charge in percent, or None when the headset is off or does not answer.
pub fn battery() -> Option<u8> {
    let path = path()?;
    unsafe {
        let h = CreateFileW(
            &HSTRING::from(path.as_str()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            None,
        )
        .ok()?;
        let result = ask(h);
        let _ = CloseHandle(h);
        result
    }
}

unsafe fn ask(h: HANDLE) -> Option<u8> {
    let event = CreateEventW(None, true, false, None).ok()?;
    let wevent = CreateEventW(None, true, false, None).ok();
    let out = wevent.and_then(|wevent| {
        let mut packet = [0u8; 64];
        packet[..4].copy_from_slice(&[2, 0x09, 0x02, 0x0F]);
        let mut reply = [0u8; 64];
        // Start listening before asking, so the answer is not missed.
        let mut rov = OVERLAPPED { hEvent: event, ..Default::default() };
        let mut got = 0u32;
        let reading = ReadFile(h, Some(&mut reply), Some(&mut got), Some(&mut rov));
        let mut answer = None;
        if pending(&reading) {
            let mut wov = OVERLAPPED { hEvent: wevent, ..Default::default() };
            let mut wrote = 0u32;
            let writing = WriteFile(h, Some(&packet), Some(&mut wrote), Some(&mut wov));
            let wrote_ok = pending(&writing) && finish(h, &wov, &writing, &mut wrote);
            if wrote_ok && finish(h, &rov, &reading, &mut got) && got >= 6 && reply[..4] == [1, 1, 2, 0] {
                let tenths = reply[4] as u32 | (reply[5] as u32) << 8;
                let pct = tenths / 10;
                answer = (pct <= 100).then_some(pct as u8);
            } else {
                let _ = CancelIoEx(h, Some(&rov as *const _));
                let _ = GetOverlappedResult(h, &rov, &mut got, true);
            }
        }
        let _ = CloseHandle(wevent);
        answer
    });
    let _ = CloseHandle(event);
    out
}
