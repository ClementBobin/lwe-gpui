//! The root view and the state shared by every screen.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui::{Context, FocusHandle, IntoElement, Render, SharedString, Window, div, prelude::*, rgb};

use crate::{
    backend::Backend,
    config, library,
    system::{
        displays,
        tray::{Tray, TrayState},
        workshop,
    },
    theme,
    types::{
        Command, Display, KindFilter, Page, Playlist, PlaylistDraft, Running, Settings, Wallpaper,
        WorkshopState,
    },
};

pub struct Shell {
    pub(crate) library: Vec<Wallpaper>,
    /// False when the library is made of placeholders.
    pub(crate) real: bool,
    pub(crate) page: Page,
    pub(crate) filter: KindFilter,
    pub(crate) selected: Option<usize>,
    /// Wallpaper currently applied, and the monitor it is on.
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
    /// Focus of the playlist name field and of the Workshop search field.
    pub(crate) name_focus: FocusHandle,
    pub(crate) search_focus: FocusHandle,
    pub(crate) backend: Backend,
    pub(crate) status: SharedString,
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
            filter: KindFilter::All,
            selected: None,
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
            name_focus: cx.focus_handle(),
            search_focus: cx.focus_handle(),
            backend: Backend::default(),
            status: "No active wallpaper".into(),
        }
    }

    pub(crate) fn save_settings(&self) {
        self.settings.save();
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

    fn steam_api_key(&self) -> String {
        if self.settings.steam_api_key.is_empty() {
            std::env::var("STEAM_API_KEY").unwrap_or_default()
        } else {
            self.settings.steam_api_key.clone()
        }
    }

    /// Searches the Workshop in the background and shows the result when it arrives.
    pub(crate) fn fetch_workshop(&mut self, cx: &mut Context<Self>) {
        let key = self.steam_api_key();
        let sort = self.workshop.sort;
        let query = self.workshop.query.clone();
        self.workshop.loaded = true;
        self.workshop.loading = true;
        self.workshop.error = None;
        self.workshop.selected = None;
        self.workshop.request += 1;
        let request = self.workshop.request;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { workshop::search(&key, sort, &query) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.workshop.request != request {
                    return;
                }
                shell.workshop.loading = false;
                match result {
                    Ok(items) => shell.workshop.items = items,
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
        self.active_display = self.active_display.filter(|&i| i < self.displays.len());
    }

    pub(crate) fn target_name(&self) -> String {
        self.displays[self.target.min(self.displays.len() - 1)].name.clone()
    }

    /// Stops the renderer. This also ends any running playlist.
    pub fn stop(&mut self) {
        self.backend.stop();
        self.active = None;
        self.active_display = None;
        self.running = None;
        self.history.clear();
        self.status = "No active wallpaper".into();
    }

    /// Applies a wallpaper to the target monitor. Simulated when the monitors or the
    /// wallpaper are not real (placeholders).
    pub fn apply(&mut self, index: usize) {
        self.stop();
        let target = self.target.min(self.displays.len() - 1);
        let screen = self.displays[target].name.clone();
        let title = self.library[index].title.clone();

        match (self.displays_real, self.library[index].dir.clone()) {
            (true, Some(dir)) => {
                match self.backend.start(&screen, &dir, &self.settings.renderer_args()) {
                    Ok(()) => {
                        self.active = Some(index);
                        self.active_display = Some(target);
                        self.status = format!("{screen}: {title}").into();
                    }
                    Err(error) => {
                        self.status = format!("Could not start linux-wallpaperengine: {error}").into();
                    }
                }
            }
            _ => {
                self.active = Some(index);
                self.active_display = Some(target);
                self.status = format!("Simulated on {screen}: {title}").into();
            }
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

    pub(crate) fn start_playlist(&mut self, index: usize) {
        let playlist = self.playlists[index].clone();
        let items = self.playlist_items(&playlist);
        if items.is_empty() {
            self.status = "None of this playlist's wallpapers are installed".into();
            return;
        }
        let first = if playlist.random { items[random_below(items.len())] } else { items[0] };
        self.apply(first);
        // `apply` ends any playlist, so mark this one as running only afterwards.
        if self.active == Some(first) {
            self.running = Some(Running { playlist: index, since: Instant::now() });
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
        self.apply(next);
        if self.active == Some(next) {
            history.drain(..history.len().saturating_sub(50));
            self.history = history;
            self.running = Some(Running { since: Instant::now(), ..run });
        }
    }

    /// Called once a second: updates the tray and moves on when the interval is over.
    pub(crate) fn tick(&mut self, cx: &mut Context<Self>) {
        self.sync_tray();
        let Some(run) = self.running else { return };
        let Some(playlist) = self.playlists.get(run.playlist) else { return };
        if run.since.elapsed().as_secs() < u64::from(playlist.interval_secs) {
            return;
        }
        self.step_playlist(Step::Next);
        cx.notify();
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
            Command::PlayPlaylist(i) if i < self.playlists.len() => self.start_playlist(i),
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
        self.save_playlists();
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.page {
            Page::Installed => self.installed(window, cx).into_any_element(),
            Page::Workshop => self.workshop_page(window, cx).into_any_element(),
            Page::Playlists => self.playlists_page(window, cx),
            Page::Displays => self.displays_page(cx).into_any_element(),
            Page::Settings => self.settings_page(cx).into_any_element(),
        };
        let details = self
            .selected
            .filter(|_| self.page == Page::Installed)
            .map(|index| self.details(index, cx));
        let status_bar = self.settings.show_status_bar.then(|| self.status_bar());

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::FG))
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
    }
}
