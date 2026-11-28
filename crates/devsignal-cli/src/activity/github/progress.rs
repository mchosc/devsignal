use std::{
    collections::BTreeMap,
    io::{self, Write as _},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(10);

enum Update {
    Phase(usize, String),
    Done(usize, String),
}

pub(super) struct Progress(Option<Sender<Update>>);

impl Progress {
    pub(super) fn run<T>(enabled: bool, work: impl FnOnce(&Self) -> T) -> T {
        if !enabled {
            return work(&Self(None));
        }
        thread::scope(|scope| {
            let (sender, receiver) = mpsc::channel();
            scope.spawn(move || {
                monitor(receiver, INTERVAL, |message| {
                    let _ = writeln!(io::stderr().lock(), "DevSignal: {message}");
                })
            });
            work(&Self(Some(sender)))
        })
    }

    pub(super) fn phase(&self, slot: usize, text: impl Into<String>) {
        if let Some(sender) = &self.0 {
            let _ = sender.send(Update::Phase(slot, text.into()));
        }
    }

    pub(super) fn done(&self, slot: usize, text: impl Into<String>) {
        if let Some(sender) = &self.0 {
            let _ = sender.send(Update::Done(slot, text.into()));
        }
    }
}

fn monitor(receiver: Receiver<Update>, interval: Duration, mut emit: impl FnMut(&str)) {
    let mut active = BTreeMap::<usize, (String, Instant, Instant)>::new();
    loop {
        let now = Instant::now();
        let mut wait = interval;
        for (text, started, next) in active.values_mut() {
            if now >= *next {
                emit(&format!(
                    "{text} — still waiting ({}s elapsed)",
                    now.duration_since(*started).as_secs()
                ));
                *next = now + interval;
            }
            wait = wait.min(next.saturating_duration_since(now));
        }
        match receiver.recv_timeout(wait) {
            Ok(Update::Phase(slot, text)) => {
                emit(&text);
                let started = Instant::now();
                active.insert(slot, (text, started, started + interval));
            }
            Ok(Update::Done(slot, text)) => {
                emit(&text);
                active.remove(&slot);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_waiting_for_both_concurrent_phases() {
        thread::scope(|scope| {
            let (send, receive) = mpsc::channel();
            let (line, captured) = mpsc::channel();
            scope.spawn(move || {
                monitor(receive, Duration::from_millis(5), |message| {
                    let _ = line.send(message.to_owned());
                })
            });
            send.send(Update::Phase(1, "Repository 1/2: fetching history".into()))
                .unwrap();
            send.send(Update::Phase(2, "Repository 2/2: fetching history".into()))
                .unwrap();
            let mut waited = [false; 2];
            let timeout = Instant::now() + Duration::from_secs(2);
            while !waited.iter().all(|&seen| seen) {
                let line = captured
                    .recv_timeout(timeout.saturating_duration_since(Instant::now()))
                    .unwrap();
                for (index, seen) in waited.iter_mut().enumerate() {
                    *seen |= line.contains(&format!(
                        "Repository {}/2: fetching history — still waiting",
                        index + 1
                    ));
                }
            }
        });
    }
}
