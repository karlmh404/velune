use super::{Player, prefetch};
use rodio::Decoder;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

type Source = Decoder<prefetch::Reader>;

struct Prepared {
    id: String,
    created: Instant,
    source: Source,
}

#[derive(Default)]
struct State {
    generation: u64,
    busy: bool,
    ready: Option<Prepared>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| Mutex::new(State::default()))
}

pub fn take(id: &str) -> Option<Source> {
    let mut state = state().lock().ok()?;

    if state
        .ready
        .as_ref()
        .is_some_and(|item| item.created.elapsed() >= Duration::from_secs(90))
    {
        state.ready = None;
    }

    if state.ready.as_ref().is_some_and(|item| item.id == id) {
        eprintln!("[Playback] Prepared decoder hit");

        return state.ready.take().map(|item| item.source);
    }

    None
}

pub fn invalidate() {
    if let Ok(mut state) = state().lock() {
        state.generation = state.generation.wrapping_add(1);
        state.ready = None;
    }
}

pub fn prepare(id: String) {
    if !crate::providers::resolver::valid_id(&id) {
        return;
    }

    let generation =
        {
            let Ok(mut state) = state().lock() else {
                return;
            };

            if state.busy {
                return;
            }

            if state.ready.as_ref().is_some_and(|item| {
                item.id == id && item.created.elapsed() < Duration::from_secs(90)
            }) {
                return;
            }

            state.ready = None;
            state.busy = true;
            state.generation
        };

    std::thread::spawn(move || {
        let started = Instant::now();

        let result = (|| {
            let url = crate::providers::resolver::resolve(&id)?;
            Player::prepare_url(&url)
        })();

        if let Ok(mut state) = state().lock() {
            state.busy = false;

            if state.generation != generation {
                return;
            }

            if let Ok(source) = result {
                state.ready = Some(Prepared {
                    id,
                    created: Instant::now(),
                    source,
                });

                eprintln!(
                    "[Playback] Upcoming audio prepared in {:.2}s",
                    started.elapsed().as_secs_f32()
                );
            }
        }
    });
}
