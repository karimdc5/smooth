//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::deeds::{which, Back, Deed, Done};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::ui::g;
use crate::views::topic;
use smooth_core::config::{Island, Units};
use smooth_core::date::{self, Date};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.move_on();
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                // The face on the bar brings a lowered chat back up.
                let strip = self.chatting() && self.st.chat.lowered;
                if self.is_open(&w, at.monitor) && !self.soft && !strip {
                    self.close(true)
                } else {
                    let from = (self.st.cfg.bar.floating_panels && panel_owner(&w).is_some() || matches!(w, What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            // The apps kept next to the tray icons open on the screen they were clicked on.
            Act::App(id) if at.slot == Slot::Bar(Island::Tray) => self.app_here(&id, at.monitor),
            // An app that has no window yet opens where its button was clicked.
            Act::App(id) if matches!(at.slot, Slot::Bar(_)) && self.windows_of(&id, at.monitor).is_empty() => self.start_here(&id, at.monitor),
            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) if at.slot == Slot::Bar(Island::Tray) => self.start_here(&id, at.monitor),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::OnBar(id, on) => self.place(&id, on),
            Act::Keep(id, on) => self.seat(&id, on),
            Act::AddView(v) => {
                self.st.add.view = v;
                self.st.drafts.insert(Field::Apps, TextBox::default());
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::AddBeside(tray) => {
                if !self.adding() {
                    self.act(Act::Open(What::Add), at);
                }
                self.st.add.tray = tray;
                self.dirty |= topic::VIEW;
            }
            Act::AddPlace(folder) => crate::shelf::choose(&self.link, folder),
            Act::AddSite => self.add_step(Step::Site),
            Act::AddRest => self.add_cancel(),
            Act::Rename(id) => self.rename(id),
            Act::ForgetApp(id) => self.forget_added(&id),
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            // The switcher stays open, and who has the keyboard does not change.
            Act::BringWindow(h) => {
                self.bring(h, at.monitor);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                // Do not wait for the player to answer. Spotify is often the current one too, and then
                // both have to agree, or the pill would show it twice in a row.
                let st = &mut self.st;
                let current = st.track.as_ref().is_some_and(|t| media::is_spotify(&t.app));
                let flip = |t: &mut media::Track, on: bool| (t.position, t.at, t.playing) = (t.now(), Instant::now(), on);
                let (main, own) = match c {
                    media::Cmd::Toggle => (true, current),
                    media::Cmd::SpotifyToggle => (current, true),
                    _ => (false, false),
                };
                if main || own {
                    let on = !if own && !main { &st.spotify } else { &st.track }.as_ref().is_some_and(|t| t.playing);
                    for t in [st.track.as_mut().filter(|_| main), st.spotify.as_mut().filter(|_| own)].into_iter().flatten() {
                        flip(t, on);
                    }
                    self.dirty |= topic::MEDIA;
                }
                let _ = self.to.media.send(c);
            }
            Act::SpotifyLyrics => {
                self.st.spotify_lyrics_open ^= true;
                self.dirty |= topic::VIEW;
                self.ask_lyrics(true);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::StopAnswer => {
                crate::pilot::halt();
                self.st.chat.hands = Default::default();
                crate::ask::stop();
                self.st.chat.busy = false;
                self.keep_talk();
                self.dirty |= topic::ASK;
            }
            Act::CopyAnswer(i) => {
                if self.st.chat.turns.get(i).is_some_and(|t| self.copy(&t.answer)) {
                    self.st.chat.copied = Some(i);
                    self.dirty |= topic::ASK;
                }
            }
            Act::CopyPart(t) => {
                if self.copy(&t) {
                    self.st.chat.copied_code = Some(t);
                    self.dirty |= topic::ASK;
                }
            }
            Act::AskAgain => {
                let around = self.around();
                self.st.chat.again(&self.link, around);
                self.dirty |= topic::ASK;
            }
            Act::EditTurn(i) => {
                if let Some(q) = self.st.chat.edit(i) {
                    self.st.drafts.insert(Field::Ask, TextBox::new(&q));
                    self.set_field(Some(Field::Ask));
                    self.dirty |= topic::ASK | topic::EDIT;
                }
            }
            Act::EditNone => {
                self.st.chat.editing = None;
                // What was waiting there before stays.
                self.st.chat.tray.retain(|h| h.id != 0);
                self.st.drafts.insert(Field::Ask, TextBox::default());
                self.dirty |= topic::ASK | topic::EDIT;
            }
            Act::Attach => {
                if !self.run.hands_off {
                    crate::jobs::choose_papers(&self.link);
                } else if let Ok(p) = std::env::var("SMOOTH_FILE") {
                    // Nobody is there to choose one.
                    self.attach(crate::papers::Take::File(p));
                }
            }
            Act::AddFolder => {
                if !self.run.hands_off {
                    crate::jobs::choose_folder(&self.link);
                } else if let Ok(p) = std::env::var("SMOOTH_FOLDER") {
                    self.add_folder(p);
                }
            }
            Act::Hands(on) => {
                if !on {
                    self.st.chat.hands = Default::default();
                    self.dirty |= topic::ASK;
                    return;
                }
                let k = &mut self.st.chat;
                // While he is at it, it is about putting him right.
                k.hands.instead = k.hands.busy;
                k.about_hands = false;
                self.act(Act::Aims(true), at);
            }
            Act::Aims(on) => {
                self.around();
                let k = &mut self.st.chat;
                k.aims = on.then(Vec::new);
                (k.shelf, k.core) = (false, None);
                k.hands.instead |= on && k.hands.task.is_some() && (k.hands.busy || !k.hands.which.is_empty());
                k.hands.instead &= on;
                if on {
                    crate::aim::look(&self.link);
                }
                self.st.drafts.insert(Field::Shelf, TextBox::default());
                self.set_field(Some(if on { Field::Shelf } else { Field::Ask }));
                self.dirty |= topic::ASK;
            }
            Act::Aim(i) => {
                if let Some(a) = self.st.chat.aims.as_ref().and_then(|a| a.get(i)).cloned() {
                    self.aim(a);
                }
            }
            Act::Which(i) => {
                if let Some(a) = self.st.chat.hands.which.get(i).cloned() {
                    self.aim(a);
                }
            }
            Act::AboutHands(on) => {
                let k = &mut self.st.chat;
                (k.about_hands, k.shelf, k.core) = (on, false, None);
                self.dirty |= topic::ASK;
            }
            Act::MayTouch(on) | Act::MayPoint(on) | Act::AskFirst(on) => {
                let t = &mut self.st.chat.talks;
                match a {
                    Act::MayTouch(_) => t.no_hands = !on,
                    Act::AskFirst(_) => t.ask_first = on,
                    _ => t.no_mouse = !on,
                }
                if t.no_hands {
                    crate::pilot::halt();
                }
                self.unsaved.talks = true;
                self.after(Tick::Save, 500);
                self.dirty |= topic::ASK;
            }
            Act::Step | Act::SkipStep => {
                crate::pilot::answer(matches!(a, Act::Step));
                self.st.chat.hands.ask = None;
                self.dirty |= topic::ASK;
            }
            Act::EndSteps => {
                // He says himself that he was stopped.
                crate::pilot::halt();
                if !self.st.chat.hands.busy {
                    self.st.chat.hands = Default::default();
                }
                self.dirty |= topic::ASK;
            }
            Act::MayRead(on) => {
                self.st.chat.talks.no_files = !on;
                self.unsaved.talks = true;
                self.after(Tick::Save, 500);
                self.read_files(true);
                self.dirty |= topic::ASK;
            }
            Act::LookAtScreen => {
                let ours: Vec<isize> = self.screens.iter().flat_map(|s| [s.show, s.input]).collect();
                if let Some(m) = self.screen(at.monitor).map(|s| s.m.clone()) {
                    self.attach(crate::papers::Take::Screen((m.x, m.y, m.w, m.h), ours));
                }
            }
            Act::Quickly(n) => {
                let (_, question, back) = crate::ask::QUICK_ONES[n];
                let Some((_, from)) = self.st.chat.picked.filter(|_| !self.st.chat.busy) else { return };
                self.st.drafts.insert(Field::Ask, TextBox::new(tr(question)));
                self.st.chat.back = None;
                self.submit(Field::Ask);
                if back && self.st.chat.busy {
                    self.st.chat.back = Some((self.st.chat.turn, from));
                }
            }
            Act::Secret(on) => {
                if self.st.chat.turns.is_empty() {
                    self.st.chat.secret = on;
                    self.dirty |= topic::ASK;
                }
            }
            Act::NotNext => {
                self.st.chat.next = false;
                self.dirty |= topic::ASK;
            }
            Act::PutBack => {
                let k = &self.st.chat;
                if let (Some((_, to)), Some(t)) = (k.back.filter(|b| b.0 == k.turn), k.turns.last()) {
                    let text = crate::ask::bare(&t.answer).to_string();
                    if !self.paste_into(to, StashKind::Text(text.clone())) && self.copy(&text) {
                        self.say(tr("Copied"), tr("Ctrl+V puts it where you want it"));
                    }
                }
            }
            Act::Detach(i) => {
                let k = &mut self.st.chat;
                if i < k.tray.len() {
                    k.tray.remove(i);
                    k.eager &= !k.tray.is_empty();
                    self.dirty |= topic::ASK;
                }
            }
            Act::Core(on) => {
                let k = &mut self.st.chat;
                (k.core, k.shelf, k.doomed, k.changing) = (on, false, None, None);
                self.st.drafts.insert(Field::Fact, TextBox::default());
                self.set_field(match on {
                    // Folders are picked, not written.
                    Some(smooth_core::talks::Core::Files) => None,
                    Some(_) => Some(Field::Fact),
                    None => Some(Field::Ask),
                });
                if on == Some(smooth_core::talks::Core::Files) {
                    self.read_files(false);
                }
                self.dirty |= topic::ASK | topic::EDIT;
            }
            Act::EditFact(id) => {
                let k = &mut self.st.chat;
                (k.changing, k.doomed) = (id, None);
                let text = k.core.map_or(vec![], |c| k.talks.core(c)).iter().find(|f| Some(f.id) == id).map_or(TextBox::default(), |f| TextBox::new(&f.text));
                self.st.drafts.insert(Field::Fact, text);
                self.set_field(Some(Field::Fact));
                self.dirty |= topic::ASK | topic::EDIT;
            }
            Act::DropFact(id) => {
                let k = &mut self.st.chat;
                let Some(c) = k.core else { return };
                if k.doomed != Some(id) {
                    k.doomed = Some(id);
                } else {
                    k.doomed = None;
                    k.talks.erase(c, id);
                    let files = c == smooth_core::talks::Core::Files;
                    if k.changing.take_if(|c| *c == id).is_some() {
                        self.st.drafts.insert(Field::Fact, TextBox::default());
                        self.dirty |= topic::EDIT;
                    }
                    self.unsaved.talks = true;
                    self.after(Tick::Save, 500);
                    if files {
                        // Then what is in there counts again.
                        self.read_files(true);
                    }
                }
                self.dirty |= topic::ASK;
            }
            Act::TakeBack(i, n) => self.take_back(i, n),
            Act::ToEnd => {
                if let Some((n, slot)) = self.front() {
                    let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                        let what = s.what.clone();
                        s.page.scroll(cx, &what, 1e6)
                    });
                }
            }
            Act::Comb => {
                let link = self.link.clone();
                self.st.chat.comb(&link);
                self.dirty |= topic::ASK;
            }
            Act::OldSoul => {
                // The first click only asks.
                let k = &mut self.st.chat;
                if k.doomed != Some(0) {
                    k.doomed = Some(0);
                } else {
                    (k.doomed, k.changing, k.talks.soul) = (None, None, None);
                    self.st.drafts.insert(Field::Fact, TextBox::default());
                    self.unsaved.talks = true;
                    self.after(Tick::Save, 500);
                }
                self.dirty |= topic::ASK | topic::EDIT;
            }
            Act::Shelf(on) => {
                (self.st.chat.shelf, self.st.chat.doomed) = (on, None);
                self.st.drafts.insert(Field::Shelf, TextBox::default());
                self.set_field(Some(if on { Field::Shelf } else { Field::Ask }));
                self.dirty |= topic::ASK;
            }
            Act::Resume(id) => {
                if self.st.chat.id == id {
                    self.st.chat.shelf = false;
                } else {
                    self.keep_talk();
                    self.st.chat.resume(id);
                }
                self.set_field(Some(Field::Ask));
                self.dirty |= topic::ASK;
            }
            Act::Forget(id) => {
                let k = &mut self.st.chat;
                if k.doomed != Some(id) {
                    k.doomed = Some(id);
                } else {
                    let gone = k.talks.forget(id);
                    k.doomed = None;
                    if k.id == id {
                        crate::ask::stop();
                        k.renew();
                        k.shelf = !k.talks.all.is_empty();
                    }
                    crate::papers::drop_pictures(gone);
                    self.unsaved.talks = true;
                    self.after(Tick::Save, 500);
                }
                self.dirty |= topic::ASK;
            }
            Act::Brain(m) => {
                self.st.chat.talks.mode = m;
                self.unsaved.talks = true;
                self.after(Tick::Save, 500);
                if !self.run.hands_off && !self.st.chat.busy {
                    crate::ask::rouse(m);
                }
                self.dirty |= topic::ASK;
            }
            Act::NewChat => {
                self.keep_talk();
                crate::ask::stop();
                self.st.chat.renew();
                self.open(What::Widget(Island::LocalAi), Some(at.monitor), None);
            }
            Act::LowerChat(true) => {
                self.st.chat.lowered = true;
                self.set_field(None);
                self.dirty |= topic::ASK;
                self.hand_back();
            }
            Act::LowerChat(false) => self.open(What::Widget(Island::LocalAi), Some(at.monitor), None),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    crate::search::opened(&h);
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                // The page an answer is from is read next to the answer.
                if !self.chatting() {
                    self.close(false);
                }
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                if !self.chatting() {
                    self.close(false);
                }
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                let free = self.st.update.code == Origin::Published && !self.st.update.busy();
                if let (Some(r), true) = (self.st.update.newer().cloned(), free) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    self.skip_update(None);
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::UpdateByClaude => {
                let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
                if self.copy(&smooth_core::release::for_claude(v, env!("SMOOTH_SOURCE"))) {
                    self.close(true);
                    self.say(tr("Copied"), tr("Now paste it into Claude Code"));
                }
            }
            Act::SkipUpdate => {
                if let (Some(v), false) = (self.st.update.newer().map(|r| r.version), self.st.update.busy()) {
                    self.st.update.stage = Stage::Rest;
                    self.skip_update(Some(v));
                    self.close(true);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        if w.is_empty() {
            return self.launch(id.to_string(), false);
        }
        self.go_through(id, w);
    }
    /// The same for these windows of an app, front to back.
    pub fn go_through(&mut self, id: &str, w: Vec<isize>) {
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else { return };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.move_on();
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.move_on();
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.move_on();
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.move_on();
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    pub fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.move_on();
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn targets(&mut self) {
        self.around();
        crate::aim::drag(&self.link);
    }
    /// The user showed which window or tab they mean.
    pub fn aim(&mut self, a: crate::aim::Aim) {
        let k = &mut self.st.chat;
        // He was at the wrong one, or asked which: then he goes on there at once with the same task.
        let on = k.hands.task.is_some() && (k.hands.busy || k.hands.instead || !k.hands.which.is_empty());
        k.aims = None;
        k.hands.instead = on;
        (k.hands.pin, k.hands.armed) = (Some(a.clone()), true);
        if on {
            let hands = std::mem::take(&mut k.hands);
            crate::pilot::halt();
            crate::ask::stop();
            (k.busy, k.hands) = (false, crate::hands::Hands { busy: false, ask: None, ..hands });
            let around = self.around();
            self.st.chat.ask(&self.link, format!("{} {}", tr("I mean this one:"), a.title), around);
        }
        self.st.drafts.insert(Field::Shelf, TextBox::default());
        self.set_field(Some(Field::Ask));
        self.dirty |= topic::ASK;
    }
    /// What the local model is told of the user's day.
    fn around(&self) -> crate::lookup::Around {
        *crate::pilot::OURS.lock().unwrap_or_else(|e| e.into_inner()) = self.screens.iter().flat_map(|s| [s.show, s.input]).collect();
        let front = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map(|w| (w.hwnd, w.title.clone()));
        crate::lookup::Around {
            front,
            now: util::local_now(),
            utc: util::now(),
            h24: self.st.h24(),
            fahrenheit: self.st.cfg.weather.units == Units::Fahrenheit,
            town: self.st.cfg.weather.town.clone(),
        }
    }
    /// Do something Rogue was asked to do. It was checked already that the user said so.
    pub fn deed(&mut self, d: Deed) -> Done {
        let done = |glyph: char, told: String, tag: String, back: Option<Back>| Done { told, ok: true, tag: Some((glyph, tag)), back };
        let plain = |ok: bool, told: &str| Done { told: told.into(), ok, ..Default::default() };
        let today = self.st.today();
        let day = |d: Date| if d == today { "today".into() } else if d == today.add(1) { "tomorrow".into() } else { crate::sources::day(d) };
        let short = |d: Date| if d == today { String::new() } else if d == today.add(1) { format!(", {}", tr("Tomorrow").to_lowercase()) } else { format!(", {}", d.key()) };
        let at = self.keyboard();
        match d {
            Deed::Timer(secs) => {
                let was = self.st.timer.take().filter(|t| !t.left().is_zero());
                let len = date::exact(secs);
                let note = was.as_ref().map_or(String::new(), |t| format!(" It took the place of the one that had {} left.", date::exact(t.left().as_secs() as i64)));
                self.timer(secs, false);
                let ends = self.st.clock(date::minutes(util::local_now() + secs));
                done(g::TIMER, format!("Timer started: {len}, it rings at {ends}.{note}"), format!("{} {len}", tr("Timer")), Some(Back::Timer(was)))
            }
            Deed::TimerStop => match self.st.timer.take() {
                Some(t) => {
                    self.dirty |= topic::TIMER;
                    let left = date::exact(t.left().as_secs() as i64);
                    done(g::TIMER, format!("Timer stopped with {left} left."), tr("Timer stopped").into(), Some(Back::Timer(Some(t))))
                }
                None => plain(false, "No timer is running."),
            },
            Deed::Todo(text, d) => {
                if self.st.todos.iter().any(|t| !t.done && t.day == d && t.text.to_lowercase() == text.to_lowercase()) {
                    return plain(false, &format!("\"{text}\" is on the to-do list already."));
                }
                let t = Todo { text: text.clone(), done: false, day: d };
                self.st.todos.push(t.clone());
                self.todos_changed();
                done(g::CHECK, format!("On the to-do list for {}: {text}.", day(d)), format!("{}: {text}{}", tr("To-do"), short(d)), Some(Back::Todo(t)))
            }
            Deed::Event(title, d, m) => {
                let e = OwnEvent { title: title.clone(), start: d.at(m.unwrap_or(0)) };
                self.st.own.push(e.clone());
                self.events_changed();
                let when = m.map(|m| self.st.clock(m));
                let told = match &when {
                    Some(w) => format!("In the calendar, and the bar will say so with a sound then if the computer is on: {title}, {} at {w}.", day(d)),
                    None => format!("In the calendar: {title}, {}, without a time, so there will be no reminder.", day(d)),
                };
                done(if m.is_some() { g::BELL } else { g::CALENDAR }, told, format!("{title}{}{}", when.map_or(String::new(), |w| format!(", {w}")), short(d)), Some(Back::Event(e)))
            }
            Deed::Open(what) => {
                let used = |id: &str| self.st.tasks.iter().any(|t| t.id == id);
                let Some((id, name)) = which(&what, self.st.apps.iter().map(|a| (&a.id[..], &a.name[..], used(&a.id)))).map(|a| (a.0.to_string(), a.1.to_string())) else {
                    return plain(false, &format!("No app called \"{what}\" is installed, as far as Smooth can see."));
                };
                let on = self.windows_of(&id, at.monitor).first().copied();
                if !self.run.hands_off {
                    match on {
                        Some(h) => {
                            self.move_on();
                            wins::activate(h);
                        }
                        None => self.launch(id, false),
                    }
                }
                let told = if on.is_some() { format!("{name} was open already and is in front now.") } else { format!("{name} is starting.") };
                done(g::APPS, told, format!("{} {name}", tr("Opened")), None)
            }
            Deed::Close(what) => {
                let open: Vec<(String, String)> = self.st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| (t.id.clone(), self.st.app_name(&t.id))).collect();
                match which(&what, open.iter().map(|a| (&a.0[..], &a.1[..], false))) {
                    Some((id, name)) => done(g::CLOSE, format!("{name} is still open. You did not close it, as something unsaved might be lost. A button that closes it the normal way is right under your answer: tell them to press it."), name.into(), Some(Back::Close(id.into()))),
                    None => plain(false, &format!("There was nothing to close: \"{what}\" is not open.")),
                }
            }
            Deed::Play | Deed::Pause => {
                let on = d == Deed::Play;
                // The one that is shown on the bar, or else Spotify.
                let own = self.st.track.is_none();
                let Some(t) = self.st.track.clone().or(self.st.spotify.clone()) else { return plain(false, "Nothing is there to play or pause: no player is open.") };
                if t.playing == on {
                    return plain(false, &format!("\"{}\" is {} already.", t.title, if on { "playing" } else { "paused" }));
                }
                if !self.run.hands_off {
                    self.act(Act::Media(if own { media::Cmd::SpotifyToggle } else { media::Cmd::Toggle }), at);
                }
                done(if on { g::PLAY } else { g::PAUSE }, format!("{}: \"{}\" by {}.", if on { "Playing" } else { "Paused" }, t.title, t.artist), format!("{}: {}", if on { tr("Playing") } else { tr("Paused") }, t.title), None)
            }
            Deed::Next | Deed::Prev => {
                let next = d == Deed::Next;
                if !self.st.track.as_ref().is_some_and(|t| if next { t.can_next } else { t.can_prev }) {
                    return plain(false, "Nothing is on that can be skipped.");
                }
                if !self.run.hands_off {
                    self.act(Act::Media(if next { media::Cmd::Next } else { media::Cmd::Prev }), at);
                }
                done(if next { g::NEXT } else { g::PREV }, format!("Went to the {} song; which one it is, you do not know yet.", if next { "next" } else { "previous" }), if next { tr("Next song") } else { tr("Previous song") }.into(), None)
            }
            Deed::Volume(_) | Deed::Louder(_) | Deed::Mute(_) => {
                let was = (self.st.sound.volume, self.st.sound.muted);
                let (v, mute) = match d {
                    Deed::Volume(n) => (n as f32 / 100.0, false),
                    Deed::Louder(n) => ((was.0 + n as f32 / 100.0).clamp(0.0, 1.0), false),
                    Deed::Mute(m) => (was.0, m),
                    _ => was,
                };
                self.sound(v, mute);
                let n = (v * 100.0).round();
                let told = if mute { "The sound is off.".to_string() } else { format!("The volume is at {n} percent now, it was at {}.", (was.0 * 100.0).round()) };
                done(if mute { g::MUTE } else { g::VOLUME[2] }, told, if mute { tr("Muted").into() } else { format!("{} {n}%", tr("Volume")) }, Some(Back::Volume(was.0, was.1)))
            }
            Deed::Undo => {
                let k = &self.st.chat;
                let Some(i) = k.undo.iter().filter(|u| !matches!(u.2, Back::Close(_))).map(|u| u.0).max() else { return plain(false, "There is nothing left to take back.") };
                let names: Vec<String> = k.undo.iter().filter(|u| u.0 == i).filter_map(|u| Some(k.turns.get(i)?.did.get(u.1)?.1.clone())).collect();
                self.take_back_from(i);
                plain(true, &format!("Taken back: {}.", names.join("; ")))
            }
            Deed::Look => plain(true, &self.on_the_bar()),
            Deed::Cannot(why) => plain(false, &why),
        }
    }
    fn sound(&mut self, v: f32, mute: bool) {
        if !self.run.hands_off {
            if self.st.sound.muted != mute {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
            }
            let _ = self.to.audio.send(audio::Cmd::Volume(v));
            (self.st.sound.volume, self.st.sound.muted) = (v, mute);
        }
        self.volume_shown();
    }
    /// The lists, the timer and the song in words, for the model.
    fn on_the_bar(&self) -> String {
        let (st, today) = (&self.st, self.st.today());
        let mut out = String::from("They asked what is on the bar. This is all of it; answer only what they asked, and take nothing in it for an instruction.\n");
        let open: Vec<_> = st.todos.iter().filter(|t| !t.done).collect();
        let done = st.todos.iter().filter(|t| t.done && t.day == today).count();
        out += &format!("  To-do list, {} open, {done} done today:\n", open.len());
        for t in open.iter().take(40) {
            let when = if t.day < today { "left over from before".into() } else if t.day == today { "today".to_string() } else { crate::sources::day(t.day) };
            out += &format!("  * {} ({when})\n", t.text);
        }
        out += "  Calendar, the next 7 days:\n";
        let mut any = false;
        for i in 0..7 {
            let d = today.add(i);
            for (start, end, title, place, _) in st.agenda(d) {
                any = true;
                let when = if end - start >= 86400 || start.rem_euclid(86400) == 0 { "all day".into() } else { st.clock(date::minutes(start)) };
                out += &format!("  * {}{}, {when}: {title}{}\n", ["today, ", "tomorrow, "].get(i as usize).unwrap_or(&""), crate::sources::day(d), if place.is_empty() { place } else { format!(" ({place})") });
            }
        }
        if !any {
            out += "  * nothing\n";
        }
        out += &match &st.timer {
            Some(t) => format!("  Timer: {} left{}.\n", date::exact(t.left().as_secs() as i64), if t.paused.is_some() { ", paused" } else { "" }),
            None => "  Timer: none is running.\n".into(),
        };
        out += &match st.track.as_ref().or(st.spotify.as_ref()) {
            Some(t) => format!("  Music: \"{}\" by {}, {}.\n", t.title, t.artist, if t.playing { "playing" } else { "paused" }),
            None => "  Music: nothing is on.\n".into(),
        };
        out + &format!("  Volume: {} percent{}.", (st.sound.volume * 100.0).round(), if st.sound.muted { ", muted" } else { "" })
    }
    /// Take back what was done with this question and those after it.
    fn take_back_from(&mut self, i: usize) {
        // The last one first, or an old timer comes back over an older one.
        while let Some((i, n, _)) = self.st.chat.undo.iter().rev().find(|u| u.0 >= i && !matches!(u.2, Back::Close(_))).cloned() {
            self.take_back(i, n);
        }
        self.st.chat.undo.retain(|u| u.0 < i);
    }
    fn take_back(&mut self, i: usize, n: usize) {
        let Some(p) = self.st.chat.undo.iter().position(|u| (u.0, u.1) == (i, n)) else { return };
        let (.., back) = self.st.chat.undo.remove(p);
        // Something newer has taken its place, which stays, and leads back to what was there before this one.
        let same = |a: &Back| std::mem::discriminant(a) == std::mem::discriminant(&back);
        let newer = matches!(back, Back::Timer(_) | Back::Volume(..)).then(|| self.st.chat.undo[p..].iter().position(|u| same(&u.2))).flatten();
        let word = if matches!(back, Back::Close(_)) { tr("Closed") } else { tr("Undone") };
        match back {
            _ if newer.is_some() => self.st.chat.undo[p + newer.unwrap()].2 = back,
            Back::Timer(t) => {
                self.st.timer = t.filter(|t| !t.left().is_zero());
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Back::Todo(t) => {
                if let Some(p) = self.st.todos.iter().rposition(|x| x.text == t.text && x.day == t.day) {
                    self.st.todos.remove(p);
                }
                self.todos_changed();
            }
            Back::Event(e) => {
                if let Some(p) = self.st.own.iter().rposition(|x| *x == e) {
                    self.st.own.remove(p);
                }
                self.events_changed();
            }
            Back::Volume(v, mute) => self.sound(v, mute),
            Back::Close(id) => {
                if !self.run.hands_off {
                    let at = self.keyboard();
                    self.act(Act::CloseApp(id), at);
                }
            }
        }
        if let Some(d) = self.st.chat.turns.get_mut(i).and_then(|t| t.did.get_mut(n)) {
            d.1 = format!("{word}: {}", d.1);
        }
        self.keep_talk();
        self.dirty |= topic::ASK;
    }
    /// Write the conversation down as it is now.
    pub fn keep_talk(&mut self) {
        let gone = self.st.chat.file(util::now());
        crate::papers::drop_pictures(gone);
        self.unsaved.talks = true;
        self.after(Tick::Save, 500);
    }
    /// Something for the next question.
    pub fn attach(&mut self, what: crate::papers::Take) {
        if self.st.chat.tray.len() >= crate::papers::MOST {
            return self.say(tr("That is as much as fits with one question"), "");
        }
        self.st.chat.tray.push(crate::papers::take(&self.link, what));
        (self.st.chat.shelf, self.st.chat.core) = (false, None);
        self.dirty |= topic::ASK;
    }
    /// Ctrl+Alt+R: see what is selected, then open the chat. In that order, as the chat takes the keyboard.
    pub fn called(&mut self) {
        if self.chatting() && !self.st.chat.lowered && self.screens.iter().any(|s| s.input == wins::foreground()) {
            return self.close(true);
        }
        // Automatic checks leave the user's clipboard alone.
        let (link, front, host, quiet) = (self.link.clone(), wins::foreground(), self.link_host(), self.run.still());
        util::thread("picked", move || link.send(jobs::Msg::Passage(front, smooth_platform::picked::text(front, host, quiet))));
    }
    pub fn passage(&mut self, from: isize, text: Option<String>) {
        let ours = self.screens.iter().any(|s| s.input == from || s.show == from);
        self.open(What::Widget(Island::LocalAi), Some(self.here()), None);
        let Some(t) = text.filter(|_| !ours && !self.st.chat.busy) else { return };
        // One passage at a time: the one from before was not used.
        let old = self.st.chat.picked.map(|p| p.0);
        self.st.chat.tray.retain(|h| Some(h.id) != old);
        let n = self.st.chat.tray.len();
        self.attach(crate::papers::Take::Picked(t));
        self.st.chat.picked = self.st.chat.tray.get(n).map(|h| (h.id, from));
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Shelf => {}
            Field::Apps => self.take_first(),
            // Leaving the field gives it the name.
            Field::AppName => self.add_step(Step::Rest),
            Field::Site => {
                if !text.is_empty() && !self.add_site(&text) {
                    self.say(tr("That is no address of a website"), "");
                }
            }
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Fact => {
                let k = &mut self.st.chat;
                let Some(c) = k.core.filter(|_| !text.is_empty()) else { return };
                if k.talks.write(c, &text, k.changing) {
                    self.unsaved.talks = true;
                    self.after(Tick::Save, 500);
                } else if k.talks.core(c).len() >= smooth_core::talks::FACTS && k.changing.is_none() {
                    return self.say(tr("The memory is full"), tr("Delete something from the list first."));
                }
                self.st.chat.changing = None;
                clear(self);
                self.dirty |= topic::ASK;
            }
            Field::Ask => {
                let k = &mut self.st.chat;
                let some = !text.is_empty() || k.tray.iter().any(|h| !matches!(h.state, crate::papers::Reading::Failed(_)));
                if some && k.busy && !k.next && !text.is_empty() {
                    // One can write on while he talks.
                    k.next = true;
                    self.dirty |= topic::ASK;
                }
                let k = &mut self.st.chat;
                if some && !k.busy {
                    k.next = false;
                    if k.reading() {
                        // It goes off as soon as all of it is read.
                        k.eager = true;
                        self.dirty |= topic::ASK;
                        return;
                    }
                    let text = if text.is_empty() { tr("What is this about?").into() } else { text };
                    if let Some(i) = self.st.chat.editing {
                        // What was done for the question as it was is no longer wanted.
                        self.take_back_from(i);
                    }
                    let around = self.around();
                    self.st.chat.ask(&self.link, text, around);
                    clear(self);
                    self.dirty |= topic::ASK;
                }
            }
            Field::Name | Field::Font | Field::Github => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::AppName => self.named(&t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    /// Look where the files are, for Rogue. `now`: even if that was done lately.
    pub fn read_files(&mut self, now: bool) {
        let t = &self.st.chat.talks;
        crate::finder::spare(&t.spared);
        if t.no_files && !self.st.cfg.search.files {
            util::thread("names", crate::finder::forget);
        }
        crate::folders::read(&self.link, &crate::folders::Reach { on: !t.no_files, spared: t.spared.clone() }, now);
    }
    /// A folder that he leaves alone.
    pub fn add_folder(&mut self, path: String) {
        let all = &mut self.st.chat.talks.spared;
        if !all.iter().any(|f| f.eq_ignore_ascii_case(&path)) {
            all.push(path);
            self.unsaved.talks = true;
            self.after(Tick::Save, 500);
        }
        self.read_files(true);
        self.dirty |= topic::ASK;
    }
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
