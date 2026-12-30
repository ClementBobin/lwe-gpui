//! The root view and the state shared by every screen.

use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui::{
    ScrollHandle, UniformListScrollHandle, WindowId,
    AnyElement, ClickEvent, Context, Div, FocusHandle, IntoElement, Render, SharedString, Window, WindowAppearance, deferred, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgb,
};

use crate::{
    types::latest_to_stop,
    backend::Backend,
    config, library,
    system::{
        autostart, displays, meta,
        scan::{Scan, ScanItem},
        steam, steam_browse,
        tray::{Tray, TrayState},
        workshop::{self, Query as WorkshopQuery},
    },
    theme,
    ui::motion,
    transitions::{self, PlaylistLayer, TransitionState},
    types::{
        hidden,
        properties::{self, Properties},
        startup::{LastApplied, Pick, StartupMode, parse_pick},
        needs_test, switch_due, Command, LayoutMode, Compat, CompatRecord, DISCOVER_LIMIT, DISCOVER_SECTIONS, Display, DisplayGroup, Filters,
        LibrarySort, PAGE_SIZE, Page, Playlist, PlaylistDraft, parse_interval, Running, SectionState, Settings, TREND_DAYS, ThemeMode,
        Wallpaper, WallpaperMeta, WallpaperOverride, WorkshopMode, WorkshopSort, WorkshopState, find_section,
    },
};

pub struct Shell {
    pub(crate) library: Vec<Wallpaper>,
    /// False when the library is made of placeholders.
    pub(crate) real: bool,
    pub(crate) page: Page,
    /// Filters of the Installed screen (the Workshop keeps its own in `workshop.filters`).
    pub(crate) filters: Filters,
    pub(crate) selected: Option<usize>,
    /// Search text, sort order and sort direction of the Installed screen.
    pub(crate) library_query: String,
    /// The part of `library_query` that has been applied: it follows the typed text after a short pause.
    pub(crate) library_applied: String,
    /// Counts keystrokes in the search boxes, so only the last one of a burst runs the search.
    pub(crate) search_epoch: u64,
    /// The wallpapers whose Uninstall button was pressed once and now waits for a second press.
    pub(crate) uninstall_armed: Option<Vec<String>>,
    /// The subscribe or unsubscribe request waiting for Steam's answers.
    pub(crate) steam_job: Option<SteamJob>,
    /// Subscribe and unsubscribe helpers still running, including those waiting for a download.
    steam_helpers: usize,
    /// What the last Steam action did.
    pub(crate) steam_note: String,
    /// Unsubscribed wallpapers whose files Steam may not have removed yet; left out of the library.
    pub(crate) unsubscribed: BTreeSet<String>,
    pub(crate) library_sort: LibrarySort,
    pub(crate) sort_desc: bool,
    /// The menu that floats over the page (filters, sort, or an Apply monitor list).
    pub(crate) popup: Option<Popup>,
    /// Horizontal scroll position of each playlist's wallpaper row, by playlist position.
    /// True while a background thread reads the size and resolution of every wallpaper.
    pub(crate) meta_loading: bool,
    /// Whether the renderer log window is open.
    pub(crate) show_logs: bool,
    /// Which wallpaper (library position) each monitor shows, by monitor name.
    pub(crate) screens: Vec<(String, usize)>,
    /// Settings that replace the global ones for one wallpaper, by wallpaper key.
    pub(crate) overrides: HashMap<String, WallpaperOverride>,
    /// Compatibility of each tested wallpaper, by wallpaper key.
    pub(crate) compat: HashMap<String, CompatRecord>,
    /// Size and resolution of the wallpapers selected so far, by wallpaper key.
    pub(crate) meta: HashMap<String, WallpaperMeta>,
    /// The open dropdown of the details panel, and whether its Settings block is expanded.
    pub(crate) menu: Option<DetailsMenu>,
    pub(crate) details_tab: DetailsTab,
    /// The tab and the page shown before, so the selection marker can slide from there.
    pub(crate) tab_from: DetailsTab,
    pub(crate) page_from: Page,
    /// When the current page was opened: its cards animate in for a moment after that.
    pub(crate) entered: Instant,
    /// The message floating over the page, and which one it is (so only its own timer ends it).
    pub(crate) toast: Option<SharedString>,
    toast_epoch: u64,
    last_status: SharedString,
    /// The desktop asked for less motion when the app started.
    system_reduced_motion: bool,
    /// The theme files found, and why the chosen one could not be used.
    pub(crate) theme_names: Vec<String>,
    pub(crate) theme_error: Option<String>,
    /// Adjustable properties of the wallpapers selected so far, by wallpaper key.
    pub(crate) properties: HashMap<String, Properties>,
    /// The "scan all wallpapers" run in progress, and why the last one stopped early.
    pub(crate) scan: Option<Arc<Scan>>,
    pub(crate) scan_note: String,
    /// Wallpaper on the target monitor, and that monitor. Kept in sync by `refresh_active`.
    pub(crate) active: Option<usize>,
    pub(crate) active_display: Option<usize>,
    pub(crate) settings: Settings,
    /// Never empty. Placeholder when `displays_real` is false.
    pub(crate) displays: Vec<Display>,
    pub(crate) displays_real: bool,
    /// Monitor that Apply targets.
    pub(crate) target: usize,
    pub(crate) playlists: Vec<Playlist>,
    pub(crate) draft: Option<PlaylistDraft>,
    pub(crate) running: Option<Running>,
    /// Overrides and transition of the running playlist.
    pub(crate) layer: Option<PlaylistLayer>,
    /// Handed to the next `assign`: a playlist's change keeps its layer, any other drops it.
    next_layer: Option<PlaylistLayer>,
    pub(crate) transitions: TransitionState,
    /// Set while the playlist changes a paused wallpaper, which stays paused.
    keep_paused: bool,
    /// Set during a rotation: monitors keep their place in `screens`, which is in the order
    /// the user started them.
    keep_order: bool,
    last_tick: Instant,
    /// Length of video wallpapers in seconds, by key (`None`: unknown).
    video_seconds: HashMap<String, Option<f64>>,
    /// Wallpapers played before the current one in this playlist run, for Previous.
    pub(crate) history: Vec<usize>,
    /// Keys of the hidden wallpapers (`hidden.json`).
    pub(crate) hidden: BTreeSet<String>,
    /// Installed page: showing the hidden wallpapers instead of the others.
    pub(crate) view_hidden: bool,
    /// Installed page: clicking a card ticks it, for hiding or showing many at once.
    pub(crate) multi_select: bool,
    pub(crate) checked: BTreeSet<String>,
    /// Keys of the last applied wallpapers, newest first (`recent.json`).
    pub(crate) recent: Vec<String>,
    /// Applied last by the user (`last.json`), for "start with the last one".
    pub(crate) last: LastApplied,
    /// Monitors that currently show one wallpaper stretched across them.
    pub(crate) spans: Vec<Vec<String>>,
    /// Displays page: the monitors picked for a new group.
    pub(crate) group_draft: Vec<String>,
    /// Renderers are frozen (tray: Pause). Any new apply or Stop ends it.
    pub(crate) paused: bool,
    /// `None` when the desktop has no system tray.
    pub(crate) tray: Option<Tray>,
    pub(crate) workshop: WorkshopState,
    /// Scroll position of the Workshop page (the previews in view are what get drawn).
    pub(crate) workshop_scroll: ScrollHandle,
    pub(crate) settings_scroll: ScrollHandle,
    pub(crate) details_scroll: ScrollHandle,
    /// Holds the focus when nothing else does, so the window keys always work.
    pub(crate) root_focus: FocusHandle,
    /// The open menu or log window.
    pub(crate) popup_focus: FocusHandle,
    /// Whether the panel of filter chips is showing under the toolbar.
    pub(crate) filters_open: bool,
    pub(crate) details_focus: FocusHandle,
    /// The wallpaper grid is one Tab stop; the arrows move `grid_cursor` inside it.
    pub(crate) grid_focus: FocusHandle,
    pub(crate) grid_cursor: usize,
    pub(crate) grid_scroll: UniformListScrollHandle,
    pub(crate) pick_focus: FocusHandle,
    pub(crate) pick_cursor: usize,
    pub(crate) pick_scroll: UniformListScrollHandle,
    /// The window the focus was set up in (a new one opens from the tray).
    pub(crate) focus_window: Option<WindowId>,
    /// What had the focus before a menu or the log window opened.
    focus_before_popup: Option<Option<FocusHandle>>,
    /// Focus of the playlist name field and of the Workshop search field.
    pub(crate) name_focus: FocusHandle,
    pub(crate) interval_focus: FocusHandle,
    pub(crate) search_focus: FocusHandle,
    /// Settings page: the window size being typed (saved with the check button), its box, and
    /// which of the collapsible rows are open.
    pub(crate) window_size_draft: String,
    pub(crate) window_size_focus: FocusHandle,
    /// Settings page: the assets folder being typed, and its box.
    pub(crate) assets_draft: String,
    pub(crate) assets_focus: FocusHandle,
    /// The text or path property being typed, and its box.
    pub(crate) property_focus: FocusHandle,
    pub(crate) property_draft: String,
    /// Set once the window has been asked to tell us when the desktop theme changes.
    pub(crate) appearance_watched: bool,
    /// Displays page: the playlist chosen to apply instead of the selected wallpaper.
    pub(crate) displays_playlist: Option<usize>,
    /// Playlists page: the playlist whose Delete button waits for a second press.
    pub(crate) delete_armed: Option<usize>,
    /// Playlists page: the scroll position of each playlist's row of wallpapers.
    pub(crate) playlist_scrolls: RefCell<Vec<ScrollHandle>>,
    /// Settings page: the section shown, and the search typed above it.
    pub(crate) settings_section: usize,
    pub(crate) settings_query: String,
    pub(crate) settings_focus: FocusHandle,
    pub(crate) backend: Backend,
    pub(crate) status: SharedString,
}

/// Progress of a subscribe or unsubscribe request.
pub struct SteamJob {
    pub action: steam::Action,
    pub done: usize,
    pub total: usize,
}

/// The tabs of the details panel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DetailsTab {
    Info,
    Settings,
    Properties,
}

impl DetailsTab {
    pub const ALL: [DetailsTab; 3] = [DetailsTab::Info, DetailsTab::Settings, DetailsTab::Properties];
}

/// A dropdown that opens inside the details panel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DetailsMenu {
    Compat,
    Scaling,
    /// The list or editor of the property at this position.
    Property(usize),
}

/// What an Apply button applies.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ApplyTarget {
    /// A wallpaper, by library position.
    Wallpaper(usize),
    /// A playlist, by position in the list.
    Playlist(usize),
}

/// Where an Apply goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screens {
    /// The monitor that is the current target (what the main button does).
    Current,
    One(usize),
    All,
    /// One wallpaper stretched across every monitor.
    Stretched,
    /// One wallpaper stretched across a saved display group, by position.
    Group(usize),
}

/// The one menu that can float over the page at a time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    Sort,
    /// A drop-down of the Settings page.
    Setting(SettingMenu),
    /// A drop-down of the playlist editor.
    Editor(EditorMenu),
    /// Displays page: the scaling list of one monitor.
    MonitorScaling(usize),
    /// Displays page: what "Apply to displays" applies.
    ApplyItem,
}

/// The drop-downs of the playlist editor.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EditorMenu {
    Unit,
    Order,
    Transition,
    /// The five choices under "Overrides".
    Scaling,
    Reactive,
    Mouse,
    Parallax,
    Particles,
}

/// The drop-downs of the Settings page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingMenu {
    Fps,
    Scaling,
    Theme,
    Startup,
    Grid,
}

/// Which way to move in a rotating playlist.
#[derive(Clone, Copy)]
pub enum Step {
    Next,
    Previous,
}

/// A cheap pseudo-random number below `n` (`n` > 0), good enough to shuffle wallpapers.
fn random_below(n: usize) -> usize {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    nanos as usize % n
}

/// How many wallpapers the tray's recent list keeps.
const MAX_RECENT: usize = 8;

/// Puts `key` at the front of the recent list, without duplicates.
fn remember(recent: &mut Vec<String>, key: String) {
    recent.retain(|old| *old != key);
    recent.insert(0, key);
    recent.truncate(MAX_RECENT);
}

/// Picks a random item, avoiding the one that is playing when possible.
fn pick_other(items: &[usize], current: Option<usize>) -> usize {
    let pick = random_below(items.len());
    if Some(items[pick]) == current { items[(pick + 1) % items.len()] } else { items[pick] }
}

impl Shell {
    pub fn new(cx: &mut Context<Self>, tray: Option<Tray>) -> Self {
        let (library, real) = library::load();
        let (displays, displays_real) = displays::detect();
        let mut shell = Self {
            library,
            real,
            page: Page::Installed,
            filters: Filters::default(),
            selected: None,
            library_query: String::new(),
            library_applied: String::new(),
            search_epoch: 0,
            uninstall_armed: None,
            steam_job: None,
            steam_helpers: 0,
            steam_note: String::new(),
            unsubscribed: BTreeSet::new(),
            library_sort: LibrarySort::Name,
            sort_desc: false,
            popup: None,
            meta_loading: false,
            show_logs: false,
            screens: Vec::new(),
            overrides: config::load("overrides.json"),
            compat: config::load("compatibility.json"),
            meta: HashMap::new(),
            menu: None,
            details_tab: DetailsTab::Info,
            tab_from: DetailsTab::Info,
            page_from: Page::Installed,
            entered: Instant::now(),
            toast: None,
            toast_epoch: 0,
            last_status: "No active wallpaper".into(),
            system_reduced_motion: crate::system::motion::prefers_reduced(),
            properties: HashMap::new(),
            scan: None,
            scan_note: String::new(),
            active: None,
            active_display: None,
            settings: Settings::load(),
            displays,
            displays_real,
            target: 0,
            playlists: config::load("playlists.json"),
            draft: None,
            running: None,
            layer: None,
            next_layer: None,
            transitions: TransitionState::default(),
            keep_paused: false,
            keep_order: false,
            last_tick: Instant::now(),
            video_seconds: HashMap::new(),
            history: Vec::new(),
            hidden: config::load("hidden.json"),
            view_hidden: false,
            multi_select: false,
            checked: BTreeSet::new(),
            recent: config::load("recent.json"),
            last: config::load("last.json"),
            paused: false,
            spans: Vec::new(),
            group_draft: Vec::new(),
            tray,
            workshop: WorkshopState::default(),
            workshop_scroll: ScrollHandle::new(),
            settings_scroll: ScrollHandle::new(),
            details_scroll: ScrollHandle::new(),
            root_focus: cx.focus_handle(),
            popup_focus: cx.focus_handle(),
            filters_open: false,
            details_focus: cx.focus_handle(),
            grid_focus: cx.focus_handle().tab_index(0).tab_stop(true),
            grid_cursor: 0,
            grid_scroll: UniformListScrollHandle::new(),
            pick_focus: cx.focus_handle().tab_index(0).tab_stop(true),
            pick_cursor: 0,
            pick_scroll: UniformListScrollHandle::new(),
            focus_window: None,
            focus_before_popup: None,
            name_focus: cx.focus_handle(),
            interval_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            property_focus: cx.focus_handle(),
            property_draft: String::new(),
            window_size_draft: Settings::load().window_size,
            window_size_focus: cx.focus_handle(),
            assets_draft: Settings::load().assets_dir,
            assets_focus: cx.focus_handle(),
            appearance_watched: false,
            displays_playlist: None,
            delete_armed: None,
            playlist_scrolls: RefCell::new(Vec::new()),
            settings_section: 0,
            settings_query: String::new(),
            settings_focus: cx.focus_handle(),
            backend: Backend::default(),
            status: "No active wallpaper".into(),
            theme_names: Vec::new(),
            theme_error: None,
        };
        shell.load_theme();
        shell
    }

    pub(crate) fn save_settings(&self) {
        self.settings.save();
    }

    /// Writes or removes the autostart entry to match "Launch on startup".
    pub(crate) fn sync_autostart(&mut self) {
        let settings = &self.settings;
        if let Err(error) = autostart::sync(settings.launch_on_startup, settings.minimize_on_startup && self.tray.is_some()) {
            self.status = format!("Could not update the autostart entry: {error}").into();
        }
    }

    /// Puts every preference back to its default. The Steam user stays, because it
    /// cannot be typed again from this page.
    pub(crate) fn reset_settings(&mut self) {
        let steam_user = self.settings.steam_user.clone();
        self.settings = Settings { steam_user, ..Settings::default() };
        self.window_size_draft.clear();
        self.assets_draft.clear();
        self.load_theme();
        self.sync_autostart();
        self.commit_playback();
    }

    /// Saves the monitors picked on the Displays page as a display group.
    pub(crate) fn save_group(&mut self) {
        let mut monitors: Vec<String> =
            self.displays.iter().map(|display| display.name.clone()).filter(|name| self.group_draft.contains(name)).collect();
        monitors.dedup();
        let group = DisplayGroup { monitors };
        if group.monitors.len() >= 2 && !self.settings.display_groups.contains(&group) {
            self.settings.display_groups.push(group);
            self.save_settings();
        }
        self.group_draft.clear();
    }

    pub(crate) fn save_playlists(&self) {
        config::save("playlists.json", &self.playlists);
    }

    /// Library positions of the wallpapers that are not hidden.
    pub(crate) fn visible_indices(&self) -> Vec<usize> {
        (0..self.library.len()).filter(|&i| !self.hidden.contains(&self.library[i].key())).collect()
    }

    /// Hides or shows the ticked wallpapers (or, with nothing ticked, the selected one).
    pub(crate) fn set_hidden_for(&mut self, keys: Vec<String>, hide: bool) {
        let changed = hidden::set_hidden(&mut self.hidden, keys, hide);
        config::save("hidden.json", &self.hidden);
        self.checked.clear();
        self.status = format!("{changed} wallpaper{} {}", if changed == 1 { "" } else { "s" }, if hide { "hidden" } else { "shown again" }).into();
        // A hidden wallpaper leaves the grid, so close its panel.
        if hide || self.view_hidden {
            self.selected = None;
        }
    }

    /// Switches the Installed page between the hidden wallpapers and the others.
    pub(crate) fn show_hidden(&mut self, show: bool) {
        self.view_hidden = show;
        self.checked.clear();
        self.selected = None;
    }

    /// Reads the library again. Monitors and the selection follow their wallpapers by key,
    /// because library positions shift; a monitor whose wallpaper is gone stops.
    pub(crate) fn refresh_library(&mut self) {
        let key_of = |i: usize| self.library.get(i).map(Wallpaper::key);
        let playing: Vec<(String, String)> =
            self.screens.iter().filter_map(|(screen, i)| Some((screen.clone(), key_of(*i)?))).collect();
        let selected = self.selected.and_then(key_of);
        let (mut library, real) = library::load();
        let own = config::data_dir();
        // Copies made by steamcmd are not subscriptions, so they stay.
        library.retain(|w| {
            !self.unsubscribed.contains(&w.key()) || w.dir.as_ref().is_some_and(|dir| dir.starts_with(&own))
        });
        self.library = library;
        self.real = real;
        let position = |key: &str| self.library.iter().position(|w| w.key() == key);
        self.selected = selected.and_then(|key| position(&key));
        self.screens = playing.into_iter().filter_map(|(screen, key)| Some((screen, position(&key)?))).collect();
        self.history.clear();
        self.sync_renderers();
        if self.active.is_none() {
            self.running = None;
        }
        if self.screens.is_empty() {
            self.status = "No active wallpaper".into();
        }
    }

    /// Uninstalls on the second press for the same wallpapers.
    pub(crate) fn press_uninstall(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        if self.steam_job.is_some() || keys.is_empty() {
            return;
        }
        if self.uninstall_armed.as_ref() != Some(&keys) {
            self.uninstall_armed = Some(keys);
            cx.notify();
            return;
        }
        self.uninstall(keys, cx);
    }

    /// Whether Steam put this wallpaper there because of a subscription (not a local folder
    /// or a steamcmd download).
    fn is_subscribed(&self, key: &str) -> bool {
        let own = config::data_dir();
        let dir = self.library.iter().find(|w| w.key() == key).and_then(|w| w.dir.as_ref());
        steam::is_item_id(key) && dir.is_none_or(|dir| !dir.starts_with(&own))
    }

    /// Removes wallpapers. A subscribed one is unsubscribed first, and its files are deleted
    /// once Steam has agreed (else Steam would download them again). Others are just deleted.
    fn uninstall(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        self.uninstall_armed = None;
        let (subscribed, local): (Vec<String>, Vec<String>) = keys.into_iter().partition(|key| self.is_subscribed(key));
        self.delete_folders(&local, cx);
        if !subscribed.is_empty() {
            self.steam_request(steam::Action::Unsubscribe, subscribed, cx);
        }
        cx.notify();
    }

    /// Asks Steam, through the Steamworks SDK, to subscribe to or unsubscribe from these items.
    /// One request at a time; a download that follows a subscription does not block the next.
    pub(crate) fn steam_request(&mut self, action: steam::Action, mut ids: Vec<String>, cx: &mut Context<Self>) {
        ids.retain(|id| steam::is_item_id(id));
        self.uninstall_armed = None;
        if self.steam_job.is_some() {
            return;
        }
        if ids.is_empty() {
            self.steam_note = "None of these are Steam Workshop items".into();
            cx.notify();
            return;
        }
        let total = ids.len();
        self.steam_job = Some(SteamJob { action, done: 0, total });
        self.steam_note = "Contacting Steam...".into();
        cx.notify();

        self.steam_helpers += 1;
        let (sender, events) = async_channel::unbounded();
        std::thread::spawn(move || {
            // Steam removes files only once nothing runs as Wallpaper Engine.
            if action == steam::Action::Unsubscribe {
                steam_browse::close();
            }
            steam::run(action, &ids, sender);
        });
        cx.spawn(async move |this, cx| {
            let (mut succeeded, mut done, mut error, mut answered) = (Vec::new(), 0, None, false);
            loop {
                let event = events.recv().await.ok();
                let closed = event.is_none();
                let mut installed = false;
                match event {
                    Some(steam::Event::Done(id, result)) => {
                        done += 1;
                        match result {
                            Ok(()) => succeeded.push(id),
                            Err(message) => error = Some(message),
                        }
                    }
                    Some(steam::Event::Installed(_)) => installed = true,
                    Some(steam::Event::Fatal(message)) => error = Some(message),
                    None => {}
                }
                let finished = !answered && (done >= total || closed);
                let alive = this.update(cx, |shell, cx| {
                    if finished {
                        shell.finish_steam_request(action, &succeeded, total, error.as_deref(), cx);
                    } else if let Some(job) = shell.steam_job.as_mut().filter(|_| !answered) {
                        job.done = done;
                    }
                    if installed {
                        shell.refresh_library();
                        shell.steam_note = "Downloaded. It is now in Installed.".into();
                    }
                    // The channel closes when this helper has exited.
                    if closed {
                        shell.steam_helper_done();
                    }
                    cx.notify();
                });
                answered |= finished;
                if closed || alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Once the last download or unsubscribe is over, closes the browsing helper too, so Steam
    /// stops showing Wallpaper Engine as running. Browsing again starts it again.
    fn steam_helper_done(&mut self) {
        self.steam_helpers = self.steam_helpers.saturating_sub(1);
        if self.steam_helpers == 0 {
            // Waits for a query in progress, so not on the UI thread.
            std::thread::spawn(steam_browse::close);
        }
    }

    fn finish_steam_request(
        &mut self,
        action: steam::Action,
        succeeded: &[String],
        total: usize,
        error: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        self.steam_job = None;
        let count = succeeded.len();
        let plural = if total == 1 { "" } else { "s" };
        self.steam_note = match action {
            steam::Action::Subscribe => {
                for id in succeeded {
                    self.unsubscribed.remove(id);
                }
                format!("Subscribed to {count} of {total} item{plural}. Steam is downloading.")
            }
            steam::Action::Unsubscribe => {
                self.unsubscribed.extend(succeeded.iter().cloned());
                // Before the library drops them, while their folders are still known.
                self.delete_folders(succeeded, cx);
                self.refresh_library();
                format!("Uninstalled {count} of {total} item{plural}")
            }
        };
        if let Some(error) = error.filter(|_| count < total) {
            self.steam_note = format!("{}. {error}", self.steam_note.trim_end_matches('.'));
        }
    }

    /// Runs a search once the person has stopped typing: each keystroke starts a timer, and
    /// only the timer of the last keystroke does anything. `workshop` picks the box.
    pub(crate) fn schedule_search(&mut self, workshop: bool, cx: &mut Context<Self>) {
        self.search_epoch += 1;
        let epoch = self.search_epoch;
        // The Workshop search is a network request, so it waits a little longer.
        let pause = Duration::from_millis(if workshop { 500 } else { 250 });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let _ = this.update(cx, |shell, cx| {
                if shell.search_epoch != epoch {
                    return;
                }
                if workshop {
                    shell.fetch_workshop(cx);
                } else {
                    shell.library_applied = shell.library_query.clone();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Deletes the folders of these installed wallpapers, after stopping them everywhere.
    fn delete_folders(&mut self, keys: &[String], cx: &mut Context<Self>) {
        let mut doomed: Vec<(String, String, PathBuf)> = Vec::new();
        let mut playing: Vec<String> = Vec::new();
        for (index, wallpaper) in self.library.iter().enumerate() {
            let key = wallpaper.key();
            let Some(dir) = wallpaper.dir.clone().filter(|_| keys.contains(&key)) else { continue };
            // Only ever delete what really is a wallpaper folder.
            if !dir.join("project.json").is_file() {
                self.status = "Not removed: this folder has no project.json".into();
                continue;
            }
            playing.extend(self.screens.iter().filter(|&&(_, w)| w == index).map(|(screen, _)| screen.clone()));
            doomed.push((key, wallpaper.title.clone(), dir));
        }
        if doomed.is_empty() {
            return;
        }
        for screen in playing {
            self.stop_screen(&screen);
        }
        for (key, ..) in &doomed {
            self.checked.remove(key);
        }
        let what = match doomed.as_slice() {
            [(_, title, _)] => title.clone(),
            many => format!("{} wallpapers", many.len()),
        };
        self.status = format!("Removing {what}...").into();

        cx.spawn(async move |this, cx| {
            let (removed, failed) = cx
                .background_executor()
                .spawn(async move {
                    let mut removed = Vec::new();
                    let mut failed = None;
                    for (key, _, dir) in doomed {
                        match std::fs::remove_dir_all(&dir) {
                            Ok(()) => removed.push(key),
                            // Steam may have been quicker.
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => removed.push(key),
                            Err(error) => failed = Some(error.to_string()),
                        }
                    }
                    (removed, failed)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.refresh_library();
                for key in removed {
                    shell.meta.remove(&key);
                }
                shell.refresh_active();
                shell.status = match failed {
                    None => format!("Removed {what}"),
                    Some(error) => format!("Could not remove {what}: {error}"),
                }
                .into();
                cx.notify();
            });
        })
        .detach();
    }

    /// Searches the Workshop in the background and shows the result when it arrives.
    /// Something that changes what is listed (a filter, the sort, the search, Refresh): forget what
    /// was loaded and load the current view again from its first page.
    pub(crate) fn fetch_workshop(&mut self, cx: &mut Context<Self>) {
        self.workshop.sections.clear();
        self.workshop.discover_request += 1;
        self.workshop.page = 1;
        self.workshop.selected = None;
        self.reload_workshop(cx);
    }

    /// Loads the view that is showing: the Discover sections or the Browse grid.
    fn reload_workshop(&mut self, cx: &mut Context<Self>) {
        self.workshop.loaded = true;
        // Searching is done in the grid.
        if !self.workshop.query.trim().is_empty() && self.workshop.mode == WorkshopMode::Discover {
            self.workshop.mode = WorkshopMode::Browse;
            self.workshop.open_section = None;
        }
        self.workshop_scroll.set_offset(point(px(0.), px(0.)));
        match self.workshop.mode {
            WorkshopMode::Browse => self.load_browse(cx),
            WorkshopMode::Discover => self.load_discover(cx),
        }
    }

    /// The Discover button and the Browse button.
    pub(crate) fn set_workshop_mode(&mut self, mode: WorkshopMode, cx: &mut Context<Self>) {
        self.workshop.mode = mode;
        self.workshop.open_section = None;
        self.workshop.selected = None;
        if mode == WorkshopMode::Discover {
            self.workshop.query.clear();
        }
        let missing = match mode {
            WorkshopMode::Discover => self.workshop.sections.is_empty(),
            WorkshopMode::Browse => self.workshop.items.is_empty(),
        };
        if missing {
            self.reload_workshop(cx);
        } else {
            self.workshop_scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// "See more": a whole section as a paginated grid.
    pub(crate) fn open_workshop_section(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.workshop.mode = WorkshopMode::Browse;
        self.workshop.open_section = Some(id);
        self.workshop.query.clear();
        self.workshop.items.clear();
        self.workshop.page = 1;
        self.workshop.selected = None;
        self.reload_workshop(cx);
    }

    /// The arrow in front of a section's title: back to Discover.
    pub(crate) fn close_workshop_section(&mut self, cx: &mut Context<Self>) {
        self.workshop.open_section = None;
        self.workshop.items.clear();
        self.workshop.mode = WorkshopMode::Discover;
        self.workshop.selected = None;
        if self.workshop.sections.is_empty() {
            self.reload_workshop(cx);
        } else {
            self.workshop_scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    pub(crate) fn goto_workshop_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.workshop.page = page.clamp(1, self.workshop.total_pages());
        self.workshop.selected = None;
        self.workshop_scroll.set_offset(point(px(0.), px(0.)));
        self.load_browse(cx);
    }

    /// Stars or unstars a Discover section. Starred ones come first.
    pub(crate) fn toggle_workshop_favorite(&mut self, id: &str) {
        let favorites = &mut self.settings.workshop_favorites;
        if let Some(position) = favorites.iter().position(|known| known == id) {
            favorites.remove(position);
        } else {
            favorites.push(id.to_string());
        }
        self.save_settings();
    }

    fn load_browse(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.workshop;
        let section = state.open_section.and_then(find_section);
        let query = WorkshopQuery {
            query_type: section.map_or(state.sort.query_type(), |section| section.query_type),
            text: state.query.clone(),
            tags: section.map_or_else(Vec::new, |section| section.tags.iter().map(|tag| tag.to_string()).collect()),
            trend_days: section.map_or_else(
                || (state.sort == WorkshopSort::Trending).then_some(TREND_DAYS),
                |section| section.trend_days,
            ),
            page: state.page,
            per_page: PAGE_SIZE,
        };
        let filters = state.filters.clone();
        state.loading = true;
        state.error = None;
        state.request += 1;
        let request = state.request;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { workshop::search(&query, &filters) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.workshop.request != request {
                    return;
                }
                shell.workshop.loading = false;
                match result {
                    Ok(found) => {
                        shell.workshop.items = found.items;
                        shell.workshop.total = found.total;
                    }
                    Err(error) => {
                        shell.workshop.items.clear();
                        shell.workshop.error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Loads every Discover section. The starred ones go out together, the others one after the
    /// other behind them, so the page fills in from the top without a burst of requests.
    fn load_discover(&mut self, cx: &mut Context<Self>) {
        self.workshop.error = None;
        self.workshop.discover_request += 1;
        let request = self.workshop.discover_request;
        let (starred, others): (Vec<&'static str>, Vec<&'static str>) = DISCOVER_SECTIONS
            .iter()
            .map(|section| section.id)
            .partition(|id| self.settings.workshop_favorites.iter().any(|favorite| favorite == id));
        for id in starred.iter().chain(others.iter()) {
            self.workshop.sections.insert(id, SectionState { loading: true, ..SectionState::default() });
        }
        for id in starred {
            self.spawn_sections(vec![id], request, cx);
        }
        self.spawn_sections(others, request, cx);
        cx.notify();
    }

    /// Loads these sections one after the other and stores each as soon as it arrives.
    fn spawn_sections(&self, ids: Vec<&'static str>, request: u64, cx: &mut Context<Self>) {
        let filters = self.workshop.filters.clone();
        cx.spawn(async move |this, cx| {
            for id in ids {
                let Some(section) = find_section(id) else { continue };
                let query = WorkshopQuery {
                    query_type: section.query_type,
                    text: String::new(),
                    tags: section.tags.iter().map(|tag| tag.to_string()).collect(),
                    trend_days: section.trend_days,
                    page: 1,
                    per_page: DISCOVER_LIMIT,
                };
                let filters = filters.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { workshop::search(&query, &filters) })
                    .await;
                let current = this.update(cx, |shell, cx| {
                    if shell.workshop.discover_request != request {
                        return false;
                    }
                    let state = match result {
                        Ok(found) => SectionState { items: found.items, loading: false, error: None },
                        Err(error) => SectionState { items: Vec::new(), loading: false, error: Some(error) },
                    };
                    shell.workshop.sections.insert(id, state);
                    cx.notify();
                    true
                });
                // A newer load replaced this one: stop asking for the rest.
                if !matches!(current, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether there is still something to ask Steam about an installed wallpaper.
    pub(crate) fn can_load_installed_info(&self, id: &str) -> bool {
        steam::is_item_id(id)
            && match self.workshop.installed.get(id) {
                None => true,
                Some(None) => false,
                // The author's lookup may have failed.
                Some(Some(item)) => !item.creator.is_empty() && !self.workshop.creators.contains_key(&item.creator),
            }
    }

    /// Asks Steam about an installed wallpaper and its author, when the person presses
    /// "Load Steam info". Nothing goes to Steam before that.
    pub(crate) fn load_installed_info(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.can_load_installed_info(&id) {
            return;
        }
        self.steam_note.clear();
        if let Some(Some(item)) = self.workshop.installed.get(&id) {
            self.load_creator(item.creator.clone(), cx);
            cx.notify();
            return;
        }
        self.workshop.installed.insert(id.clone(), None);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let wanted = id.clone();
            let found = cx.background_executor().spawn(async move { workshop::item(&wanted) }).await;
            let _ = this.update(cx, |shell, cx| {
                match found {
                    Ok(item) => {
                        shell.load_creator(item.creator.clone(), cx);
                        shell.workshop.installed.insert(id, Some(item));
                    }
                    Err(error) => {
                        shell.workshop.installed.remove(&id);
                        shell.steam_note = error;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Looks up an author's name and picture once; a failed request is tried again next time.
    pub(crate) fn load_creator(&mut self, id: String, cx: &mut Context<Self>) {
        if id.is_empty() || self.workshop.creators.contains_key(&id) {
            return;
        }
        self.workshop.creators.insert(id.clone(), None);
        cx.spawn(async move |this, cx| {
            let wanted = id.clone();
            let found = cx.background_executor().spawn(async move { workshop::creator(&wanted) }).await;
            let _ = this.update(cx, |shell, cx| {
                match found {
                    Ok(creator) => shell.workshop.creators.insert(id, Some(creator)),
                    Err(_) => shell.workshop.creators.remove(&id),
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Fills in the selected item's size when the SDK did not give one.
    pub(crate) fn load_size(&mut self, id: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let wanted = id.clone();
            let found = cx.background_executor().spawn(async move { workshop::size(&wanted) }).await;
            let _ = this.update(cx, |shell, cx| {
                if let (Some(size), Some(item)) = (found, shell.workshop.selected.as_mut().filter(|item| item.id == id)) {
                    item.size = size;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Downloads an item with steamcmd in the background, then refreshes the library.
    pub(crate) fn download_workshop(&mut self, id: String, cx: &mut Context<Self>) {
        let user = self.settings.steam_user.clone();
        if user.is_empty() || self.workshop.downloading.is_some() {
            return;
        }
        self.workshop.downloading = Some(id.clone());
        self.steam_note.clear();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { workshop::steamcmd_download(&user, &id) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.workshop.downloading = None;
                shell.steam_note = match result {
                    Ok(()) => {
                        shell.refresh_library();
                        "Downloaded. It is now in Installed.".to_string()
                    }
                    Err(error) => error,
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn refresh_displays(&mut self) {
        let (displays, real) = displays::detect();
        self.displays = displays;
        self.displays_real = real;
        self.target = self.target.min(self.displays.len() - 1);
        let known: Vec<&str> = self.displays.iter().map(|d| d.name.as_str()).collect();
        self.screens.retain(|(screen, _)| known.contains(&screen.as_str()));
        self.group_draft.retain(|name| known.contains(&name.as_str()));
        self.sync_renderers();
    }

    pub(crate) fn target_name(&self) -> String {
        self.displays[self.target.min(self.displays.len() - 1)].name.clone()
    }

    pub(crate) fn set_target(&mut self, index: usize) {
        self.target = index.min(self.displays.len() - 1);
        self.refresh_active();
    }

    /// The wallpaper (library position) shown on the monitor called `name`.
    pub(crate) fn wallpaper_on(&self, name: &str) -> Option<usize> {
        self.screens.iter().find(|(screen, _)| screen == name).map(|&(_, wallpaper)| wallpaper)
    }

    /// Recomputes `active` and `active_display` from what the target monitor shows.
    fn refresh_active(&mut self) {
        let name = self.target_name();
        self.active = self.screens.iter().find(|(screen, _)| *screen == name).map(|&(_, wallpaper)| wallpaper);
        self.active_display = self.active.map(|_| self.target);
    }

    /// What each monitor should play: `(monitor, wallpaper, silent)`. See `audio::plan`.
    pub(crate) fn audio_plan(&self) -> Vec<(String, usize, bool)> {
        crate::types::audio_plan(&self.displays, &self.screens)
    }

    /// The renderer processes the current monitors need. Spans do not apply in window mode,
    /// where the renderer opens its own window.
    fn jobs(&self) -> Vec<crate::types::SpanJob> {
        let spans = if self.settings.window_mode { Vec::new() } else { self.spans.clone() };
        crate::types::span_jobs(&self.audio_plan(), &spans)
    }

    /// What the backend calls the renderer that draws on monitor `name`: the monitor itself, or
    /// all monitors of its span.
    pub(crate) fn renderer_key(&self, name: &str) -> String {
        self.jobs().into_iter().find(|job| job.screens.iter().any(|screen| screen == name)).map_or_else(|| name.to_string(), |job| job.key)
    }

    /// The connected monitors of a saved display group.
    fn group_members(&self, group: usize) -> Vec<String> {
        let Some(group) = self.settings.display_groups.get(group) else { return Vec::new() };
        group.monitors.iter().filter(|name| self.displays.iter().any(|display| display.name == **name)).cloned().collect()
    }

    /// Starts, restarts or stops the renderers so they match `screens` and the current
    /// settings. Cheap when nothing changed, so call it after any change that affects playback.
    pub(crate) fn sync_renderers(&mut self) {
        // A span ends when one of its monitors no longer plays something.
        let screens = &self.screens;
        self.spans.retain(|group| group.iter().all(|name| screens.iter().any(|(screen, _)| screen == name)));
        let jobs = self.jobs();
        if self.displays_real {
            let mut failed: Vec<String> = Vec::new();
            for job in &jobs {
                let Some(dir) = self.library[job.wallpaper].dir.clone() else { continue };
                let audio = self.overrides.get(&self.library[job.wallpaper].key()).cloned().unwrap_or_default();
                let layer = self.layer.as_ref().filter(|layer| job.screens.iter().any(|screen| layer.monitors.contains(screen)));
                let settings = layer.map_or_else(|| self.settings.clone(), |layer| layer.overrides.apply(&self.settings));
                // A span takes the scaling of its first monitor.
                let mut args = settings.renderer_args(&audio, job.silent, &job.screens[0]);
                // A transition needs the renderer under the overlay, and a still of it.
                let capture = layer
                    .filter(|layer| layer.transition.uses_overlay() && job.screens.len() == 1 && !settings.window_mode)
                    .filter(|_| transitions::unavailable().is_none())
                    .map(|_| transitions::frame_path(&job.key));
                if capture.is_some() {
                    args.extend(["--layer".to_string(), "background".to_string()]);
                }
                if let Err(error) = self.backend.ensure(&job.key, &dir, &args, capture.as_deref()) {
                    self.status = format!("Could not start linux-wallpaperengine: {error}").into();
                    failed.extend(job.screens.iter().cloned());
                }
            }
            self.screens.retain(|(screen, _)| !failed.contains(screen));
            let running: Vec<String> = jobs
                .into_iter()
                .filter(|job| !job.screens.iter().any(|screen| failed.contains(screen)))
                .map(|job| job.key)
                .collect();
            self.backend.retain(&running);
            self.backend.set_paused(self.paused);
        }
        self.refresh_active();
    }

    /// Selects a wallpaper for the details panel and reads what that costs a disk walk.
    pub(crate) fn select(&mut self, index: usize) {
        self.selected = Some(index);
        self.menu = None;
        self.popup = None;
        self.uninstall_armed = None;
        self.steam_note.clear();
        let wallpaper = &self.library[index];
        if let (Some(dir), false) = (wallpaper.dir.clone(), self.meta.contains_key(&wallpaper.key())) {
            let key = wallpaper.key();
            self.meta.insert(key, meta::read(&dir));
        }
        let wallpaper = &self.library[index];
        if let (Some(dir), false) = (wallpaper.dir.clone(), self.properties.contains_key(&wallpaper.key())) {
            self.properties.insert(wallpaper.key(), properties::read(&dir));
        }
    }

    /// Sets one property of a wallpaper. A value equal to the author's default is not stored.
    pub(crate) fn set_property(&mut self, wallpaper: &str, name: &str, value: String, default: &str) {
        self.set_override(wallpaper, |o| {
            if value == default {
                o.properties.remove(name);
            } else {
                o.properties.insert(name.to_string(), value);
            }
        });
    }

    pub(crate) fn save_compat(&self) {
        config::save("compatibility.json", &self.compat);
    }

    /// The user picks a status: it sticks, whatever the tests say later.
    pub(crate) fn set_compat(&mut self, key: &str, status: Compat) {
        let tested = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.compat.insert(key.to_string(), CompatRecord { status, errors: Vec::new(), manual: true, tested });
        self.save_compat();
    }

    /// Records an automatic result. It never replaces a manual choice, and only replaces an
    /// earlier automatic result when it is worse (as in the reference app).
    fn set_auto_compat(&mut self, key: &str, status: Compat, errors: Vec<String>) -> bool {
        let replace = match self.compat.get(key) {
            None => true,
            Some(old) => !old.manual && status.severity() > old.status.severity(),
        };
        if replace {
            let tested = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            self.compat.insert(key.to_string(), CompatRecord { status, errors, manual: false, tested });
        }
        replace
    }

    /// Judges the wallpapers that are running from what their renderers print on stderr.
    fn auto_classify(&mut self) -> bool {
        let mut changed = false;
        for (screen, wallpaper) in self.screens.clone() {
            let key = self.library[wallpaper].key();
            if self.compat.get(&key).is_some_and(|record| record.manual) {
                continue;
            }
            let renderer = self.renderer_key(&screen);
            let stderr: Vec<String> =
                self.backend.log_lines_for(&renderer).into_iter().filter(|l| l.is_error).map(|l| l.text).collect();
            let exited = self.backend.has_exited(&renderer);
            if stderr.is_empty() && !exited {
                // Nothing wrong for a good while: Perfect, unless there is a result already.
                // Not while frozen, because a paused renderer proves nothing.
                if !self.paused
                    && !self.compat.contains_key(&key)
                    && crate::types::clean_run_passed(self.backend.running_for(&renderer), true)
                {
                    changed |= self.set_auto_compat(&key, Compat::Perfect, Vec::new());
                }
                continue;
            }
            let (status, errors) = crate::types::classify_compat(&stderr.join("\n"), exited);
            changed |= self.set_auto_compat(&key, status, errors);
        }
        if changed {
            self.save_compat();
        }
        changed
    }

    /// Tests the wallpapers that need it (see `needs_test`): the new and the changed ones, or all
    /// of them when the setting is off. `force` overrides the cache and tests every wallpaper
    /// again. Results chosen by hand are never touched.
    pub(crate) fn start_scan(&mut self, force: bool) {
        if self.scan.is_some() {
            return;
        }
        let only_new = self.settings.scan_only_new && !force;
        let items: Vec<ScanItem> = self
            .library
            .iter()
            .filter_map(|w| Some((w, w.dir.clone()?)))
            .filter(|(w, dir)| needs_test(self.compat.get(&w.key()), meta::modified(dir), only_new))
            .map(|(w, dir)| ScanItem { key: w.key(), title: w.title.clone(), dir })
            .collect();
        // An old automatic result must not outrank the new one (a worse result replaces a milder one).
        for item in &items {
            self.compat.remove(&item.key);
        }
        self.scan_note = if !self.real {
            "No Steam library found, so there is nothing to scan.".into()
        } else if items.is_empty() {
            "Nothing new to test: every wallpaper has a result already.".into()
        } else {
            String::new()
        };
        if !items.is_empty() {
            self.scan = Some(Scan::start(items, self.settings.assets_arg(), self.settings.scan_workers));
        }
    }

    pub(crate) fn stop_scan(&mut self) {
        if let Some(scan) = &self.scan {
            scan.abort();
        }
    }

    /// Takes in the results of the running scan.
    fn poll_scan(&mut self) {
        let Some(scan) = self.scan.clone() else { return };
        let results = scan.take_results();
        let changed = !results.is_empty();
        for (key, status, errors) in results {
            self.set_auto_compat(&key, status, errors);
        }
        if changed {
            self.save_compat();
        }
        if scan.is_finished() {
            if scan.missing_backend() {
                self.scan_note = "linux-wallpaperengine could not be started, so nothing was tested.".into();
            }
            self.scan = None;
        }
    }

    /// Saves settings and overrides and applies them to what is playing right now.
    pub(crate) fn commit_playback(&mut self) {
        self.save_settings();
        config::save("overrides.json", &self.overrides);
        self.sync_renderers();
    }

    /// Changes one wallpaper's audio override; an override that ends up empty is removed.
    pub(crate) fn set_override(&mut self, key: &str, change: impl FnOnce(&mut WallpaperOverride)) {
        let entry = self.overrides.entry(key.to_string()).or_default();
        change(entry);
        if entry.is_empty() {
            self.overrides.remove(key);
        }
    }

    /// Stops every monitor. This also ends any running playlist.
    pub fn stop(&mut self) {
        self.paused = false;
        self.spans.clear();
        self.screens.clear();
        self.sync_renderers();
        self.backend.retain(&[]);
        self.running = None;
        self.layer = None;
        self.transitions.manual += 1;
        self.history.clear();
        self.status = "No active wallpaper".into();
    }

    /// Stops what was started last and leaves the rest playing. Each call goes one further
    /// back, until nothing plays.
    pub(crate) fn stop_latest(&mut self) {
        let playlist = match (&self.running, &self.layer) {
            (Some(_), Some(layer)) => layer.monitors.as_slice(),
            _ => &[],
        };
        let names = latest_to_stop(&self.screens, &self.spans, playlist);
        self.stop_monitors(names);
    }

    /// Stops one monitor and leaves the others playing.
    pub(crate) fn stop_screen(&mut self, name: &str) {
        self.stop_monitors(vec![name.to_string()]);
    }

    fn stop_monitors(&mut self, mut names: Vec<String>) {
        // A stretched wallpaper is one renderer, so it stops on all of its monitors.
        for group in &self.spans {
            if group.iter().any(|member| names.contains(member)) {
                names.extend(group.iter().filter(|member| !names.contains(member)).cloned().collect::<Vec<_>>());
            }
        }
        let Some(first) = names.first().cloned() else { return };
        self.spans.retain(|span| !span.iter().any(|member| names.contains(member)));
        self.screens.retain(|(screen, _)| !names.contains(screen));
        self.transitions.manual += 1;
        // A playlist that loses a monitor ends, or its next rotation would start it again.
        if self.layer.as_ref().is_some_and(|layer| layer.monitors.iter().any(|monitor| names.contains(monitor))) {
            self.layer = None;
            self.running = None;
            self.history.clear();
        }
        if self.screens.is_empty() {
            self.paused = false;
        }
        self.sync_renderers();
        self.status = if self.screens.is_empty() {
            "No active wallpaper".into()
        } else {
            if names.len() > 1 { format!("Stopped {} monitors", names.len()) } else { format!("Stopped {first}") }.into()
        };
    }

    /// Applies a wallpaper to the target monitor. Simulated when the monitors or the
    /// wallpaper are not real (placeholders).
    pub fn apply(&mut self, index: usize) {
        let target = self.target_name();
        self.assign(vec![target], index);
    }

    /// Applies a wallpaper to every monitor. Only one of them plays its sound.
    pub fn apply_all(&mut self, index: usize) {
        let all = self.displays.iter().map(|display| display.name.clone()).collect();
        self.assign(all, index);
    }

    /// What an Apply button does: apply the wallpaper or start the playlist on the current
    /// monitor, on a chosen one (which also becomes the target), or on all of them.
    pub(crate) fn run_apply(&mut self, target: ApplyTarget, screens: Screens) {
        self.popup = None;
        if !matches!(screens, Screens::Stretched | Screens::Group(_)) {
            self.remember_last(target, screens == Screens::All);
        }
        if let Screens::One(display) = screens {
            self.set_target(display);
        }
        match target {
            ApplyTarget::Wallpaper(index) => self.put(index, screens),
            ApplyTarget::Playlist(index) => self.start_playlist(index, screens),
        }
    }

    fn stretch_names(&self, screens: Screens) -> Option<Vec<String>> {
        match screens {
            Screens::Stretched => Some(self.displays.iter().map(|display| display.name.clone()).collect()),
            Screens::Group(group) => Some(self.group_members(group)),
            _ => None,
        }
    }

    /// Shows a wallpaper where `screens` says.
    fn put(&mut self, index: usize, screens: Screens) {
        if let Some(names) = self.stretch_names(screens) {
            self.stretch(names, index);
            return;
        }
        match screens {
            Screens::All => self.apply_all(index),
            Screens::One(i) if i < self.displays.len() => self.assign(vec![self.displays[i].name.clone()], index),
            _ => self.apply(index),
        }
    }

    /// The wallpaper showing where `screens` points.
    fn shown(&self, screens: Screens) -> Option<usize> {
        let name = match screens {
            Screens::One(i) => self.displays.get(i).map(|display| display.name.clone()),
            _ => self.stretch_names(screens).and_then(|names| names.into_iter().next()),
        };
        match name {
            Some(name) => self.screens.iter().find(|(screen, _)| *screen == name).map(|&(_, w)| w),
            None => self.active,
        }
    }

    /// Where the Apply buttons go, as picked on the Displays page. A monitor or group that
    /// is gone falls back to the selected monitor.
    pub(crate) fn chosen_screens(&self) -> Screens {
        let options = (0..self.displays.len()).map(Screens::One)
            .chain([Screens::All, Screens::Stretched])
            .chain((0..self.settings.display_groups.len()).map(Screens::Group));
        options.into_iter()
            .find(|&screens| self.mode_text(screens) == self.settings.apply_mode)
            .filter(|_| !self.settings.apply_mode.is_empty())
            .unwrap_or(Screens::Current)
    }

    pub(crate) fn mode_text(&self, screens: Screens) -> String {
        match screens {
            Screens::Current => String::new(),
            Screens::One(i) => self.displays.get(i).map_or_else(String::new, |d| format!("one:{}", d.name)),
            Screens::All => "all".into(),
            Screens::Stretched => "stretch".into(),
            Screens::Group(g) => self.settings.display_groups.get(g).map_or_else(String::new, |group| format!("group:{}", group.label())),
        }
    }

    /// The text that stands for a wallpaper or playlist in the settings and `last.json`.
    fn pick_text(&self, target: ApplyTarget) -> Option<String> {
        match target {
            ApplyTarget::Wallpaper(index) => Some(Pick::Wallpaper(&self.library.get(index)?.key()).text()),
            ApplyTarget::Playlist(index) => Some(Pick::Playlist(&self.playlists.get(index)?.name).text()),
        }
    }

    /// Notes what the user applied, for "start with the last wallpaper or playlist".
    fn remember_last(&mut self, target: ApplyTarget, all: bool) {
        if let Some(pick) = self.pick_text(target) {
            self.last = LastApplied { pick, all };
            config::save("last.json", &self.last);
        }
    }

    /// "Start with this at launch": the wallpaper or playlist the app starts with from now on.
    pub(crate) fn set_startup_choice(&mut self, target: ApplyTarget) {
        let Some(pick) = self.pick_text(target) else { return };
        self.settings.startup_choice = pick;
        self.settings.startup_mode = StartupMode::Chosen;
        self.save_settings();
        self.status = "The app will start with this".into();
    }

    /// The name of the chosen startup wallpaper or playlist, if it still exists.
    pub(crate) fn startup_choice_name(&self) -> Option<String> {
        match parse_pick(&self.settings.startup_choice)? {
            Pick::Wallpaper(key) => self.library.iter().find(|w| w.key() == key).map(|w| w.title.clone()),
            Pick::Playlist(name) => self.playlists.iter().find(|p| p.name == name).map(|p| format!("{} (playlist)", p.name)),
        }
    }

    /// Plays what the startup setting asks for. Called once, when the app has started.
    /// Random and chosen wallpapers fill every monitor; "last" repeats what it was.
    pub fn run_startup(&mut self) {
        if !self.real || self.library.is_empty() || self.displays.is_empty() {
            return;
        }
        let (pick, all) = match self.settings.startup_mode {
            StartupMode::Nothing => return,
            StartupMode::Random => {
                let visible = self.visible_indices();
                if visible.is_empty() {
                    return;
                }
                let index = visible[random_below(visible.len())];
                self.apply_all(index);
                return;
            }
            StartupMode::Last => (self.last.pick.clone(), self.last.all),
            StartupMode::Chosen => (self.settings.startup_choice.clone(), true),
        };
        match parse_pick(&pick) {
            Some(Pick::Wallpaper(key)) => match self.library.iter().position(|w| w.key() == key) {
                Some(index) if all => self.apply_all(index),
                Some(index) => self.apply(index),
                None => self.status = "The startup wallpaper is not installed any more".into(),
            },
            Some(Pick::Playlist(name)) => match self.playlists.iter().position(|p| p.name == name) {
                Some(index) => self.start_playlist(index, if all { Screens::All } else { Screens::Current }),
                None => self.status = "The startup playlist does not exist any more".into(),
            },
            None => {}
        }
    }

    /// Shows one wallpaper stretched across `names` (one renderer with `--screen-span`).
    fn stretch(&mut self, names: Vec<String>, index: usize) {
        if names.len() < 2 {
            self.status = "Stretching needs at least two connected monitors".into();
            return;
        }
        self.assign_with(names, index, true);
    }

    fn assign(&mut self, names: Vec<String>, index: usize) {
        self.assign_with(names, index, false);
    }

    fn assign_with(&mut self, names: Vec<String>, index: usize, stretch: bool) {
        self.paused = self.keep_paused;
        self.layer = self.next_layer.take();
        if self.layer.is_none() {
            self.transitions.manual += 1;
        }
        // Whatever monitors get a new wallpaper leave the spans they were in.
        self.spans.retain(|group| !group.iter().any(|member| names.contains(member)));
        if stretch {
            self.spans.push(names.clone());
        }
        self.running = None;
        self.history.clear();
        for name in &names {
            match self.screens.iter().position(|(screen, _)| screen == name) {
                Some(at) if self.keep_order => self.screens[at].1 = index,
                _ => {
                    self.screens.retain(|(screen, _)| screen != name);
                    self.screens.push((name.clone(), index));
                }
            }
        }
        let title = self.library[index].title.clone();
        let simulated = !self.displays_real || self.library[index].dir.is_none();
        let place = match names.len() {
            1 => names[0].clone(),
            _ if stretch => format!("{} monitors, stretched", names.len()),
            n => format!("{n} monitors"),
        };
        self.status = if simulated { format!("Simulated on {place}: {title}") } else { format!("{place}: {title}") }.into();
        let status = self.status.clone();
        self.sync_renderers();
        // `sync_renderers` replaces the status only when something failed to start.
        if !self.status.starts_with("Could not start") {
            self.status = status;
            remember(&mut self.recent, self.library[index].key());
            config::save("recent.json", &self.recent);
        }
    }

    /// Library positions of the playlist's wallpapers that are installed.
    pub(crate) fn playlist_items(&self, playlist: &Playlist) -> Vec<usize> {
        playlist
            .keys
            .iter()
            .filter_map(|key| self.library.iter().position(|w| w.key() == *key))
            .collect()
    }

    /// The monitors `screens` stands for.
    fn screen_names(&self, screens: Screens) -> Vec<String> {
        match screens {
            Screens::All => self.displays.iter().map(|display| display.name.clone()).collect(),
            Screens::One(i) if i < self.displays.len() => vec![self.displays[i].name.clone()],
            _ => self.stretch_names(screens).unwrap_or_else(|| vec![self.target_name()]),
        }
    }

    fn layer_for(&self, playlist: &Playlist, screens: Screens) -> PlaylistLayer {
        PlaylistLayer {
            monitors: self.screen_names(screens),
            overrides: playlist.overrides.clone(),
            transition: playlist.transition,
            ms: playlist.transition_ms,
        }
    }

    pub(crate) fn start_playlist(&mut self, index: usize, screens: Screens) {
        let playlist = self.playlists[index].clone();
        let items = self.playlist_items(&playlist);
        if items.is_empty() {
            self.status = "None of this playlist's wallpapers are installed".into();
            return;
        }
        let first = if playlist.random && !playlist.start_with_first { items[random_below(items.len())] } else { items[0] };
        // Ends a transition of the playlist that was running.
        self.transitions.manual += 1;
        self.next_layer = Some(self.layer_for(&playlist, screens));
        self.put(first, screens);
        self.next_layer = None;
        // `apply` ends any playlist, so mark this one as running only afterwards.
        if self.shown(screens) == Some(first) {
            self.running = Some(Running { playlist: index, since: Instant::now(), screens });
            self.notify_playlist(index, first);
        }
        if let Some(reason) = transitions::unavailable().filter(|_| playlist.transition.uses_overlay()) {
            self.status = reason.into();
        }
    }

    /// Shows the title being launched as a desktop notification.
    fn notify_playlist(&self, playlist: usize, wallpaper: usize) {
        if !self.settings.notify_playlist {
            return;
        }
        let (Some(playlist), Some(wallpaper)) = (self.playlists.get(playlist), self.library.get(wallpaper)) else { return };
        let child = std::process::Command::new("notify-send")
            // The hint makes a new notification replace the previous one where supported.
            .args(["--app-name=lwe-gpui", "-t", "4000", "-h", "string:x-canonical-private-synchronous:lwe-gpui", "--"])
            .arg(format!("Playlist: {}", playlist.name))
            .arg(wallpaper.title.to_string())
            .spawn();
        if let Ok(mut child) = child {
            std::thread::spawn(move || child.wait());
        }
    }

    /// Moves a rotating playlist to the next or previous wallpaper, with its transition.
    pub(crate) fn step_playlist(&mut self, step: Step, cx: &mut Context<Self>) {
        if self.transitions.busy {
            return;
        }
        let Some(run) = self.running else { return };
        let Some(playlist) = self.playlists.get(run.playlist).cloned() else { return };
        let items = playlist.rotation(&self.playlist_items(&playlist));
        let current = self.shown(run.screens);
        self.running = Some(Running { since: Instant::now(), ..run });
        if items.is_empty() || (items.len() == 1 && current == Some(items[0])) {
            return;
        }
        let mut history = self.history.clone();
        let position = items.iter().position(|&i| Some(i) == current);
        let next = match step {
            Step::Next => {
                history.extend(current);
                if playlist.random {
                    pick_other(&items, current)
                } else {
                    items[position.map_or(0, |p| p + 1) % items.len()]
                }
            }
            Step::Previous => match history.pop().filter(|i| items.contains(i)) {
                Some(previous) => previous,
                None if playlist.random => pick_other(&items, current),
                None => items[position.map_or(0, |p| p + items.len() - 1) % items.len()],
            },
        };
        history.drain(..history.len().saturating_sub(50));
        self.with_transition(move |shell| shell.finish_step(next, history), cx);
    }

    fn finish_step(&mut self, next: usize, history: Vec<usize>) {
        let Some(run) = self.running else { return };
        let Some(playlist) = self.playlists.get(run.playlist) else { return };
        // A pause survives a change made by the timer.
        self.keep_paused = self.paused && playlist.change_while_paused;
        self.next_layer = Some(self.layer_for(playlist, run.screens));
        self.keep_order = true;
        self.put(next, run.screens);
        self.keep_order = false;
        self.next_layer = None;
        self.keep_paused = false;
        if self.shown(run.screens) == Some(next) {
            self.history = history;
            self.running = Some(Running { since: Instant::now(), ..run });
            self.notify_playlist(run.playlist, next);
        }
    }

    /// Length of the video wallpaper that is playing now (read once with ffprobe, then kept).
    fn playing_video_seconds(&mut self) -> Option<f64> {
        let wallpaper = self.library.get(self.active?)?;
        if wallpaper.kind != "video" {
            return None;
        }
        let (key, dir) = (wallpaper.key(), wallpaper.dir.clone()?);
        *self.video_seconds.entry(key).or_insert_with(|| meta::video_seconds(&dir))
    }

    /// Called once a second: updates the tray and moves on when the interval is over.
    pub(crate) fn tick(&mut self, cx: &mut Context<Self>) {
        self.sync_tray();
        self.load_missing_meta(cx);
        let classified = self.auto_classify();
        // The tick that ends a scan must repaint too, so check before polling.
        let scanning = self.scan.is_some();
        self.poll_scan();
        if self.show_logs || scanning || classified {
            cx.notify();
        }
        let since_last = std::mem::replace(&mut self.last_tick, Instant::now()).elapsed();
        if self.paused {
            // Freezes renderers that were still warming up.
            self.backend.set_paused(true);
        }
        let Some(mut run) = self.running else { return };
        let Some(playlist) = self.playlists.get(run.playlist) else { return };
        let (interval, wait) = (playlist.interval_secs, playlist.wait_for_video);
        if self.paused && !playlist.change_while_paused {
            // The timer stands still while paused.
            run.since += since_last;
            self.running = Some(run);
            return;
        }
        let elapsed = run.since.elapsed().as_secs_f64();
        if elapsed < f64::from(interval) {
            return;
        }
        // The timer is up. A video that is playing finishes its loop first.
        let video = if wait { self.playing_video_seconds() } else { None };
        if !switch_due(elapsed, interval, video) {
            return;
        }
        self.step_playlist(Step::Next, cx);
        cx.notify();
    }

    /// Reads the size, resolution and dates of every wallpaper that has none yet, on a
    /// background thread. The resolution filter and the Size / Date Added sorts need them
    /// for the whole library, not only for the wallpaper that is selected.
    fn load_missing_meta(&mut self, cx: &mut Context<Self>) {
        if self.meta_loading {
            return;
        }
        let missing: Vec<(String, PathBuf)> = self
            .library
            .iter()
            .filter_map(|wallpaper| {
                let key = wallpaper.key();
                if self.meta.contains_key(&key) {
                    return None;
                }
                Some((key, wallpaper.dir.clone()?))
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        self.meta_loading = true;
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    missing.into_iter().map(|(key, dir)| (key, meta::read(&dir))).collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                for (key, found) in read {
                    shell.meta.entry(key).or_insert(found);
                }
                shell.meta_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Pushes the current state to the tray menu (only sent when it changed).
    pub(crate) fn sync_tray(&mut self) {
        let state = TrayState {
            playlists: self.playlists.iter().map(|p| p.name.clone()).collect(),
            running: self.running.map(|run| run.playlist),
            now_playing: self.active.map(|i| self.library[i].title.clone()),
            can_step: self.running.is_some(),
            muted: self.settings.mute_audio,
            paused: self.paused,
            recent: self
                .recent
                .iter()
                .filter_map(|key| self.library.iter().find(|w| w.key() == *key).map(|w| (key.clone(), w.title.clone())))
                .collect(),
        };
        if let Some(tray) = self.tray.as_mut() {
            tray.sync(state);
        }
    }

    /// Runs a tray command. `ShowWindow` and `Quit` are handled by `main`.
    pub(crate) fn run_command(&mut self, command: Command, cx: &mut Context<Self>) {
        match command {
            Command::PlayPlaylist(i) if i < self.playlists.len() => self.start_playlist(i, self.chosen_screens()),
            Command::Stop => self.stop(),
            // A step asked for by hand ends the pause.
            Command::Next | Command::Previous => {
                if self.paused {
                    self.paused = false;
                    self.sync_renderers();
                }
                let step = if matches!(command, Command::Next) { Step::Next } else { Step::Previous };
                self.step_playlist(step, cx);
            }
            Command::TogglePause if !self.screens.is_empty() => {
                self.paused = !self.paused;
                self.sync_renderers();
            }
            Command::ToggleMute => {
                self.settings.mute_audio = !self.settings.mute_audio;
                self.commit_playback();
            }
            Command::Random if !self.library.is_empty() => {
                let all = self.visible_indices();
                if all.is_empty() {
                    self.status = "Every wallpaper is hidden".into();
                    self.sync_tray();
                    return;
                }
                let index = pick_other(&all, self.active);
                self.remember_last(ApplyTarget::Wallpaper(index), false);
                self.apply(index);
            }
            Command::PlayRecent(key) => {
                if let Some(index) = self.library.iter().position(|w| w.key() == key) {
                    self.remember_last(ApplyTarget::Wallpaper(index), false);
                    self.apply(index);
                }
            }
            _ => {}
        }
        self.sync_tray();
        cx.notify();
    }

    pub(crate) fn new_playlist(&mut self) {
        self.filters_open = false;
        let name = format!("Playlist {}", self.playlists.len() + 1);
        self.popup = None;
        self.draft = Some(PlaylistDraft::new(None, Playlist::new(name)));
    }

    pub(crate) fn edit_playlist(&mut self, index: usize) {
        self.filters_open = false;
        self.popup = None;
        self.draft = Some(PlaylistDraft::new(Some(index), self.playlists[index].clone()));
    }

    pub(crate) fn save_draft(&mut self) {
        let Some(draft) = self.draft.as_mut() else { return };
        draft.playlist.name = draft.playlist.name.trim().to_string();
        if draft.playlist.name.is_empty() {
            draft.error = Some("Give the playlist a name.");
            return;
        }
        if draft.playlist.keys.is_empty() {
            draft.error = Some("Select at least one wallpaper.");
            return;
        }
        if parse_interval(&draft.interval_text, draft.unit).is_none() {
            draft.error = Some("The rotation interval must be at least 5 seconds.");
            return;
        }
        let Some(draft) = self.draft.take() else { return };
        // Changes to the running playlist apply right away.
        if self.running.is_some_and(|run| draft.index == Some(run.playlist))
            && let Some(layer) = self.layer.as_mut()
        {
            layer.overrides = draft.playlist.overrides.clone();
            layer.transition = draft.playlist.transition;
            layer.ms = draft.playlist.transition_ms;
            self.sync_renderers();
        }
        match draft.index {
            Some(i) => self.playlists[i] = draft.playlist,
            None => self.playlists.push(draft.playlist),
        }
        self.save_playlists();
    }

    pub(crate) fn delete_playlist(&mut self, index: usize) {
        match self.running {
            Some(run) if run.playlist == index => self.stop(),
            Some(ref mut run) if run.playlist > index => run.playlist -= 1,
            _ => {}
        }
        self.playlists.remove(index);
        // These are kept by playlist position, which just shifted.
        self.playlist_scrolls.borrow_mut().clear();
        self.delete_armed = None;
        self.displays_playlist = None;
        self.save_playlists();
    }
}

impl Shell {
    /// Shows each new status for a moment over the page.
    fn watch_status(&mut self, cx: &mut Context<Self>) {
        if self.status == self.last_status {
            return;
        }
        self.last_status = self.status.clone();
        self.toast = Some(self.status.clone());
        self.toast_epoch += 1;
        let epoch = self.toast_epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update(cx, |shell, cx| {
                if shell.toast_epoch == epoch {
                    shell.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn toast_view(&self) -> Option<Div> {
        let text = self.toast.clone()?;
        let bubble = div()
            .px_4()
            .py_3()
            .rounded_lg()
            .bg(rgb(theme::raised()))
            .border_1()
            .border_color(rgb(theme::line()))
            .shadow_lg()
            .child(text);
        Some(
            div()
                .absolute()
                .left_0()
                .bottom(px(84.))
                .w_full()
                .flex()
                .justify_center()
                .child(motion::enter(bubble, ("toast", self.toast_epoch as usize))),
        )
    }

    /// The details of the selected wallpaper: its own column, or a drawer over the page.
    fn details_area(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.page != Page::Installed {
            return None;
        }
        let docked = self.settings.layout.docks_details();
        match self.selected {
            Some(index) if docked => Some(self.details(index, window, cx).into_any_element()),
            None if docked => Some(self.no_details().into_any_element()),
            Some(index) => {
                let drawer = div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .flex()
                    .occlude()
                    .shadow_lg()
                    .child(self.details(index, window, cx));
                Some(motion::slide_from_right(drawer, "details-drawer", theme::details_width()))
            }
            None => None,
        }
    }

    /// Keeps the focus somewhere useful: on the window at start and when the focused element
    /// disappears, and back where it was once a menu closes.
    fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = window.window_handle().window_id();
        if self.focus_window != Some(id) {
            self.focus_window = Some(id);
            window.focus(&self.root_focus, cx);
            cx.on_focus_lost(window, |this, window, cx| window.focus(&this.root_focus, cx)).detach();
        }
        let menu_open = self.popup.is_some() || self.show_logs;
        if menu_open && self.focus_before_popup.is_none() {
            self.focus_before_popup = Some(window.focused(cx));
        } else if !menu_open && let Some(Some(before)) = self.focus_before_popup.take() {
            window.focus(&before, cx);
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The palette for this frame. "System" follows the desktop, and the window redraws when it changes.
        let light = match self.settings.theme {
            ThemeMode::Light => true,
            ThemeMode::Dark => false,
            ThemeMode::System => matches!(window.appearance(), WindowAppearance::Light | WindowAppearance::VibrantLight),
        };
        theme::set_light(light);
        let layout = self.settings.layout;
        theme::set_nav_width(layout.nav_width(&theme::custom().sizes));
        motion::set_level(self.settings.motion.level(self.system_reduced_motion));
        self.watch_status(cx);
        self.keep_focus(window, cx);
        if !self.appearance_watched {
            self.appearance_watched = true;
            window.observe_window_appearance(|window, _| window.refresh()).detach();
        }
        let content = match self.page {
            Page::Installed => self.installed(window, cx).into_any_element(),
            Page::Workshop => self.workshop_page(window, cx).into_any_element(),
            Page::Playlists => self.playlists_page(window, cx),
            Page::Displays => self.displays_page(window, cx).into_any_element(),
            Page::Settings => self.settings_page(window, cx).into_any_element(),
        };
        let content = motion::enter(div().size_full().child(content), ("page", self.page as usize));
        let details = self.details_area(window, cx);
        let floating = layout == LayoutMode::Tabs;
        let status_bar = self.settings.show_status_bar.then(|| self.status_bar(floating, cx));
        let logs = self.show_logs.then(|| self.logs_modal(cx));
        // While a menu is open, a see-through layer under it catches the click that closes it.
        let backdrop = self.popup.is_some().then(|| {
            deferred(
                div()
                    .id("popup-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.popup = None;
                        cx.notify();
                    })),
            )
            .with_priority(1)
        });

        let root = div().size_full().relative().flex().flex_col();
        let root = if self.settings.background_gradient {
            root.bg(linear_gradient(
                160.,
                linear_color_stop(rgb(theme::glow()), 0.),
                linear_color_stop(rgb(theme::bg()), 0.55),
            ))
        } else {
            root.bg(rgb(theme::bg()))
        };
        root
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(Self::on_window_key))
            .text_color(rgb(theme::fg()))
            .text_sm()
            .children(floating.then(|| self.top_nav(window, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .flex()
                    .children((!floating).then(|| self.side_nav(layout == LayoutMode::Sidebar, cx)))
                    .child(div().flex_1().min_w_0().h_full().child(content))
                    .children(details),
            )
            .children(status_bar)
            .children(self.toast_view())
            .children(logs)
            .children(backdrop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_list_is_newest_first_unique_and_capped() {
        let mut recent = Vec::new();
        for key in 0..MAX_RECENT + 2 {
            remember(&mut recent, key.to_string());
        }
        assert_eq!(recent.len(), MAX_RECENT);
        assert_eq!(recent[0], (MAX_RECENT + 1).to_string());

        remember(&mut recent, "5".to_string());
        assert_eq!(recent[0], "5");
        assert_eq!(recent.iter().filter(|key| *key == "5").count(), 1);
        assert_eq!(recent.len(), MAX_RECENT);
    }
}
