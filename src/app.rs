//! The root view and the state shared by every screen.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui::{
    ScrollHandle,
    ClickEvent, Context, FocusHandle, IntoElement, Render, SharedString, Window, WindowAppearance, deferred, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgb,
};

use crate::{
    backend::Backend,
    config, library,
    system::{
        autostart, displays, meta,
        scan::{Scan, ScanItem},
        tray::{Tray, TrayState},
        workshop::{self, Query as WorkshopQuery},
    },
    theme,
    types::{
        Command, Compat, CompatRecord, Display, Filters, LibrarySort, Page, Playlist, PlaylistDraft, Running, Settings,
        DISCOVER_LIMIT, DISCOVER_SECTIONS, PAGE_SIZE, SectionState, TREND_DAYS, ThemeMode, Wallpaper, WallpaperMeta,
        WallpaperOverride, WorkshopMode, WorkshopSort, WorkshopState, find_section,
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
    /// The wallpaper whose Uninstall button was pressed once and now waits for a second press.
    pub(crate) uninstall_armed: Option<String>,
    pub(crate) library_sort: LibrarySort,
    pub(crate) sort_desc: bool,
    /// The menu that floats over the page (filters, sort, or an Apply monitor list).
    pub(crate) popup: Option<Popup>,
    /// Horizontal scroll position of each playlist's wallpaper row, by playlist position.
    pub(crate) playlist_scrolls: RefCell<Vec<ScrollHandle>>,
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
    pub(crate) settings_open: bool,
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
    /// Wallpapers played before the current one in this playlist run, for Previous.
    pub(crate) history: Vec<usize>,
    /// `None` when the desktop has no system tray.
    pub(crate) tray: Option<Tray>,
    pub(crate) workshop: WorkshopState,
    /// Scroll position of the Workshop page (the previews in view are what get drawn).
    pub(crate) workshop_scroll: ScrollHandle,
    /// Focus of the playlist name field and of the Workshop search field.
    pub(crate) name_focus: FocusHandle,
    pub(crate) search_focus: FocusHandle,
    /// Settings page: the window size being typed (saved with the check button), its box, and
    /// which of the collapsible rows are open.
    pub(crate) window_size_draft: String,
    pub(crate) window_size_focus: FocusHandle,
    /// Set once the window has been asked to tell us when the desktop theme changes.
    pub(crate) appearance_watched: bool,
    /// Displays page: the monitor whose details are open.
    pub(crate) display_open: Option<usize>,
    pub(crate) tray_expanded: bool,
    pub(crate) window_expanded: bool,
    pub(crate) backend: Backend,
    pub(crate) status: SharedString,
}

/// A dropdown that opens inside the details panel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DetailsMenu {
    Compat,
    Scaling,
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
}

/// The one menu that can float over the page at a time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    Filters,
    Sort,
    /// The monitor list behind the chevron of an Apply button.
    Apply(ApplyTarget),
    /// A drop-down of the Settings page.
    Setting(SettingMenu),
    /// The Edit / Delete menu behind the three dots of a playlist.
    Playlist(usize),
}

/// The drop-downs of the Settings page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingMenu {
    Fps,
    Scaling,
    Theme,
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

/// Picks a random item, avoiding the one that is playing when possible.
fn pick_other(items: &[usize], current: Option<usize>) -> usize {
    let pick = random_below(items.len());
    if Some(items[pick]) == current { items[(pick + 1) % items.len()] } else { items[pick] }
}

impl Shell {
    pub fn new(cx: &mut Context<Self>, tray: Option<Tray>) -> Self {
        let (library, real) = library::load();
        let (displays, displays_real) = displays::detect();
        Self {
            library,
            real,
            page: Page::Installed,
            filters: Filters::default(),
            selected: None,
            library_query: String::new(),
            library_applied: String::new(),
            search_epoch: 0,
            uninstall_armed: None,
            library_sort: LibrarySort::Name,
            sort_desc: false,
            popup: None,
            playlist_scrolls: RefCell::new(Vec::new()),
            meta_loading: false,
            show_logs: false,
            screens: Vec::new(),
            overrides: config::load("overrides.json"),
            compat: config::load("compatibility.json"),
            meta: HashMap::new(),
            menu: None,
            settings_open: true,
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
            history: Vec::new(),
            tray,
            workshop: WorkshopState::default(),
            workshop_scroll: ScrollHandle::new(),
            name_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            window_size_draft: Settings::load().window_size,
            window_size_focus: cx.focus_handle(),
            appearance_watched: false,
            display_open: None,
            tray_expanded: true,
            window_expanded: true,
            backend: Backend::default(),
            status: "No active wallpaper".into(),
        }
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

    /// Puts every preference back to its default. The Steam key and user stay, because they
    /// cannot be typed again from this page.
    pub(crate) fn reset_settings(&mut self) {
        let (steam_api_key, steam_user) = (self.settings.steam_api_key.clone(), self.settings.steam_user.clone());
        self.settings = Settings { steam_api_key, steam_user, ..Settings::default() };
        self.window_size_draft.clear();
        self.sync_autostart();
        self.commit_playback();
    }

    pub(crate) fn save_playlists(&self) {
        config::save("playlists.json", &self.playlists);
    }

    /// Reads the library again (after a download). Keeps the applied wallpaper if it is still there.
    pub(crate) fn refresh_library(&mut self) {
        let applied = self.active.map(|i| self.library[i].key());
        let (library, real) = library::load();
        self.library = library;
        self.real = real;
        self.selected = None;
        self.active = applied
            .as_ref()
            .and_then(|key| self.library.iter().position(|w| w.key() == *key));
        if applied.is_some() && self.active.is_none() {
            self.stop();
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

    /// Deletes an installed wallpaper's folder, after stopping it on every monitor.
    /// For a Workshop item that is still subscribed, Steam may download it again.
    pub(crate) fn uninstall(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(wallpaper) = self.library.get(index) else { return };
        let Some(dir) = wallpaper.dir.clone() else { return };
        // Only ever delete what really is a wallpaper folder.
        if !dir.join("project.json").is_file() {
            self.status = "Not removed: this folder has no project.json".into();
            return;
        }
        let key = wallpaper.key();
        let title = wallpaper.title.clone();
        let playing: Vec<String> =
            self.screens.iter().filter(|&&(_, w)| w == index).map(|(screen, _)| screen.clone()).collect();
        for screen in playing {
            self.stop_screen(&screen);
        }
        self.uninstall_armed = None;
        self.status = format!("Removing {title}...").into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let removed = cx
                .background_executor()
                .spawn(async move { std::fs::remove_dir_all(&dir).map_err(|error| error.to_string()) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match removed {
                    Ok(()) => {
                        // Library positions shift when one disappears, so follow the monitors by key.
                        let playing: Vec<(String, String)> = shell
                            .screens
                            .iter()
                            .filter_map(|(screen, i)| Some((screen.clone(), shell.library.get(*i)?.key())))
                            .collect();
                        shell.refresh_library();
                        shell.screens = playing
                            .into_iter()
                            .filter_map(|(screen, key)| {
                                Some((screen, shell.library.iter().position(|w| w.key() == key)?))
                            })
                            .collect();
                        shell.meta.remove(&key);
                        shell.refresh_active();
                        shell.status = format!("Removed {title}").into();
                    }
                    Err(error) => shell.status = format!("Could not remove {title}: {error}").into(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn steam_api_key(&self) -> String {
        if self.settings.steam_api_key.is_empty() {
            std::env::var("STEAM_API_KEY").unwrap_or_default()
        } else {
            self.settings.steam_api_key.clone()
        }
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
        let key = self.steam_api_key();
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
                .spawn(async move { workshop::search(&key, &query, &filters) })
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
        let key = self.steam_api_key();
        self.workshop.error = None;
        if key.is_empty() {
            self.workshop.error = Some(workshop::NO_KEY.to_string());
            return;
        }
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
            self.spawn_sections(vec![id], key.clone(), request, cx);
        }
        self.spawn_sections(others, key, request, cx);
        cx.notify();
    }

    /// Loads these sections one after the other and stores each as soon as it arrives.
    fn spawn_sections(&self, ids: Vec<&'static str>, key: String, request: u64, cx: &mut Context<Self>) {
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
                let (key, filters) = (key.clone(), filters.clone());
                let result = cx
                    .background_executor()
                    .spawn(async move { workshop::search(&key, &query, &filters) })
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

    /// Downloads an item with steamcmd in the background, then refreshes the library.
    pub(crate) fn download_workshop(&mut self, id: String, cx: &mut Context<Self>) {
        let user = self.settings.steam_user.clone();
        if user.is_empty() || self.workshop.downloading.is_some() {
            return;
        }
        self.workshop.downloading = Some(id.clone());
        self.workshop.notice = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { workshop::steamcmd_download(&user, &id) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.workshop.downloading = None;
                shell.workshop.notice = Some(match result {
                    Ok(()) => {
                        shell.refresh_library();
                        "Downloaded. It is now in Installed.".to_string()
                    }
                    Err(error) => error,
                });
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

    /// Starts, restarts or stops the renderers so they match `screens` and the current
    /// settings. Cheap when nothing changed, so call it after any change that affects playback.
    pub(crate) fn sync_renderers(&mut self) {
        let plan = self.audio_plan();
        if self.displays_real {
            let mut failed: Vec<String> = Vec::new();
            for (screen, wallpaper, silent) in &plan {
                let Some(dir) = self.library[*wallpaper].dir.clone() else { continue };
                let audio = self.overrides.get(&self.library[*wallpaper].key()).cloned().unwrap_or_default();
                let args = self.settings.renderer_args(&audio, *silent, screen);
                if let Err(error) = self.backend.ensure(screen, &dir, &args) {
                    self.status = format!("Could not start linux-wallpaperengine: {error}").into();
                    failed.push(screen.clone());
                }
            }
            self.screens.retain(|(screen, _)| !failed.contains(screen));
            let running: Vec<String> = plan.into_iter().map(|(screen, _, _)| screen).filter(|s| !failed.contains(s)).collect();
            self.backend.retain(&running);
        }
        self.refresh_active();
    }

    /// Selects a wallpaper for the details panel and reads what that costs a disk walk.
    pub(crate) fn select(&mut self, index: usize) {
        self.selected = Some(index);
        self.menu = None;
        self.popup = None;
        self.uninstall_armed = None;
        let wallpaper = &self.library[index];
        if let (Some(dir), false) = (wallpaper.dir.clone(), self.meta.contains_key(&wallpaper.key())) {
            let key = wallpaper.key();
            self.meta.insert(key, meta::read(&dir));
        }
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
            let stderr: Vec<String> =
                self.backend.log_lines_for(&screen).into_iter().filter(|l| l.is_error).map(|l| l.text).collect();
            let exited = self.backend.has_exited(&screen);
            if stderr.is_empty() && !exited {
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

    /// Tests every wallpaper that has no result yet. `retest` first forgets the automatic ones.
    pub(crate) fn start_scan(&mut self, retest: bool) {
        if self.scan.is_some() {
            return;
        }
        if retest {
            self.compat.retain(|_, record| record.manual);
        }
        let items: Vec<ScanItem> = self
            .library
            .iter()
            .filter(|w| !self.compat.contains_key(&w.key()))
            .filter_map(|w| Some(ScanItem { key: w.key(), title: w.title.clone(), dir: w.dir.clone()? }))
            .collect();
        self.scan_note = if !self.real {
            "No Steam library found, so there is nothing to scan.".into()
        } else if items.is_empty() {
            "Every wallpaper has been tested already.".into()
        } else {
            String::new()
        };
        if !items.is_empty() {
            self.scan = Some(Scan::start(items));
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
        self.screens.clear();
        self.sync_renderers();
        self.backend.retain(&[]);
        self.running = None;
        self.history.clear();
        self.status = "No active wallpaper".into();
    }

    /// Stops one monitor and leaves the others playing.
    pub(crate) fn stop_screen(&mut self, name: &str) {
        self.screens.retain(|(screen, _)| screen != name);
        if name == self.target_name() {
            self.running = None;
            self.history.clear();
        }
        self.sync_renderers();
        self.status = if self.screens.is_empty() {
            "No active wallpaper".into()
        } else {
            format!("Stopped {name}").into()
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
        if let Screens::One(display) = screens {
            self.set_target(display);
        }
        let all = screens == Screens::All;
        match target {
            ApplyTarget::Wallpaper(index) if all => self.apply_all(index),
            ApplyTarget::Wallpaper(index) => self.apply(index),
            ApplyTarget::Playlist(index) => self.start_playlist(index, all),
        }
    }

    fn assign(&mut self, names: Vec<String>, index: usize) {
        self.running = None;
        self.history.clear();
        for name in &names {
            self.screens.retain(|(screen, _)| screen != name);
            self.screens.push((name.clone(), index));
        }
        let title = self.library[index].title.clone();
        let simulated = !self.displays_real || self.library[index].dir.is_none();
        let place = if names.len() == 1 { names[0].clone() } else { format!("{} monitors", names.len()) };
        self.status = if simulated { format!("Simulated on {place}: {title}") } else { format!("{place}: {title}") }.into();
        let status = self.status.clone();
        self.sync_renderers();
        // `sync_renderers` replaces the status only when something failed to start.
        if !self.status.starts_with("Could not start") {
            self.status = status;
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

    pub(crate) fn start_playlist(&mut self, index: usize, all: bool) {
        let playlist = self.playlists[index].clone();
        let items = self.playlist_items(&playlist);
        if items.is_empty() {
            self.status = "None of this playlist's wallpapers are installed".into();
            return;
        }
        let first = if playlist.random { items[random_below(items.len())] } else { items[0] };
        if all {
            self.apply_all(first);
        } else {
            self.apply(first);
        }
        // `apply` ends any playlist, so mark this one as running only afterwards.
        if self.active == Some(first) {
            self.running = Some(Running { playlist: index, since: Instant::now(), all });
        }
    }

    /// Moves a rotating playlist to the next or previous wallpaper.
    pub(crate) fn step_playlist(&mut self, step: Step) {
        let Some(run) = self.running else { return };
        let Some(playlist) = self.playlists.get(run.playlist).cloned() else { return };
        let items = self.playlist_items(&playlist);
        if items.len() < 2 {
            self.running = Some(Running { since: Instant::now(), ..run });
            return;
        }
        // `apply` ends the playlist and clears the history, so work on a copy.
        let mut history = std::mem::take(&mut self.history);
        let position = items.iter().position(|&i| Some(i) == self.active);
        let next = match step {
            Step::Next => {
                history.extend(self.active);
                if playlist.random {
                    pick_other(&items, self.active)
                } else {
                    items[position.map_or(0, |p| p + 1) % items.len()]
                }
            }
            Step::Previous => match history.pop().filter(|i| items.contains(i)) {
                Some(previous) => previous,
                None if playlist.random => pick_other(&items, self.active),
                None => items[position.map_or(0, |p| p + items.len() - 1) % items.len()],
            },
        };
        if run.all {
            self.apply_all(next);
        } else {
            self.apply(next);
        }
        if self.active == Some(next) {
            history.drain(..history.len().saturating_sub(50));
            self.history = history;
            self.running = Some(Running { since: Instant::now(), ..run });
        }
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
        let Some(run) = self.running else { return };
        let Some(playlist) = self.playlists.get(run.playlist) else { return };
        if run.since.elapsed().as_secs() < u64::from(playlist.interval_secs) {
            return;
        }
        self.step_playlist(Step::Next);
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
        };
        if let Some(tray) = self.tray.as_mut() {
            tray.sync(state);
        }
    }

    /// Runs a tray command. `ShowWindow` and `Quit` are handled by `main`.
    pub(crate) fn run_command(&mut self, command: Command, cx: &mut Context<Self>) {
        match command {
            Command::PlayPlaylist(i) if i < self.playlists.len() => self.start_playlist(i, false),
            Command::Stop => self.stop(),
            Command::Next => self.step_playlist(Step::Next),
            Command::Previous => self.step_playlist(Step::Previous),
            _ => {}
        }
        self.sync_tray();
        cx.notify();
    }

    pub(crate) fn new_playlist(&mut self) {
        let name = format!("Playlist {}", self.playlists.len() + 1);
        self.draft = Some(PlaylistDraft { index: None, playlist: Playlist::new(name), error: None });
    }

    pub(crate) fn edit_playlist(&mut self, index: usize) {
        self.draft = Some(PlaylistDraft {
            index: Some(index),
            playlist: self.playlists[index].clone(),
            error: None,
        });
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
        let Some(draft) = self.draft.take() else { return };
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
        // Scroll positions are kept by playlist position, which just shifted.
        self.playlist_scrolls.borrow_mut().clear();
        self.save_playlists();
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
        if !self.appearance_watched {
            self.appearance_watched = true;
            window.observe_window_appearance(|window, _| window.refresh()).detach();
        }
        let content = match self.page {
            Page::Installed => self.installed(window, cx).into_any_element(),
            Page::Workshop => self.workshop_page(window, cx).into_any_element(),
            Page::Playlists => self.playlists_page(window, cx),
            Page::Displays => self.displays_page(cx).into_any_element(),
            Page::Settings => self.settings_page(window, cx).into_any_element(),
        };
        let details = self
            .selected
            .filter(|_| self.page == Page::Installed)
            .map(|index| self.details(index, cx));
        let status_bar = self.settings.show_status_bar.then(|| self.status_bar(cx));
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
            .text_color(rgb(theme::fg()))
            .text_sm()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(div().flex_1().min_w_0().h_full().child(content))
                    .children(details),
            )
            .children(status_bar)
            .children(logs)
            .children(backdrop)
    }
}
