use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::Error;

use super::{FETCH, Git, Measurement, Progress, Repo, STORAGE, preserve_limit};

const FETCH_WORKERS: usize = 4;
const STORE_NAME: &str = "repo.git";

#[derive(Default)]
pub(super) struct Scanned {
    pub(super) analyzed: usize,
    pub(super) empty: usize,
}

struct Download {
    store: Option<tempfile::TempDir>,
    elapsed: Duration,
}

pub(super) fn scan(
    git: &Git<'_>,
    selected: &[&Repo],
    refs: &[String],
    measure: &mut Measurement<'_>,
    progress: &Progress,
) -> Result<Scanned, Error> {
    let begun = Instant::now();
    let workers = FETCH_WORKERS.min(selected.len());
    progress.done(
        0,
        format!(
            "Scanning {} repos with up to {workers} simultaneous fetches (20-minute run limit)",
            selected.len()
        ),
    );
    let next = AtomicUsize::new(0);
    let cancel = AtomicBool::new(false);
    let failure = Mutex::new(None);
    let scan_git = Git {
        cwd: git.cwd,
        deadline: git.deadline,
        cancel: Some(&cancel),
    };

    let result = thread::scope(|scope| {
        // No queue of downloaded packs: one store per worker, plus the one being analyzed.
        let (send, ready) = mpsc::sync_channel(0);
        for _ in 0..workers {
            let send = send.clone();
            let (git, next, cancel, failure) = (&scan_git, &next, &cancel, &failure);
            scope.spawn(move || {
                while !cancel.load(Ordering::Relaxed) {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(repo) = selected.get(index) else {
                        return;
                    };
                    let slot = index + 1;
                    match fetch(git, repo, &refs[index], slot, selected.len(), progress) {
                        Ok(download) => {
                            if send.send((slot, download)).is_err() {
                                return;
                            }
                        }
                        Err(error) => {
                            let mut first = failure.lock().expect("scan failure lock poisoned");
                            if !cancel.load(Ordering::Relaxed) {
                                *first = Some(error);
                                cancel.store(true, Ordering::Relaxed);
                                progress.done(
                                    slot,
                                    format!("Repository {slot}/{}: fetch failed", selected.len()),
                                );
                            }
                            return;
                        }
                    }
                }
            });
        }
        drop(send);
        let result = (|| {
            let mut scanned = Scanned::default();
            let (mut fetch_time, mut analysis_time) = (Duration::ZERO, Duration::ZERO);
            for (slot, download) in ready {
                if cancel.load(Ordering::Relaxed) {
                    return Err(FETCH);
                }
                let ordinal = format!("Repository {slot}/{}", selected.len());
                fetch_time += download.elapsed;
                let Some(store) = download.store else {
                    scanned.empty += 1;
                    progress.done(slot, format!("{ordinal}: no branches; skipped"));
                    continue;
                };
                progress.phase(
                    slot,
                    format!(
                        "{ordinal}: analyzing history (fetch {:.1}s)",
                        download.elapsed.as_secs_f64()
                    ),
                );
                let started = Instant::now();
                scan_git
                    .measure_remote(&store.path().join(STORE_NAME), measure)
                    .inspect_err(|_| {
                        if !cancel.load(Ordering::Relaxed) {
                            progress.done(slot, format!("{ordinal}: analysis failed"));
                        }
                    })?;
                let analyzed = started.elapsed();
                analysis_time += analyzed;
                progress.done(
                    slot,
                    format!(
                        "{ordinal}: complete (analysis {:.1}s)",
                        analyzed.as_secs_f64()
                    ),
                );
                scanned.analyzed += 1;
            }
            if scanned.analyzed + scanned.empty != selected.len() {
                return Err(FETCH);
            }
            progress.done(
                0,
                format!(
                    "Scan complete in {:.1}s; fetch time: {:.1}s (combined); analysis time: {:.1}s",
                    begun.elapsed().as_secs_f64(),
                    fetch_time.as_secs_f64(),
                    analysis_time.as_secs_f64()
                ),
            );
            Ok(scanned)
        })();
        cancel.store(true, Ordering::Relaxed);
        result
    });
    if let Some(error) = failure.into_inner().expect("scan failure lock poisoned") {
        return Err(error);
    }
    result
}

fn fetch(
    git: &Git<'_>,
    repo: &Repo,
    branch: &str,
    slot: usize,
    total: usize,
    progress: &Progress,
) -> Result<Download, Error> {
    let ordinal = format!("Repository {slot}/{total}");
    progress.phase(slot, format!("{ordinal}: fetching default-branch history"));
    let started = Instant::now();
    let store = tempfile::tempdir_in(git.cwd).map_err(|_| STORAGE)?;
    let clone = store.path().join(STORE_NAME);
    git.run(
        None,
        None,
        &[
            "init",
            "--bare",
            "--template=",
            "--quiet",
            "--object-format=sha1",
            clone.to_str().ok_or(STORAGE)?,
        ],
    )?;
    let url = format!("https://github.com/{}.git", repo.full_name);
    let refspec = format!("+{branch}:refs/heads/devsignal-preview");
    let store = match git.network(
        &clone,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-recurse-submodules",
            "--no-auto-maintenance",
            &url,
            &refspec,
        ],
    ) {
        Ok(_) => Some(store),
        Err(error @ Error::ActivityLimit(_)) => return Err(error),
        Err(_) => {
            progress.phase(
                slot,
                format!("{ordinal}: checking whether GitHub reports any branches"),
            );
            let heads = git
                .network(&clone, &["ls-remote", "--heads", &url])
                .map_err(|error| preserve_limit(error, FETCH))?;
            if !heads.is_empty() {
                return Err(FETCH);
            }
            None
        }
    };
    if store.is_some() {
        progress.phase(slot, format!("{ordinal}: downloaded; waiting for analysis"));
    }
    Ok(Download {
        store,
        elapsed: started.elapsed(),
    })
}
