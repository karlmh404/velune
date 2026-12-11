use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use velune::audio::Player;

slint::include_modules!();

fn format_time(position: Duration) -> String {
    let seconds = position.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn main() -> Result<(), slint::PlatformError> {
    let app = MainWindow::new()?;
    let player = Rc::new(RefCell::new(None::<Player>));
    let timer = Rc::new(Timer::default());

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

        app.on_open_file(move |path| {
            let Some(app) = ui.upgrade() else {
                return;
            };

            let path = path.trim();

            if !Path::new(path).is_file() {
                app.set_status("File not found".into());
                return;
            }

            let result = (|| {
                let next = Player::new()?;
                next.volume(app.get_volume() / 100.0);
                next.play(path)?;
                Ok::<Player, Box<dyn std::error::Error>>(next)
            })();

            match result {
                Ok(next) => {
                    *player.borrow_mut() = Some(next);

                    let title = Path::new(path)
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .unwrap_or("Unknown track");

                    app.set_track_title(title.into());
                    app.set_elapsed("0:00".into());
                    app.set_status("Playing".into());
                    app.set_has_track(true);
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

        app.on_stop_playback(move || {
            timer.stop();

            if let Some(current) = player.borrow_mut().take() {
                current.stop();
            }

            if let Some(app) = ui.upgrade() {
                app.set_playing(false);
                app.set_has_track(false);
                app.set_elapsed("0:00".into());
                app.set_status("Stopped".into());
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
                        app.set_file_path(path.as_ref().into());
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

    app.run()
}

fn start_timer(timer: &Rc<Timer>, player: &Rc<RefCell<Option<Player>>>, app: &MainWindow) {
    let player = player.clone();
    let ui = app.as_weak();
    let timer_ref = Rc::downgrade(timer);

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
                    app.set_elapsed(format_time(current.position()).into());
                    false
                }
                _ => true,
            }
        };

        if finished {
            player.borrow_mut().take();
            app.set_playing(false);
            app.set_has_track(false);
            app.set_status("Finished".into());

            if let Some(timer) = timer_ref.upgrade() {
                timer.stop();
            }
        }
    });
}

fn save_settings(app: &MainWindow) {
    let settings = velune::app::Settings {
        dark_mode: app.get_dark_mode(),
        music_folder: app.get_music_folder().to_string(),
    };

    if let Err(error) = settings.save() {
        app.set_status(error.to_string().into());
    }
}

fn filter_library(app: &MainWindow, songs: &[velune::library::Song], query: &str) {
    let query = query.trim().to_lowercase();

    let tracks: Vec<LibraryTrack> = songs
        .iter()
        .filter(|song| query.is_empty() || song.title.to_lowercase().contains(&query))
        .map(|song| LibraryTrack {
            title: song.title.as_str().into(),
            path: song.path.to_string_lossy().as_ref().into(),
        })
        .collect();

    app.set_tracks(slint::ModelRc::new(slint::VecModel::from(tracks)));
}
