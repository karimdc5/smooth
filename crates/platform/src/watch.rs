//! Who has the mouse while Rogue works the computer. The user stops him with a move of it, so it has to be told apart
//! whether the mouse was moved, whether a program moved the pointer, or whether Windows only put it somewhere else than
//! he wanted it, such as at the edge between two screens of different height.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Why he let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Escape,
    /// The mouse was moved that far, in pixels.
    Mouse(i32),
    /// The same, but it came from a program, such as one for working on this computer from afar.
    Program(i32),
    /// The button for it, or the end of the chat.
    Told,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Who {
    Mouse,
    Program,
    /// Nobody sent a movement, the pointer just is elsewhere.
    Nobody,
}

/// A hand that only rests on the mouse moves it a little. Further than that within `SOON` is meant.
const FAR: i32 = 60;
/// While he only thinks, nothing can be clicked by accident.
const FAR_IDLE: i32 = 90;
const SOON: u64 = 1000;
/// A slow move is meant as well, but what adds up over a minute is not.
const FAR_SLOW: i32 = 200;
const SLOW: u64 = 10_000;
/// So long after the last movement the pointer still may be on its way.
const FRESH: u64 = 120;

/// The movements that were not his.
#[derive(Default)]
struct Moves(VecDeque<(u64, i32, i32, Who)>);
impl Moves {
    fn add(&mut self, now: u64, dx: i32, dy: i32, who: Who) {
        if who != Who::Nobody && (dx, dy) != (0, 0) {
            self.0.push_back((now, dx, dy, who));
        }
        while self.0.front().is_some_and(|m| now.saturating_sub(m.0) > SLOW) {
            self.0.pop_front();
        }
    }
    /// How far it went from where it was at any time in the last `within`. Back and forth on the spot is not far.
    fn far(&self, now: u64, within: u64) -> (i32, Who) {
        let (mut x, mut y, mut best) = (0, 0, (0, Who::Nobody));
        for m in self.0.iter().rev().take_while(|m| now.saturating_sub(m.0) <= within) {
            (x, y) = (x + m.1, y + m.2);
            if x.abs() + y.abs() > best.0 {
                best = (x.abs() + y.abs(), best.1);
            }
            // The mouse itself counts more than a program that moves along.
            if best.1 != Who::Mouse {
                best.1 = m.3;
            }
        }
        best
    }
    fn why(&self, now: u64, acting: bool) -> Option<Why> {
        let far = |within, most| Some(self.far(now, within)).filter(|f| f.0 > most);
        let (n, who) = far(SOON, if acting { FAR } else { FAR_IDLE }).or_else(|| far(SLOW, FAR_SLOW))?;
        Some(if who == Who::Mouse { Why::Mouse(n) } else { Why::Program(n) })
    }
}

struct Track {
    /// Where the pointer was seen or put last.
    at: Option<POINT>,
    moves: Moves,
    /// Moving the mouse stops him. Not before he has used it himself, and not after the user had to click something.
    armed: bool,
    acting: bool,
    why: Option<Why>,
}
static TRACK: Mutex<Track> = Mutex::new(Track { at: None, moves: Moves(VecDeque::new()), armed: false, acting: false, why: None });
/// When a movement came last: from the mouse, and from a program. In milliseconds since the start of Windows.
static MOUSE: AtomicU64 = AtomicU64::new(0);
static PROGRAM: AtomicU64 = AtomicU64::new(0);
/// How many hooks keep the two above.
static HOOKED: AtomicU32 = AtomicU32::new(0);

fn track() -> MutexGuard<'static, Track> {
    TRACK.lock().unwrap_or_else(|e| e.into_inner())
}
fn ticks() -> u64 {
    unsafe { GetTickCount64() }
}
fn pointer() -> Option<POINT> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok().map(|_| p)
}
impl Track {
    fn look(&mut self) -> Option<Why> {
        let now = ticks();
        if let Some(p) = pointer() {
            if let Some(a) = self.at.filter(|a| *a != p) {
                let fresh = |t: &AtomicU64| now.saturating_sub(t.load(SeqCst)) <= FRESH;
                // If nobody can say who it was, it was the user.
                let who = if HOOKED.load(SeqCst) == 0 || fresh(&MOUSE) { Who::Mouse } else if fresh(&PROGRAM) { Who::Program } else { Who::Nobody };
                self.moves.add(now, p.x - a.x, p.y - a.y, who);
            }
            self.at = Some(p);
        }
        if self.why.is_none() {
            // The lowest bit: it was pressed since the last look.
            if unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } != 0 {
                self.why = Some(Why::Escape);
            } else if self.armed {
                self.why = self.moves.why(now, self.acting);
            }
        }
        self.why
    }
}
/// What there is against going on. Once there is something, it stays until the next `begin`.
pub fn look() -> Option<Why> {
    track().look()
}
/// Put the pointer there. False if Windows left it somewhere else.
pub(crate) fn put(to: POINT) -> Result<bool, Why> {
    let mut t = track();
    if let Some(w) = t.look() {
        return Err(w);
    }
    unsafe {
        let _ = SetCursorPos(to.x, to.y);
    }
    // Between screens of different height there is nothing, and there it stays at the edge. That was not the user.
    t.at = pointer().or(t.at);
    Ok(t.at.is_some_and(|p| (p.x - to.x).abs() + (p.y - to.y).abs() <= 2))
}
/// He is about to use the mouse. If the user's hand is still on its way, such as from a button that let him, he waits for it.
pub(crate) fn take() -> Result<(), Why> {
    let since = Instant::now();
    loop {
        let mut t = track();
        if let Some(w) = t.look() {
            return Err(w);
        }
        let moving = t.moves.far(ticks(), 300);
        if t.armed || moving.0 < 8 {
            if !t.armed {
                (t.armed, t.moves) = (true, Moves::default());
            }
            t.acting = true;
            return Ok(());
        }
        // The user is at something else.
        if since.elapsed() > Duration::from_millis(3000) {
            let w = if moving.1 == Who::Mouse { Why::Mouse(moving.0) } else { Why::Program(moving.0) };
            t.why = Some(w);
            return Err(w);
        }
        drop(t);
        std::thread::sleep(Duration::from_millis(10));
    }
}
/// For now he only thinks.
pub(crate) fn rest() {
    track().acting = false;
}
/// The user was asked something and needed the mouse for the answer.
pub fn let_go() {
    let mut t = track();
    (t.armed, t.acting, t.moves) = (false, false, Moves::default());
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && w.0 as u32 == WM_MOUSEMOVE {
            let m = &*(l.0 as *const MSLLHOOKSTRUCT);
            if m.flags & (LLMHF_INJECTED | LLMHF_LOWER_IL_INJECTED) == 0 {
                MOUSE.store(GetTickCount64(), SeqCst);
            } else if m.dwExtraInfo != crate::keys::OURS {
                PROGRAM.store(GetTickCount64(), SeqCst);
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
/// Watches until it is dropped.
pub struct Watch {
    over: Arc<AtomicBool>,
    hook: Arc<AtomicU32>,
}
/// Start anew. `stop` is set as soon as the user wants him to stop, whatever he is at.
pub fn begin(stop: Arc<AtomicBool>) -> Watch {
    // What was pressed before does not count.
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) };
    *track() = Track { at: pointer(), moves: Moves::default(), armed: false, acting: false, why: None };
    let all = Watch { over: Arc::default(), hook: Arc::default() };
    let (tx, rx) = std::sync::mpsc::channel();
    let id = all.hook.clone();
    crate::util::thread("mouse", move || unsafe {
        // Every movement on this computer waits for the hook, and the model may keep the processor busy.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0);
        if h.is_ok() {
            HOOKED.fetch_add(1, SeqCst);
        }
        let mut m = MSG::default();
        // So that there is a queue for the message that ends it.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        id.store(GetCurrentThreadId(), SeqCst);
        let _ = tx.send(());
        let Ok(h) = h else { return };
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        HOOKED.fetch_sub(1, SeqCst);
        let _ = UnhookWindowsHookEx(h);
    });
    let _ = rx.recv_timeout(Duration::from_secs(2));
    let over = all.over.clone();
    crate::util::thread("watch", move || {
        while !over.load(SeqCst) {
            if look().is_some() {
                stop.store(true, SeqCst);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    all
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        let id = self.hook.load(SeqCst);
        if id != 0 {
            unsafe {
                let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn moves(all: &[(u64, i32, i32, Who)]) -> Moves {
        let mut m = Moves::default();
        all.iter().for_each(|a| m.add(a.0, a.1, a.2, a.3));
        m
    }
    #[test]
    fn a_real_move_stops_him_at_once() {
        // 20 pixels every 10 ms, an easy push: over within 40 ms while he acts, and 50 while he thinks.
        let push: Vec<_> = (0..5).map(|i| (1000 + i * 10, 20, 0, Who::Mouse)).collect();
        assert_eq!(moves(&push[..3]).why(1020, true), None);
        assert_eq!(moves(&push[..4]).why(1030, true), Some(Why::Mouse(80)));
        assert_eq!(moves(&push).why(1040, false), Some(Why::Mouse(100)));
        // Slow, but always in one direction.
        let slow: Vec<_> = (0..90).map(|i| (i * 100, 3, 0, Who::Mouse)).collect();
        assert!(matches!(moves(&slow).why(8900, true), Some(Why::Mouse(_))));
        // From one side to the other, and back to where it was.
        assert_eq!(moves(&[(0, 90, 0, Who::Mouse), (100, -90, 0, Who::Mouse)]).why(100, true), Some(Why::Mouse(90)));
    }
    #[test]
    fn what_adds_up_over_minutes_does_not() {
        // A resting hand, or a sensor that creeps: 1 pixel in 100 ms, all the while a slow model thinks.
        let mut m = Moves::default();
        for i in 0..1200 {
            m.add(i * 100, 1, 0, Who::Mouse);
            assert_eq!(m.why(i * 100, true), None, "after {} s", i / 10);
        }
        // It trembles on the spot.
        let shake: Vec<_> = (0..500).map(|i| (i * 10, if i % 2 == 0 { 6 } else { -6 }, 0, Who::Mouse)).collect();
        assert_eq!(moves(&shake).why(4990, true), None);
    }
    #[test]
    fn it_says_who_it_was() {
        assert_eq!(moves(&[(0, 300, 0, Who::Program)]).why(10, true), Some(Why::Program(300)));
        assert_eq!(moves(&[(0, 300, 0, Who::Program), (5, 20, 0, Who::Mouse)]).why(10, true), Some(Why::Mouse(320)));
        // Windows put it elsewhere, such as at the edge of a screen.
        assert_eq!(moves(&[(0, 0, 360, Who::Nobody)]).why(10, true), None);
    }
    fn sees_every_pixel() {
        let _ = unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    }
    /// Touches nothing: tells for 20 seconds who moves the pointer, and when he would have stopped.
    #[test]
    #[ignore]
    fn who_moves_it() {
        sees_every_pixel();
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(20) {
            let _w = begin(Default::default());
            track().armed = true;
            while look().is_none() && since.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(5));
            }
            println!("{:.2} s: {:?}, hooks {}", since.elapsed().as_secs_f32(), look(), HOOKED.load(SeqCst));
        }
    }
    /// Moves the real pointer. `VOID`: "x,y>x,y", a way that crosses a place where there is no screen.
    #[test]
    #[ignore]
    fn the_real_pointer() {
        sees_every_pixel();
        let home = pointer().unwrap();
        let elsewhere = |x: i32, y: i32| unsafe { SetCursorPos(x, y).unwrap() };
        let stop = Arc::new(AtomicBool::new(false));
        // Another program that puts it elsewhere, without a movement. That does not stop him.
        let w = begin(stop.clone());
        take().unwrap();
        put(POINT { x: 400, y: 400 }).unwrap();
        MOUSE.store(0, SeqCst);
        PROGRAM.store(0, SeqCst);
        elsewhere(900, 700);
        std::thread::sleep(Duration::from_millis(80));
        println!("put elsewhere: {:?}, event from mouse {}, from program {}", look(), MOUSE.load(SeqCst) != 0, PROGRAM.load(SeqCst) != 0);
        drop(w);
        for v in std::env::var("VOID").unwrap_or_default().split(' ').filter(|v| !v.is_empty()) {
            let n: Vec<i32> = v.split([',', '>']).map(|n| n.parse().unwrap()).collect();
            let _w = begin(stop.clone());
            take().unwrap();
            put(POINT { x: n[0], y: n[1] }).unwrap();
            let (mut worst, mut old) = (0, false);
            for i in 1..=28 {
                let t = i as f32 / 28.0;
                let t = t * t * (3.0 - 2.0 * t);
                let p = POINT { x: n[0] + ((n[2] - n[0]) as f32 * t) as i32, y: n[1] + ((n[3] - n[1]) as f32 * t) as i32 };
                put(p).unwrap();
                std::thread::sleep(Duration::from_millis(9));
                let q = pointer().unwrap();
                worst = worst.max((p.x - q.x).abs() + (p.y - q.y).abs());
                old |= (p.x - q.x).abs() + (p.y - q.y).abs() > FAR;
            }
            println!("{v}: off by {worst} at most, before he stopped: {old}, now: {:?}, arrived {:?}", look(), put(POINT { x: n[2], y: n[3] }));
        }
        // A movement sent by a program, as one for remote control does.
        let _w = begin(stop.clone());
        take().unwrap();
        stop.store(false, SeqCst);
        let since = Instant::now();
        let mut at = None;
        for _ in 0..40 {
            let mut i = crate::hands::mouse(MOUSEEVENTF_MOVE);
            (i.Anonymous.mi.dx, i.Anonymous.mi.dy, i.Anonymous.mi.dwExtraInfo) = (12, 0, 0);
            unsafe { SendInput(&[i], size_of::<INPUT>() as i32) };
            std::thread::sleep(Duration::from_millis(8));
            if stop.load(SeqCst) {
                at = Some(since.elapsed());
                break;
            }
        }
        println!("moved by a program: {:?} after {at:?}", look());
        elsewhere(home.x, home.y);
    }
}
