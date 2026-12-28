//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    /// The song Spotify has, its volume and its words.
    Spotify,
    /// The installed apps, to put them on the bar.
    Add,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
    /// A page of the tutorial.
    Tour(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// One that the user added to the list.
    Added(String),
    /// One that keeps its place next to the tray icons.
    Kept(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    Stash(u64),
    /// Which model the chat is with.
    Brain,
    /// What Rogue may do with the screen.
    Screen,
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// A question for the model on this computer.
    Ask,
    /// Something it should know about the user.
    Fact,
    /// The search in earlier chats.
    Shelf,
    /// On the page for adding apps: the search, the address of a website, and what to call something new.
    Apps,
    Site,
    AppName,
}

/// Where the user is on the page for adding apps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Add {
    pub view: smooth_core::catalog::View,
    pub step: Step,
    /// They go next to the tray icons, instead of to the other apps.
    pub tray: bool,
    /// Something is being dragged over it.
    pub over: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Rest,
    /// Writing the address of a website.
    Site,
    /// Naming what was added.
    Name(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    SpotifySeek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    /// On the bar or off it, wherever it has its place there.
    OnBar(String, bool),
    /// Next to the tray icons for good, whether it runs or not.
    Keep(String, bool),
    AddView(smooth_core::catalog::View),
    /// The page for adding apps puts them next to the tray icons from here on, or not.
    AddBeside(bool),
    /// Look for something that is not in the list: a folder, or else a program.
    AddPlace(bool),
    AddSite,
    AddRest,
    Rename(String),
    /// Out of the list of apps; only for those the user added.
    ForgetApp(String),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    /// Move it to the screen this was clicked on.
    BringWindow(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// Show or hide the words of the song.
    SpotifyLyrics,
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    /// Let the local model say no more.
    StopAnswer,
    /// Copy the answer with this number; the chat stays open.
    CopyAnswer(usize),
    /// Copy a piece of code out of an answer.
    CopyPart(String),
    /// Another answer to the last question.
    AskAgain,
    /// Write a question anew, or leave it as it was.
    EditTurn(usize),
    EditNone,
    /// Choose files for the next question, and take one of them away again.
    Attach,
    /// Take a picture of the screen for the next question. Only ever by a press of the user.
    LookAtScreen,
    /// One of `ask::QUICK_ONES` about the selected text.
    Quickly(usize),
    /// Put the last answer where that text was.
    PutBack,
    /// Keep and remember nothing of this chat, or do.
    Secret(bool),
    /// Do not send what is in the field by itself.
    NotNext,
    Detach(usize),
    /// The earlier conversations: the list of them, one of them, and away with one.
    Shelf(bool),
    /// The soul and the memory: the list of either, one to change, and away with one; or all of the soul as it was.
    Core(Option<smooth_core::talks::Core>),
    OldSoul,
    /// Pick a folder that Rogue may search.
    AddFolder,
    /// Take the window that was in front last, for him to fill in; or leave it alone.
    Hands(bool),
    /// The list of windows and tabs, and one of it: the how manyth, or of those he asks about.
    Aims(bool),
    Aim(usize),
    Which(usize),
    /// The page about that.
    AboutHands(bool),
    /// Whether he may use mouse and keyboard, and whether that is with the mouse.
    MayTouch(bool),
    MayPoint(bool),
    AskFirst(bool),
    /// Do the step that is shown, leave it out, or stop all of it.
    Step,
    SkipStep,
    EndSteps,
    /// Whether Rogue may look at the files on this computer.
    MayRead(bool),
    /// Search the earlier conversations for facts about the user, or stop that.
    Comb,
    /// Down to the end of the conversation.
    ToEnd,
    /// Take back what Rogue did with a question, or do what he only offered: which question, and which of its deeds.
    TakeBack(usize, usize),
    EditFact(Option<i64>),
    DropFact(i64),
    Resume(i64),
    Forget(i64),
    /// Who answers from now on.
    Brain(smooth_core::talks::Mode),
    /// Put this conversation away and begin another.
    NewChat,
    /// Make the chat a strip above the bar, or a window again.
    LowerChat(bool),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    /// Copy what Claude has to do to bring the new version into code that was changed.
    UpdateByClaude,
    /// Not this version, only the next one.
    SkipUpdate,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
    /// When a file was last changed, on the clock of the user; 0 for everything else.
    pub time: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
    /// The user does not want the one above.
    pub skipped: bool,
    pub code: Origin,
}
/// What this copy was built from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Origin {
    /// Code as it was published, so a finished program can take its place.
    Published,
    /// Code that somebody has changed. An update would throw that out.
    Changed,
    /// Built here, but nobody can tell from what.
    #[default]
    Unknown,
}
impl Origin {
    pub fn own() -> Origin {
        match env!("SMOOTH_BUILT") {
            "release" | "clean" => Origin::Published,
            "own" => Origin::Changed,
            _ => Origin::Unknown,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    /// The same, unless it was skipped: then only the settings still have it.
    pub fn offered(&self) -> Option<&Release> {
        self.newer().filter(|_| !self.skipped)
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    /// Spotify is playing, whatever else is.
    Spotify,
    Media,
    Next(usize),
    Idle,
}

/// The cover of an album, the same ready to be drawn, and its colour.
pub type Cover = (Arc<Pixels>, Rc<Bitmap>, Option<Color>);

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    /// Another program has the keys for Rogue.
    pub taken: bool,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<Cover>,
    /// What Spotify has, playing or not, even while another player is the current one.
    pub spotify: Option<os::media::Track>,
    pub spotify_cover: Option<Cover>,
    pub spotify_lyrics_open: bool,
    /// The words of that song.
    pub lyrics: os::lyrics::LyricsState,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    /// The Corsair headset's charge in percent; None when it is off or does not answer.
    pub headset: Option<u8>,
    /// Whether the headset has been asked at least once.
    pub headset_read: bool,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,
    /// The programs behind the icons that Windows remembers, by the key they are pinned with.
    pub tray_seen: Vec<(String, String)>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    /// The conversation with the local model.
    pub chat: crate::ask::Chat,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// The first of them in sight.
    pub first: usize,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub add: Add,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    /// Those of them that run as administrator: Windows does not let us move them.
    pub locked: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            taken: false,
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            spotify: None,
            spotify_cover: None,
            spotify_lyrics_open: false,
            lyrics: Default::default(),
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            headset: None,
            headset_read: false,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            tray_seen: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            chat: Default::default(),
            github: vec![],
            update: Update { code: Origin::own(), ..Default::default() },
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            first: 0,
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            add: Add::default(),
            wifi_ask: None,
            switch: vec![],
            locked: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// The app or program a tray icon belongs to, as a key for its real picture. Parts of Windows have none: they all
    /// belong to Explorer or the like, and their own icon says more.
    pub fn behind(&self, i: &os::tray::Icon) -> Option<String> {
        if let Some(k) = crate::here::of_tray(&i.pin_key) {
            return Some(k.id.into());
        }
        self.app_of_program(&i.exe)
    }
    /// The app a program belongs to, or else its path; nothing for parts of Windows.
    pub fn app_of_program(&self, path: &str) -> Option<String> {
        let exe = path.to_lowercase();
        let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase() + "\\";
        if exe.is_empty() || exe.starts_with(&windows) {
            return None;
        }
        let inside = |place: &str| !place.is_empty() && exe.strip_prefix(&place.to_lowercase()).is_some_and(|r| r.starts_with('\\'));
        let app = self.apps.iter().find(|a| a.target.to_lowercase() == exe).or_else(|| self.apps.iter().find(|a| a.id.contains('!') && inside(&a.place)));
        if let Some(a) = app {
            return Some(a.id.clone());
        }
        // Those that update themselves run from another folder than the one they are started from.
        let apps: Vec<(&str, &str)> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        Some(smooth_core::tasks::match_app("", path, &apps).map_or(path.into(), |n| self.apps[n].id.clone()))
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.spotify.as_ref().is_some_and(|t| t.playing) {
            Pill::Spotify
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// The volume of Spotify, while it has one.
    pub fn spotify_sound(&self) -> Option<&os::audio::Session> {
        self.sound.sessions.iter().find(|s| os::media::is_spotify(&os::util::file_stem(&s.exe)))
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn spotify_has_the_pill_only_while_it_plays() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let track = |app: &str, playing| os::media::Track {
            app: app.into(),
            title: "x".into(),
            artist: String::new(),
            cover: None,
            playing,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 2,
        };
        st.track = Some(track("MSEdge", true));
        st.spotify = Some(track("Spotify.exe", true));
        assert_eq!(st.pill(), Pill::Spotify);
        st.volume_until = Some(Instant::now() + Duration::from_secs(60));
        assert_eq!(st.pill(), Pill::Volume);
        st.volume_until = None;
        st.spotify = Some(track("Spotify.exe", false));
        assert_eq!(st.pill(), Pill::Media);
        (st.track, st.spotify) = (None, None);
        assert_eq!(st.pill(), Pill::Idle);
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}
