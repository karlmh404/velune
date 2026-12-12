use slint::Model;
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use velune::audio::{Player, queue::Queue};

slint::include_modules!();

fn format_time(position: Duration) -> String {
    let seconds = position.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn main() -> Result<(), slint::PlatformError> {
    let app = MainWindow::new()?;

    {
        let ui = app.as_weak();

        app.on_select_track(move |path| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            if app.get_connecting() && app.get_pending_path() == path {
                app.invoke_cancel_pending();
                return;
            }

            if true && app.get_has_track() && app.get_file_path() == path {
                app.invoke_toggle_playback();
                return;
            }

            app.invoke_open_file(path);
        });
    }

    app.window()
        .set_size(slint::LogicalSize::new(1100.0, 680.0));

    {
        let ui = app.as_weak();

        app.on_register_media(move |id| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            match velune::providers::resolver::register(id.trim()) {
                Ok(()) => {
                    app.set_media_registration_status(
                        "Track registered. Search for it in Explore.".into(),
                    );
                    app.set_media_id("".into());
                }
                Err(error) => {
                    app.set_media_registration_status(error.to_string().into());
                }
            }
        });
    }

    let history = Rc::new(RefCell::new(velune::library::history::History::load()));

    refresh_history(&app, &history.borrow());

    {
        let history = history.clone();
        let ui = app.as_weak();

        app.on_record_history(move || {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let path = app.get_file_path().to_string();

            if path.is_empty() || !app.get_has_track() {
                return;
            }

            let mut history = history.borrow_mut();

            history.record(velune::library::favorites::Favorite {
                path,
                title: app.get_track_title().to_string(),
                artist: app.get_track_artist().to_string(),
                album: String::new(),
                duration: app.get_duration_label().to_string(),
            });

            if let Err(error) = history.save() {
                eprintln!("History: {error}");
            }

            refresh_history(&app, &history);
        });
    }

    {
        let history = history.clone();
        let ui = app.as_weak();

        app.on_clear_history(move || {
            let mut history = history.borrow_mut();
            history.clear();

            if let Err(error) = history.save() {
                eprintln!("History: {error}");
            }

            if let Some(app) = ui.upgrade() {
                refresh_history(&app, &history);
            }
        });
    }

    let favorites = Rc::new(RefCell::new(velune::library::favorites::Favorites::load()));

    refresh_favorites(&app, &favorites.borrow());

    {
        let favorites = favorites.clone();
        let ui = app.as_weak();

        app.on_toggle_favorite(move |path| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let track = app
                .get_online_tracks()
                .iter()
                .chain(app.get_tracks().iter())
                .chain(app.get_favorite_tracks().iter())
                .chain(app.get_recent_tracks().iter())
                .find(|row| row.path == path);

            let Some(track) = track else {
                return;
            };

            let mut favorites = favorites.borrow_mut();

            favorites.toggle(velune::library::favorites::Favorite {
                path: track.path.to_string(),
                title: track.title.to_string(),
                artist: track.artist.to_string(),
                album: track.album.to_string(),
                duration: track.duration.to_string(),
            });

            if let Err(error) = favorites.save() {
                app.set_status(error.to_string().into());
            }

            refresh_favorites(&app, &favorites);
        });
    }

    let player = Rc::new(RefCell::new(None::<Player>));
    let timer = Rc::new(Timer::default());
    let playback_generation = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));

    {
        let generation = playback_generation.clone();
        let ui = app.as_weak();

        app.on_cancel_pending(move || {
            generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

            velune::audio::prepared::invalidate();

            if let Some(app) = ui.upgrade() {
                app.set_connecting(false);
                app.set_pending_path("".into());
                app.set_pending_title("".into());
                app.set_playback_error("".into());

                app.set_status(
                    if app.get_playing() {
                        "Playing"
                    } else if app.get_has_track() {
                        "Paused"
                    } else {
                        "Stopped"
                    }
                    .into(),
                );
            }
        });
    }

    let queue = Rc::new(RefCell::new(Queue::default()));

    {
        let queue = queue.clone();

        app.on_prepare_next(move || {
            let next = queue.borrow().peek_next();

            if let Some(path) = next {
                if let Some(id) = path.to_string_lossy().strip_prefix("ytm:song:") {
                    velune::audio::prepared::prepare(id.to_owned());
                }
            }
        });
    }

    let queue_navigation = Rc::new(std::cell::Cell::new(false));

    let online_queue = Rc::new(RefCell::new(Vec::<LibraryTrack>::new()));

    let playlists = Rc::new(RefCell::new(velune::library::playlists::Playlists::load()));

    refresh_playlists(&app, &playlists.borrow());

    {
        let playlists = playlists.clone();
        let ui = app.as_weak();

        app.on_create_playlist(move |name| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let mut store = playlists.borrow_mut();

            if store.create(name.as_str()) {
                app.set_playlist_index(store.items.len() as i32 - 1);
                app.set_playlist_name("".into());

                persist_playlists(&app, &store);
            } else {
                app.set_playlist_status("Choose a unique playlist name".into());
            }
        });
    }

    {
        let playlists = playlists.clone();
        let ui = app.as_weak();

        app.on_open_playlist(move |index| {
            if let Some(app) = ui.upgrade() {
                app.set_playlist_index(index);
                refresh_playlists(&app, &playlists.borrow());
            }
        });
    }

    {
        let playlists = playlists.clone();
        let ui = app.as_weak();

        app.on_add_to_playlist(move || {
            let Some(app) = ui.upgrade() else {
                return;
            };

            if !app.get_has_track() {
                return;
            }

            let index = app.get_playlist_index();

            if index < 0 {
                return;
            }

            let track = velune::library::favorites::Favorite {
                path: app.get_file_path().to_string(),
                title: app.get_track_title().to_string(),
                artist: app.get_track_artist().to_string(),
                album: String::new(),
                duration: app.get_duration_label().to_string(),
            };

            let mut store = playlists.borrow_mut();

            if store.add(index as usize, track) {
                persist_playlists(&app, &store);
            } else {
                app.set_playlist_status("Track already saved".into());
            }
        });
    }

    {
        let playlists = playlists.clone();
        let ui = app.as_weak();

        app.on_remove_playlist_track(move |index| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let selected = app.get_playlist_index();

            if selected < 0 || index < 0 {
                return;
            }

            let mut store = playlists.borrow_mut();

            if store.remove(selected as usize, index as usize) {
                persist_playlists(&app, &store);
            }
        });
    }

    {
        let queue = queue.clone();
        let online_queue = online_queue.clone();
        let navigation = queue_navigation.clone();
        let ui = app.as_weak();

        app.on_play_playlist(move |index| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            if index < 0 {
                return;
            }

            let model = app.get_playlist_tracks();

            let Some(selected) = model.row_data(index as usize) else {
                return;
            };

            if !selected.playable {
                return;
            }

            let rows = model.iter().filter(|row| row.playable).collect::<Vec<_>>();

            let Some(position) = rows.iter().position(|row| row.path == selected.path) else {
                return;
            };

            let paths = rows.iter().map(|row| row.path.as_str().into()).collect();

            queue.borrow_mut().replace(paths, position);
            *online_queue.borrow_mut() = rows;

            velune::audio::prepared::invalidate();

            navigation.set(true);
            app.invoke_open_file(selected.path);
            navigation.set(false);
            app.invoke_refresh_queue();
        });
    }

    {
        let queue = queue.clone();
        let online_queue = online_queue.clone();
        let ui = app.as_weak();

        app.on_refresh_queue(move || {
            if let Some(app) = ui.upgrade() {
                refresh_queue(&app, &queue.borrow(), &online_queue.borrow());
            }
        });
    }

    {
        let queue = queue.clone();
        let navigation = queue_navigation.clone();
        let ui = app.as_weak();

        app.on_queue_play(move |index| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            if index < 0 {
                return;
            }

            let path = queue.borrow_mut().select(index as usize);

            if let Some(path) = path {
                navigation.set(true);
                app.invoke_open_file(path.to_string_lossy().as_ref().into());
                navigation.set(false);
                app.invoke_refresh_queue();
            }
        });
    }

    {
        let queue = queue.clone();
        let ui = app.as_weak();

        app.on_queue_remove(move |index| {
            if index >= 0 && queue.borrow_mut().remove(index as usize) {
                velune::audio::prepared::invalidate();

                if let Some(app) = ui.upgrade() {
                    app.invoke_refresh_queue();
                }
            }
        });
    }

    {
        let queue = queue.clone();
        let ui = app.as_weak();

        app.on_queue_move(move |from, to| {
            if from >= 0 && to >= 0 && queue.borrow_mut().move_item(from as usize, to as usize) {
                velune::audio::prepared::invalidate();

                if let Some(app) = ui.upgrade() {
                    app.invoke_refresh_queue();
                }
            }
        });
    }

    let search_timer = Rc::new(Timer::default());
    let artwork_generation = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));

    let catalog_history = Rc::new(RefCell::new(Vec::<(
        String,
        String,
        String,
        slint::Image,
        bool,
        bool,
        Vec<LibraryTrack>,
    )>::new()));

    {
        let timer = search_timer.clone();
        let ui = app.as_weak();

        app.on_schedule_search(move || {
            let ui = ui.clone();

            timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(350),
                move || {
                    if let Some(app) = ui.upgrade()
                        && app.get_page() == 3
                    {
                        app.invoke_online_search(app.get_search());
                    }
                },
            );
        });
    }

    {
        let ui = app.as_weak();

        let generation = artwork_generation.clone();

        let history = catalog_history.clone();

        app.on_online_search(move |query| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let query = query.trim().to_owned();

            if app.get_catalog_open() {
                generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

                history.borrow_mut().clear();
                app.set_catalog_open(false);
                app.set_catalog_loading(false);
                app.set_online_tracks(slint::ModelRc::default());
                refresh_favorite_flags(&app);
            }

            if query.is_empty() {
                generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                app.set_online_tracks(slint::ModelRc::default());
                refresh_favorite_flags(&app);
                app.set_online_status("Search for music".into());
                return;
            }

            if app.get_online_loading() {
                return;
            }

            let generation_id = generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;

            let generation = generation.clone();

            let category = app.get_search_category();

            app.set_online_loading(true);
            app.set_online_status("Searching...".into());

            let ui = app.as_weak();

            std::thread::spawn(move || {
                let result = (|| -> Result<Vec<_>, Box<dyn std::error::Error>> {
                    if category == 3 {
                        let mut client = velune::net::Client::new()?;

                        let tracks =
                            velune::providers::audius::AudiusProvider::search(&mut client, &query)?;

                        return Ok(tracks
                            .into_iter()
                            .map(|track| {
                                (
                                    track.title,
                                    track.artist,
                                    format_time(Duration::from_secs(
                                        track.duration_secs.unwrap_or(0),
                                    )),
                                    format!("audius:{}", track.id),
                                    String::new(),
                                    true,
                                )
                            })
                            .collect());
                    }

                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;

                    let tracks = runtime.block_on(async {
                        tokio::time::timeout(
                            Duration::from_secs(25),
                            velune::providers::catalog::search(&query, category),
                        )
                        .await?
                    })?;

                    Ok(tracks
                        .into_iter()
                        .map(|track| {
                            (
                                track.title,
                                track.subtitle,
                                track.detail,
                                format!("ytm:{}:{}", track.kind, track.id),
                                track.artwork,
                                track.kind == "song"
                                    && velune::providers::resolver::valid_id(&track.id),
                            )
                        })
                        .collect())
                })()
                .map_err(|error| error.to_string());

                let _ = ui.upgrade_in_event_loop(move |app| {
                    app.set_online_loading(false);

                    if generation.load(std::sync::atomic::Ordering::Relaxed) != generation_id {
                        return;
                    }

                    if app.get_search_category() != category
                        || app.get_search().as_str().trim() != query
                    {
                        app.invoke_online_search(app.get_search());
                        return;
                    }

                    match result {
                        Ok(tracks) => {
                            let count = tracks.len();

                            let artwork_jobs = tracks
                                .iter()
                                .enumerate()
                                .map(|(i, item)| (i, item.3.clone(), item.4.clone()))
                                .collect::<Vec<_>>();

                            let rows = tracks
                                .into_iter()
                                .map(|(title, artist, detail, path, _, playable)| LibraryTrack {
                                    title: title.into(),
                                    artist: artist.into(),
                                    album: "".into(),
                                    duration: detail.into(),
                                    path: path.into(),
                                    artwork: slint::Image::default(),
                                    has_artwork: false,
                                    playable,
                                })
                                .collect::<Vec<_>>();

                            app.set_online_tracks(slint::ModelRc::new(slint::VecModel::from(rows)));
                            refresh_favorite_flags(&app);

                            warm_idle_track(&app, app.get_online_tracks());

                            load_online_artwork(
                                &app,
                                artwork_jobs,
                                generation.clone(),
                                generation_id,
                            );

                            let source = if category == 3 {
                                "Audius"
                            } else {
                                "YouTube Music"
                            };

                            app.set_online_status(format!("{count} results · {source}").into());
                        }
                        Err(error) => {
                            app.set_online_status(error.into());
                        }
                    }
                });
            });
        });
    }

    {
        let history = catalog_history.clone();
        let generation = artwork_generation.clone();
        let ui = app.as_weak();

        app.on_browse_catalog(move |path| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            if app.get_catalog_loading() || app.get_online_loading() {
                return;
            }

            let Some(item) = path.as_str().strip_prefix("ytm:") else {
                return;
            };

            let Some((kind, id)) = item.split_once(':') else {
                return;
            };

            if !matches!(kind, "album" | "artist")
                || id.is_empty()
                || id.len() > 128
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return;
            }

            let Some(selected) = app.get_online_tracks().iter().find(|row| row.path == path) else {
                return;
            };

            let rows = app.get_online_tracks().iter().collect::<Vec<_>>();

            {
                let mut history = history.borrow_mut();

                if history.len() >= 4 {
                    history.remove(0);
                }

                history.push((
                    app.get_catalog_title().to_string(),
                    app.get_catalog_subtitle().to_string(),
                    app.get_catalog_description().to_string(),
                    app.get_catalog_cover(),
                    app.get_catalog_has_cover(),
                    app.get_catalog_open(),
                    rows,
                ));
            }

            app.set_catalog_open(true);
            app.set_catalog_loading(true);
            app.set_catalog_title(selected.title.clone());
            app.set_catalog_subtitle(selected.artist.clone());
            app.set_catalog_description("".into());
            app.set_catalog_cover(selected.artwork);
            app.set_catalog_has_cover(selected.has_artwork);
            app.set_online_tracks(slint::ModelRc::default());
            refresh_favorite_flags(&app);
            app.set_online_status("Loading...".into());

            let request = generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;

            let generation = generation.clone();
            let kind = kind.to_owned();
            let id = id.to_owned();
            let subtitle = selected.artist.to_string();
            let ui = app.as_weak();

            std::thread::spawn(move || {
                let result = (|| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;

                    runtime.block_on(async {
                        tokio::time::timeout(
                            Duration::from_secs(25),
                            velune::providers::catalog::browse(&kind, &id, &subtitle),
                        )
                        .await
                        .map_err(|e| e.to_string())?
                        .map_err(|e| e.to_string())
                    })
                })();

                let _ = ui.upgrade_in_event_loop(move |app| {
                    if generation.load(std::sync::atomic::Ordering::Relaxed) != request {
                        return;
                    }

                    app.set_catalog_loading(false);

                    match result {
                        Ok(page) => {
                            app.set_catalog_title(page.title.into());
                            app.set_catalog_subtitle(page.subtitle.into());
                            app.set_catalog_description(page.description.into());

                            let mut jobs = Vec::new();
                            let mut rows = Vec::new();

                            for item in page.items.into_iter().take(100) {
                                let path = format!("ytm:{}:{}", item.kind, item.id);

                                let playable = item.kind == "song"
                                    && velune::providers::resolver::valid_id(&item.id);

                                jobs.push((rows.len(), path.clone(), item.artwork));

                                rows.push(LibraryTrack {
                                    title: item.title.into(),
                                    artist: item.subtitle.into(),
                                    album: "".into(),
                                    duration: item.detail.into(),
                                    path: path.into(),
                                    artwork: slint::Image::default(),
                                    has_artwork: false,
                                    playable,
                                });
                            }

                            app.set_online_status(format!("{} items", rows.len()).into());

                            app.set_online_tracks(slint::ModelRc::new(slint::VecModel::from(rows)));
                            refresh_favorite_flags(&app);

                            load_online_artwork(&app, jobs, generation.clone(), request);
                        }

                        Err(error) => {
                            app.set_online_status(error.into());
                        }
                    }
                });
            });
        });
    }

    {
        let history = catalog_history.clone();
        let generation = artwork_generation.clone();
        let ui = app.as_weak();

        app.on_catalog_back(move || {
            let Some(app) = ui.upgrade() else {
                return;
            };

            generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

            app.set_catalog_loading(false);

            if let Some((title, subtitle, description, cover, has_cover, opened, rows)) =
                history.borrow_mut().pop()
            {
                app.set_catalog_title(title.into());
                app.set_catalog_subtitle(subtitle.into());
                app.set_catalog_description(description.into());
                app.set_catalog_cover(cover);
                app.set_catalog_has_cover(has_cover);
                app.set_catalog_open(opened);

                app.set_online_status(format!("{} items", rows.len()).into());

                app.set_online_tracks(slint::ModelRc::new(slint::VecModel::from(rows)));
                refresh_favorite_flags(&app);
            } else {
                app.set_catalog_open(false);
                app.invoke_online_search(app.get_search());
            }
        });
    }

    let library = std::sync::Arc::new(std::sync::Mutex::new(Vec::<velune::library::Song>::new()));

    {
        let library = library.clone();
        let ui = app.as_weak();

        app.on_search_changed(move |query| {
            if let Some(app) = ui.upgrade() {
                filter_library(&app, &library.lock().unwrap(), query.as_str());
            }
        });
    }

    {
        let player = player.clone();
        let timer = timer.clone();
        let ui = app.as_weak();

        let queue = queue.clone();
        let queue_navigation = queue_navigation.clone();
        let online_queue = online_queue.clone();

        let playback_generation = playback_generation.clone();

        app.on_open_file(move |path| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let path = path.trim();

            if path.starts_with("ytm:album:") || path.starts_with("ytm:artist:") {
                app.invoke_browse_catalog(path.into());
                return;
            }

            if app.get_connecting() && app.get_pending_path().as_str() == path {
                return;
            }

            app.set_playback_error("".into());
            app.set_pending_path("".into());
            app.set_pending_title("".into());

            playback_generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

            app.set_connecting(false);

            if let Some(id) = path.strip_prefix("ytm:song:")
                && velune::providers::resolver::valid_id(id)
            {
                let from_queue = queue_navigation.replace(false);

                let rows = if from_queue {
                    online_queue.borrow().clone()
                } else {
                    (if app.get_page() == 4 {
                        app.get_favorite_tracks()
                    } else if app.get_page() == 0 {
                        app.get_recent_tracks()
                    } else {
                        app.get_online_tracks()
                    })
                    .iter()
                    .filter(|row| {
                        row.path
                            .as_str()
                            .strip_prefix("ytm:song:")
                            .is_some_and(velune::providers::resolver::valid_id)
                    })
                    .collect::<Vec<_>>()
                };

                let selected = rows.iter().find(|row| row.path.as_str() == path).cloned();

                if let Some(track) = selected {
                    if !from_queue {
                        let paths = rows
                            .iter()
                            .map(|row| row.path.as_str().into())
                            .collect::<Vec<std::path::PathBuf>>();

                        let index = rows
                            .iter()
                            .position(|row| row.path.as_str() == path)
                            .unwrap_or(0);

                        queue.borrow_mut().replace(paths, index);
                        *online_queue.borrow_mut() = rows;
                    }

                    app.set_pending_path(path.into());
                    app.set_pending_title(track.title.clone());
                    app.set_connecting(true);
                    app.set_online_status("Connecting...".into());

                    let id = id.to_owned();
                    let path = path.to_owned();
                    let title = track.title.to_string();
                    let artist = track.artist.to_string();
                    let ui = app.as_weak();

                    let generation = playback_generation.clone();
                    let request = generation.load(std::sync::atomic::Ordering::Relaxed);

                    std::thread::spawn(move || {
                        if generation.load(std::sync::atomic::Ordering::Relaxed) != request {
                            return;
                        }

                        let result = velune::providers::resolver::resolve(&id);

                        let _ = ui.upgrade_in_event_loop(move |app| {
                            if generation.load(std::sync::atomic::Ordering::Relaxed) != request {
                                return;
                            }

                            match result {
                                Ok(url) => {
                                    app.invoke_resolved_stream(
                                        url.into(),
                                        path.into(),
                                        title.into(),
                                        artist.into(),
                                    );
                                }
                                Err(error) => {
                                    app.set_connecting(false);
                                    app.set_online_status(error.to_string().into());
                                    app.invoke_stop_playback();
                                    app.set_playback_error(error.to_string().into());
                                }
                            }
                        });
                    });
                }

                return;
            }

            if path.starts_with("ytm:") {
                app.set_online_status("Native playback is unavailable for this item".into());
                return;
            }

            if let Some(id) = path.strip_prefix("audius:") {
                let from_queue = queue_navigation.replace(false);

                let Some(url) = velune::providers::audius::AudiusProvider::stream_url(id) else {
                    app.set_online_status("Invalid track".into());
                    return;
                };

                let rows = if from_queue {
                    online_queue.borrow().clone()
                } else {
                    (if app.get_page() == 4 {
                        app.get_favorite_tracks()
                    } else if app.get_page() == 0 {
                        app.get_recent_tracks()
                    } else {
                        app.get_online_tracks()
                    })
                    .iter()
                    .collect::<Vec<_>>()
                };

                let Some(track) = rows
                    .iter()
                    .find(|track| track.path.as_str() == path)
                    .cloned()
                else {
                    return;
                };

                if !from_queue {
                    let paths = rows
                        .iter()
                        .map(|row| row.path.as_str().into())
                        .collect::<Vec<std::path::PathBuf>>();

                    let index = rows
                        .iter()
                        .position(|row| row.path.as_str() == path)
                        .unwrap_or(0);

                    queue.borrow_mut().replace(paths, index);
                    *online_queue.borrow_mut() = rows;
                }

                app.set_pending_path(path.into());
                app.set_pending_title(track.title.clone());
                app.set_connecting(true);
                app.set_online_status("Connecting...".into());

                app.invoke_resolved_stream(url.into(), path.into(), track.title, track.artist);

                return;
            }

            if !Path::new(path).is_file() {
                app.set_status("File not found".into());
                return;
            }

            let from_queue = queue_navigation.replace(false);

            let result = (|| {
                let mut state = player.borrow_mut();

                if let Some(current) = state.as_ref() {
                    current.play(path)?;
                } else {
                    let next = Player::new()?;
                    next.volume(app.get_volume() / 100.0);
                    next.play(path)?;
                    *state = Some(next);
                }

                Ok::<Duration, Box<dyn std::error::Error>>(
                    state
                        .as_ref()
                        .and_then(Player::duration)
                        .unwrap_or_default(),
                )
            })();

            match result {
                Ok(duration) => {
                    if !from_queue {
                        let tracks: Vec<std::path::PathBuf> = app
                            .get_tracks()
                            .iter()
                            .map(|track| track.path.as_str().into())
                            .collect();

                        let selected = tracks.iter().position(|track| track == Path::new(path));

                        if let Some(index) = selected {
                            queue.borrow_mut().replace(tracks, index);
                        } else {
                            queue.borrow_mut().replace(vec![path.into()], 0);
                        }
                    }

                    app.set_file_path(path.into());
                    app.set_position(0.0);
                    app.set_duration_secs(duration.as_secs_f32());
                    app.set_duration_label(format_time(duration).into());

                    app.set_track_title(
                        Path::new(path)
                            .file_stem()
                            .and_then(|name| name.to_str())
                            .unwrap_or("Unknown track")
                            .into(),
                    );

                    app.set_track_artist("".into());
                    app.set_has_cover(false);
                    app.set_track_cover(slint::Image::default());

                    load_track_details(&app, path.to_owned());
                    app.set_elapsed("0:00".into());
                    app.set_status("Playing".into());
                    app.set_has_track(true);
                    if !app.get_has_cover() {
                        if let Some(cover) = cached_track_image(app.get_file_path().as_str()) {
                            app.set_track_cover(cover);
                            app.set_has_cover(true);
                        }
                    }
                    app.invoke_record_history();
                    app.invoke_refresh_queue();
                    app.set_playing(true);

                    start_timer(&timer, &player, &app);
                }
                Err(error) => {
                    app.set_status(error.to_string().into());
                }
            }
        });
    }

    {
        let player = player.clone();
        let timer = timer.clone();
        let ui = app.as_weak();

        app.on_toggle_playback(move || {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let state = player.borrow();

            if let Some(current) = state.as_ref() {
                if current.is_paused() {
                    current.resume();
                    app.set_playing(true);
                    app.set_status("Playing".into());
                    start_timer(&timer, &player, &app);
                } else {
                    current.pause();
                    timer.stop();
                    app.set_playing(false);
                    app.set_status("Paused".into());
                }
            }
        });
    }

    {
        let player = player.clone();
        let timer = timer.clone();
        let ui = app.as_weak();

        let playback_generation = playback_generation.clone();

        app.on_stop_playback(move || {
            velune::audio::prepared::invalidate();
            playback_generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

            if let Some(app) = ui.upgrade() {
                app.set_connecting(false);
                app.set_pending_path("".into());
                app.set_pending_title("".into());
            }

            timer.stop();

            if let Some(current) = player.borrow_mut().take() {
                current.stop();
            }

            if let Some(app) = ui.upgrade() {
                app.set_playing(false);
                app.set_has_track(false);
                app.set_elapsed("0:00".into());
                app.set_position(0.0);
                app.set_duration_secs(0.0);
                app.set_duration_label("0:00".into());
                app.set_status("Stopped".into());
                app.set_track_title("Nothing playing".into());
                app.set_track_artist("".into());
                app.set_has_cover(false);
                app.set_track_cover(slint::Image::default());
                app.set_file_path("".into());
            }
        });
    }

    {
        let player = player.clone();

        app.on_volume_changed(move |volume| {
            if let Some(current) = player.borrow().as_ref() {
                current.volume(volume / 100.0);
            }
        });
    }

    {
        let player = player.clone();
        let ui = app.as_weak();

        app.on_seek_by(move |seconds| {
            let state = player.borrow();

            if let Some(current) = state.as_ref() {
                let position = current.position();
                let offset = Duration::from_secs(seconds.unsigned_abs() as u64);

                let target = if seconds < 0 {
                    position.saturating_sub(offset)
                } else {
                    position.saturating_add(offset)
                };

                if let Some(app) = ui.upgrade() {
                    match current.seek(target) {
                        Ok(()) => {
                            app.set_position(target.as_secs_f32());
                            app.set_elapsed(format_time(target).into());
                        }
                        Err(error) => {
                            app.set_status(error.to_string().into());
                        }
                    }
                }
            }
        });
    }

    {
        let player = player.clone();
        let ui = app.as_weak();

        app.on_seek_to(move |seconds| {
            let state = player.borrow();

            if let Some(current) = state.as_ref()
                && let Some(app) = ui.upgrade()
            {
                let target = Duration::from_secs_f32(seconds.max(0.0));

                match current.seek(target) {
                    Ok(()) => {
                        app.set_position(target.as_secs_f32());
                        app.set_elapsed(format_time(target).into());
                    }
                    Err(error) => {
                        app.set_status(error.to_string().into());
                    }
                }
            }
        });
    }

    {
        let queue = queue.clone();

        app.on_shuffle_changed(move |enabled| {
            velune::audio::prepared::invalidate();
            queue.borrow_mut().set_shuffle(enabled);
        });
    }

    {
        let queue = queue.clone();

        app.on_repeat_changed(move |enabled| {
            velune::audio::prepared::invalidate();
            queue.borrow_mut().set_repeat(enabled);
        });
    }

    {
        let queue = queue.clone();
        let navigation = queue_navigation.clone();
        let ui = app.as_weak();

        app.on_next_track(move || {
            if ui.upgrade().is_some_and(|app| app.get_connecting()) {
                return;
            }

            let next = queue.borrow_mut().advance();

            if let Some(app) = ui.upgrade() {
                if let Some(path) = next {
                    navigation.set(true);
                    app.invoke_open_file(path.to_string_lossy().as_ref().into());
                    navigation.set(false);
                } else {
                    app.invoke_stop_playback();
                }
            }
        });
    }

    {
        let queue = queue.clone();
        let navigation = queue_navigation.clone();
        let ui = app.as_weak();

        app.on_previous_track(move || {
            if ui.upgrade().is_some_and(|app| app.get_connecting()) {
                return;
            }

            let previous = queue.borrow_mut().previous();

            if let Some(path) = previous
                && let Some(app) = ui.upgrade()
            {
                navigation.set(true);
                app.invoke_open_file(path.to_string_lossy().as_ref().into());
                navigation.set(false);
            }
        });
    }

    {
        let player = player.clone();
        let timer = timer.clone();
        let ui = app.as_weak();

        let playback_generation = playback_generation.clone();

        app.on_resolved_stream(move |url, path, title, artist| {
            let generation = playback_generation.clone();
            let request = generation.load(std::sync::atomic::Ordering::Relaxed);

            let ui = ui.clone();

            // Audio device ownership remains on the UI thread.
            // Transfer only the prepared decoder.
            let (sender, receiver) = std::sync::mpsc::sync_channel(1);

            let preparation_timer = Rc::new(Timer::default());
            let retained_timer = preparation_timer.clone();

            let player = player.clone();
            let timer = timer.clone();

            let worker_generation = generation.clone();

            let prepared_id = path.as_str().strip_prefix("ytm:song:").map(str::to_owned);

            std::thread::spawn(move || {
                let result = prepared_id
                    .as_deref()
                    .and_then(velune::audio::prepared::take)
                    .map(Ok)
                    .unwrap_or_else(|| {
                        Player::prepare_url(url.as_str()).map_err(|error| error.to_string())
                    });

                if worker_generation.load(std::sync::atomic::Ordering::Relaxed) == request {
                    let _ = sender.send(result);
                }
            });

            preparation_timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
                let Some(app) = ui.upgrade() else {
                    retained_timer.stop();
                    return;
                };

                if generation.load(std::sync::atomic::Ordering::Relaxed) != request {
                    retained_timer.stop();
                    return;
                }

                let result = match receiver.try_recv() {
                    Ok(result) => result,
                    Err(std::sync::mpsc::TryRecvError::Empty) => return,
                    Err(_) => Err("Stream preparation interrupted".into()),
                };

                retained_timer.stop();
                app.set_connecting(false);
                app.set_pending_path("".into());
                app.set_pending_title("".into());

                let result = result.and_then(|source| {
                    let mut state = player.borrow_mut();

                    if state.is_none() {
                        *state = Some(Player::new().map_err(|error| error.to_string())?);
                    }

                    let current = state.as_ref().unwrap();
                    current.volume(app.get_volume() / 100.0);
                    current.play_prepared(source);

                    Ok(current.duration().unwrap_or_default())
                });

                match result {
                    Ok(duration) => {
                        app.set_file_path(path.clone());
                        app.set_track_title(title.clone());
                        app.set_track_artist(artist.clone());
                        app.set_has_cover(false);
                        app.set_track_cover(slint::Image::default());

                        if let Some(row) =
                            app.get_online_tracks().iter().find(|row| row.path == path)
                            && row.has_artwork
                        {
                            app.set_track_cover(row.artwork);
                            app.set_has_cover(true);
                        }

                        app.set_position(0.0);
                        app.set_elapsed("0:00".into());
                        app.set_duration_secs(duration.as_secs_f32());
                        app.set_duration_label(format_time(duration).into());
                        app.set_has_track(true);
                        if !app.get_has_cover() {
                            if let Some(cover) = cached_track_image(app.get_file_path().as_str()) {
                                app.set_track_cover(cover);
                                app.set_has_cover(true);
                            }
                        }
                        app.invoke_record_history();
                        app.invoke_refresh_queue();
                        app.set_playing(true);
                        app.set_status("Playing".into());
                        app.set_online_status(
                            if path.as_str().starts_with("audius:") {
                                "Audius"
                            } else {
                                "YouTube Music"
                            }
                            .into(),
                        );

                        start_timer(&timer, &player, &app);
                    }
                    Err(error) => {
                        app.set_online_status(error.clone().into());
                        app.invoke_stop_playback();
                        app.set_playback_error(error.into());
                    }
                }
            });
        });
    }

    if let Some(home) = std::env::var_os("HOME") {
        let folder = std::path::PathBuf::from(home).join("Music");
        app.set_music_folder(folder.to_string_lossy().as_ref().into());
    }

    {
        let ui = app.as_weak();

        let library = library.clone();

        app.on_scan_folder(move |folder| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            if app.get_scanning() {
                return;
            }

            let folder = folder.trim().to_owned();

            if folder.is_empty() {
                app.set_library_status("Choose a folder".into());
                return;
            }

            app.set_scanning(true);
            app.set_library_status("Scanning...".into());

            let ui = app.as_weak();

            let library = library.clone();

            std::thread::spawn(move || {
                let result = velune::library::scan(std::path::Path::new(&folder));

                let _ = ui.upgrade_in_event_loop(move |app| {
                    app.set_scanning(false);

                    match result {
                        Ok(songs) => {
                            let count = songs.len();

                            {
                                let mut stored = library.lock().unwrap();
                                *stored = songs;
                                filter_library(&app, &stored, app.get_search().as_str());
                            }

                            app.set_library_status(format!("{count} tracks").into());
                        }
                        Err(error) => {
                            app.set_library_status(error.to_string().into());
                        }
                    }
                });
            });
        });
    }

    let settings = velune::app::Settings::load();

    app.set_dark_mode(settings.dark_mode);
    app.set_volume(settings.volume.clamp(0.0, 100.0));

    if !settings.music_folder.is_empty() {
        app.set_music_folder(settings.music_folder.into());
    }

    {
        let ui = app.as_weak();

        app.on_theme_changed(move || {
            if let Some(app) = ui.upgrade() {
                save_settings(&app);
            }
        });
    }

    {
        let ui = app.as_weak();

        app.on_pick_file(move || {
            let ui = ui.clone();

            std::thread::spawn(move || {
                let result = velune::system::pick_music(false);

                let _ = ui.upgrade_in_event_loop(move |app| match result {
                    Ok(Some(path)) => {
                        let path = path.to_string_lossy();
                        app.invoke_open_file(path.as_ref().into());
                    }
                    Ok(None) => {}
                    Err(error) => {
                        app.set_status(error.to_string().into());
                    }
                });
            });
        });
    }

    {
        let ui = app.as_weak();

        app.on_pick_folder(move || {
            let ui = ui.clone();

            std::thread::spawn(move || {
                let result = velune::system::pick_music(true);

                let _ = ui.upgrade_in_event_loop(move |app| match result {
                    Ok(Some(path)) => {
                        let folder = path.to_string_lossy();
                        app.set_music_folder(folder.as_ref().into());
                        save_settings(&app);
                        app.invoke_scan_folder(folder.as_ref().into());
                    }
                    Ok(None) => {}
                    Err(error) => {
                        app.set_library_status(error.to_string().into());
                    }
                });
            });
        });
    }

    if Path::new(app.get_music_folder().as_str()).is_dir() {
        app.invoke_scan_folder(app.get_music_folder());
    }

    if let Some(path) = std::env::args().nth(1) {
        app.set_file_path(path.clone().into());
        app.invoke_open_file(path.into());
    }

    warm_idle_track(&app, app.get_recent_tracks());

    let result = app.run();
    save_settings(&app);
    result
}

fn start_timer(timer: &Rc<Timer>, player: &Rc<RefCell<Option<Player>>>, app: &MainWindow) {
    let player = player.clone();
    let ui = app.as_weak();
    let timer_ref = Rc::downgrade(timer);

    let prepared_early = std::cell::Cell::new(false);
    let prepared_late = std::cell::Cell::new(false);

    timer.start(TimerMode::Repeated, Duration::from_millis(500), move || {
        let Some(app) = ui.upgrade() else {
            if let Some(timer) = timer_ref.upgrade() {
                timer.stop();
            }
            return;
        };

        let finished = {
            let state = player.borrow();

            match state.as_ref() {
                Some(current) if !current.is_empty() => {
                    let position = current.position();
                    app.set_position(position.as_secs_f32());
                    app.set_elapsed(format_time(position).into());
                    false
                }
                _ => true,
            }
        };

        if !finished && !app.get_connecting() && app.get_playing() {
            let position = app.get_position();
            let remaining = app.get_duration_secs() - position;

            if position >= 5.0 && remaining > 0.0 && !prepared_early.get() {
                prepared_early.set(true);
                app.invoke_prepare_next();
            } else if remaining > 0.0 && remaining <= 45.0 && !prepared_late.get() {
                prepared_late.set(true);
                app.invoke_prepare_next();
            }
        }

        if finished && app.get_connecting() {
            return;
        }

        if finished {
            if let Some(timer) = timer_ref.upgrade() {
                timer.stop();
            }

            app.invoke_next_track();
        }
    });
}

fn save_settings(app: &MainWindow) {
    let settings = velune::app::Settings {
        dark_mode: app.get_dark_mode(),
        music_folder: app.get_music_folder().to_string(),
        volume: app.get_volume(),
    };

    if let Err(error) = settings.save() {
        app.set_status(error.to_string().into());
    }
}

fn filter_library(app: &MainWindow, songs: &[velune::library::Song], query: &str) {
    let query = query.trim().to_lowercase();

    let tracks: Vec<LibraryTrack> = songs
        .iter()
        .filter(|song| {
            query.is_empty()
                || song.title.to_lowercase().contains(&query)
                || song.artist.to_lowercase().contains(&query)
                || song.album.to_lowercase().contains(&query)
        })
        .map(|song| LibraryTrack {
            title: song.title.as_str().into(),
            artist: song.artist.as_str().into(),
            album: song.album.as_str().into(),
            duration: format_time(Duration::from_secs(song.duration)).into(),
            path: song.path.to_string_lossy().as_ref().into(),
            artwork: slint::Image::default(),
            has_artwork: false,
            playable: true,
        })
        .collect();

    app.set_tracks(slint::ModelRc::new(slint::VecModel::from(tracks)));
    refresh_favorite_flags(&app);
}

fn load_track_details(app: &MainWindow, path: String) {
    let ui = app.as_weak();

    std::thread::spawn(move || {
        let file = Path::new(&path);

        let metadata = velune::library::metadata::read(file);
        let cover = velune::library::metadata::cover(file);

        let _ = ui.upgrade_in_event_loop(move |app| {
            if !app.get_has_track() || app.get_file_path().as_str() != path {
                return;
            }

            app.set_track_title(metadata.title.into());
            app.set_track_artist(metadata.artist.into());
            if !app.get_has_cover() {
                if let Some(cover) = cached_track_image(app.get_file_path().as_str()) {
                    app.set_track_cover(cover);
                    app.set_has_cover(true);
                }
            }
            app.invoke_record_history();
            app.invoke_refresh_queue();

            if let Some(cover) = cover {
                let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &cover.pixels,
                    cover.width,
                    cover.height,
                );

                app.set_track_cover(slint::Image::from_rgba8(pixels));
                app.set_has_cover(true);
            }
        });
    });
}

fn load_online_artwork(
    app: &MainWindow,
    jobs: Vec<(usize, String, String)>,
    generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    generation_id: u64,
) {
    let ui = app.as_weak();

    std::thread::spawn(move || {
        let Ok(mut client) = velune::net::Client::new() else {
            return;
        };

        for (index, path, url) in jobs {
            if generation.load(std::sync::atomic::Ordering::Relaxed) != generation_id {
                return;
            }

            let Some(artwork) = velune::providers::artwork::cached(&path).or_else(|| {
                let cover = velune::providers::artwork::load(&mut client, &url)?;

                velune::providers::artwork::store(&path, &cover);
                Some(cover)
            }) else {
                continue;
            };

            let generation = generation.clone();

            let _ = ui.upgrade_in_event_loop(move |app| {
                if generation.load(std::sync::atomic::Ordering::Relaxed) != generation_id {
                    return;
                }

                let model = app.get_online_tracks();

                let Some(mut row) = model.row_data(index) else {
                    return;
                };

                if row.path.as_str() != path {
                    return;
                }

                let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &artwork.pixels,
                    artwork.width,
                    artwork.height,
                );

                row.artwork = slint::Image::from_rgba8(pixels);
                row.has_artwork = true;

                model.set_row_data(index, row);
            });
        }
    });
}

fn refresh_favorites(app: &MainWindow, favorites: &velune::library::favorites::Favorites) {
    let rows = favorites
        .items
        .iter()
        .map(|item| {
            let playable = if let Some(id) = item.path.strip_prefix("ytm:song:") {
                velune::providers::resolver::valid_id(id)
            } else {
                item.path.starts_with("audius:") || Path::new(&item.path).is_file()
            };

            let cover = cached_track_image(&item.path);
            let has_artwork = cover.is_some();

            LibraryTrack {
                path: item.path.as_str().into(),
                title: item.title.as_str().into(),
                artist: item.artist.as_str().into(),
                album: item.album.as_str().into(),
                duration: item.duration.as_str().into(),
                artwork: cover.unwrap_or_default(),
                has_artwork,
                playable,
            }
        })
        .collect::<Vec<_>>();

    app.set_favorite_tracks(slint::ModelRc::new(slint::VecModel::from(rows)));
    refresh_favorite_flags(&app);

    app.set_favorite_count(favorites.items.len() as i32);
}

fn refresh_history(app: &MainWindow, history: &velune::library::history::History) {
    let rows = history
        .items
        .iter()
        .map(|item| {
            let playable = if let Some(id) = item.path.strip_prefix("ytm:song:") {
                velune::providers::resolver::valid_id(id)
            } else {
                item.path.starts_with("audius:") || Path::new(&item.path).is_file()
            };

            let cover = cached_track_image(&item.path);
            let has_artwork = cover.is_some();

            LibraryTrack {
                path: item.path.as_str().into(),
                title: item.title.as_str().into(),
                artist: item.artist.as_str().into(),
                album: item.album.as_str().into(),
                duration: item.duration.as_str().into(),
                artwork: cover.unwrap_or_default(),
                has_artwork,
                playable,
            }
        })
        .collect::<Vec<_>>();

    app.set_recent_tracks(slint::ModelRc::new(slint::VecModel::from(rows)));
    refresh_favorite_flags(&app);

    app.set_recent_count(history.items.len() as i32);
}

thread_local! {
    static COVER_CACHE: RefCell<
        std::collections::VecDeque<(String, slint::Image)>
    > = RefCell::new(std::collections::VecDeque::new());
}

fn cached_track_image(path: &str) -> Option<slint::Image> {
    COVER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();

        if let Some(index) = cache.iter().position(|(key, _)| key == path) {
            let entry = cache.remove(index)?;
            let image = entry.1.clone();
            cache.push_back(entry);
            return Some(image);
        }

        let cover = velune::providers::artwork::cached(path)?;

        let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
            &cover.pixels,
            cover.width,
            cover.height,
        );

        let image = slint::Image::from_rgba8(pixels);

        while cache.len() >= 48 {
            cache.pop_front();
        }

        cache.push_back((path.to_owned(), image.clone()));

        Some(image)
    })
}

fn refresh_favorite_flags(app: &MainWindow) {
    let saved = app
        .get_favorite_tracks()
        .iter()
        .map(|row| row.path.to_string())
        .collect::<std::collections::HashSet<_>>();

    let flags = |model: slint::ModelRc<LibraryTrack>| {
        slint::ModelRc::new(slint::VecModel::from(
            model
                .iter()
                .map(|row| saved.contains(row.path.as_str()))
                .collect::<Vec<_>>(),
        ))
    };

    app.set_online_favorite_flags(flags(app.get_online_tracks()));
    app.set_recent_favorite_flags(flags(app.get_recent_tracks()));
    app.set_local_favorite_flags(flags(app.get_tracks()));
}

fn warm_idle_track(app: &MainWindow, model: slint::ModelRc<LibraryTrack>) {
    if app.get_playing() || app.get_connecting() {
        return;
    }

    if let Some(id) = model.iter().filter(|row| row.playable).find_map(|row| {
        row.path
            .as_str()
            .strip_prefix("ytm:song:")
            .filter(|id| velune::providers::resolver::valid_id(id))
            .map(str::to_owned)
    }) {
        velune::audio::prepared::prepare(id);
    }
}

fn refresh_queue(app: &MainWindow, queue: &Queue, online: &[LibraryTrack]) {
    let tracks = app.get_tracks();
    let recent = app.get_recent_tracks();
    let favorites = app.get_favorite_tracks();

    let rows = queue
        .snapshot()
        .into_iter()
        .map(|path| {
            let key = path.to_string_lossy();

            let existing = online
                .iter()
                .cloned()
                .chain(tracks.iter())
                .chain(recent.iter())
                .chain(favorites.iter())
                .find(|row| row.path.as_str() == key.as_ref());

            if let Some(mut row) = existing {
                if !row.has_artwork {
                    if let Some(cover) = cached_track_image(key.as_ref()) {
                        row.artwork = cover;
                        row.has_artwork = true;
                    }
                }

                return row;
            }

            LibraryTrack {
                title: path
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("Unknown track")
                    .into(),
                artist: "".into(),
                album: "".into(),
                duration: "".into(),
                path: key.as_ref().into(),
                artwork: slint::Image::default(),
                has_artwork: false,
                playable: path.is_file(),
            }
        })
        .collect::<Vec<_>>();

    app.set_queue_count(rows.len() as i32);
    app.set_queue_tracks(slint::ModelRc::new(slint::VecModel::from(rows)));
}

fn persist_playlists(app: &MainWindow, store: &velune::library::playlists::Playlists) {
    match store.save() {
        Ok(()) => app.set_playlist_status("Saved".into()),
        Err(error) => {
            app.set_playlist_status(error.to_string().into());
        }
    }

    refresh_playlists(app, store);
}

fn refresh_playlists(app: &MainWindow, store: &velune::library::playlists::Playlists) {
    let names = store
        .items
        .iter()
        .map(|playlist| slint::SharedString::from(playlist.name.as_str()))
        .collect::<Vec<_>>();

    app.set_playlist_names(slint::ModelRc::new(slint::VecModel::from(names)));

    let index = app.get_playlist_index();

    let selected = usize::try_from(index)
        .ok()
        .and_then(|index| store.items.get(index));

    let mut rows = Vec::new();

    if let Some(playlist) = selected {
        app.set_playlist_title(playlist.name.as_str().into());

        for item in &playlist.tracks {
            let cover = cached_track_image(&item.path);
            let has_artwork = cover.is_some();

            let playable = if let Some(id) = item.path.strip_prefix("ytm:song:") {
                velune::providers::resolver::valid_id(id)
            } else {
                item.path.starts_with("audius:") || Path::new(&item.path).is_file()
            };

            rows.push(LibraryTrack {
                path: item.path.as_str().into(),
                title: item.title.as_str().into(),
                artist: item.artist.as_str().into(),
                album: item.album.as_str().into(),
                duration: item.duration.as_str().into(),
                artwork: cover.unwrap_or_default(),
                has_artwork,
                playable,
            });
        }
    } else {
        app.set_playlist_title("Playlists".into());
    }

    app.set_playlist_tracks(slint::ModelRc::new(slint::VecModel::from(rows)));
}
