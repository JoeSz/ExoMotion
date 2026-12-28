//! Cuts and converts for ExoMotion, a program of its own: ExoMotion tells it what to do in messages (docs/plugins.md, "The cutter").
#![cfg_attr(windows, windows_subsystem = "windows")]

mod convert;
mod cut;
mod names;
mod plus;
mod probe;
mod run;
mod sound;
#[path = "../../src/talk.rs"]
mod talk;
#[path = "../../src/talk_cutter.rs"]
mod talk_cutter;

use cut::Tools;
use run::{Broken, Now, Signals};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;
use talk_cutter::{Answer, Convert, Cut, End, Note, Order, Video};

fn say(answer: &Answer) {
    let mut output = std::io::stdout().lock();
    let _ = writeln!(output, "{}", talk::pack(answer)).and_then(|()| output.flush());
}

fn held(still: bool) {
    say(&if still { Answer::Paused } else { Answer::GoesOn });
}

fn over(number: usize, end: End, reason: String, notes: Vec<Note>) {
    say(&Answer::File { number, end, path: String::new(), reason, notes, before: 0, after: 0 });
}

fn broken(number: usize, why: Broken) {
    match why {
        Broken::ByUser => over(number, End::Skipped, String::new(), vec![Note::ByUser]),
        Broken::Failed(reason) => over(number, End::Failed, reason, Vec::new()),
    }
}

/// How far everything is. The files are weighed by their lengths.
struct Far {
    lengths: Vec<f64>,
    began: Instant,
    /// What was there already or was left out does not say how quick it is.
    left_out: f64,
}

impl Far {
    fn progress(&self, number: usize, value: f64, now: Now) -> Answer {
        let whole: f64 = self.lengths.iter().sum();
        let before: f64 = self.lengths[..number].iter().sum();
        let done = before + self.lengths[number] * value;
        let (worked, passed) = (done - self.left_out, self.began.elapsed().as_secs_f64());
        let left = if passed > 3.0 && worked > 0.0 { passed / worked * (whole - done) } else { -1.0 };
        Answer::Progress {
            number,
            value,
            all: done / whole.max(0.001),
            speed: now.speed,
            left,
            bytes: if value > 0.01 { (now.bytes as f64 / value) as u64 } else { 0 },
        }
    }
}

fn do_cut(tools: &Tools, order: &Cut, signals: &Signals) {
    let far = Far { lengths: vec![1.0], began: Instant::now(), left_out: 0.0 };
    let mut report = |value, now| say(&far.progress(0, value, now));
    match cut::cut(tools, order, signals, &mut report, &held) {
        Ok((files, notes)) => {
            for path in files {
                let after = path.metadata().map_or(0, |about| about.len());
                let path = path.to_string_lossy().into_owned();
                let (end, notes) = (End::Done, notes.clone());
                say(&Answer::File { number: 0, end, path, reason: String::new(), notes, before: 0, after });
            }
        }
        Err(why) => broken(0, why),
    }
}

fn do_convert(tools: &Tools, order: &Convert, signals: &Signals) {
    let jobs = if order.trial > 0 { &order.jobs[..order.jobs.len().min(1)] } else { &order.jobs[..] };
    let length =
        |path: &str| probe::look(&tools.ffprobe, Path::new(path)).map_or(1.0, |file| file.seconds.max(1.0));
    let lengths = jobs.iter().map(|job| match job.parts.as_slice() {
        [] => length(&job.path),
        parts => parts.iter().map(|part| part.to - part.from).sum(),
    });
    let mut far = Far { lengths: lengths.collect(), began: Instant::now(), left_out: 0.0 };
    let card = if order.wishes.video == Video::Card { convert::find_card(&tools.ffmpeg) } else { None };
    let how = convert::How {
        tools,
        wishes: &order.wishes,
        card,
        trial: order.trial,
        otherwise: Path::new(&order.otherwise),
        signals,
        held: &held,
    };
    for (number, job) in jobs.iter().enumerate() {
        if signals.cancel.load(Ordering::Relaxed) || signals.gone.load(Ordering::Relaxed) {
            over(number, End::Skipped, String::new(), vec![Note::ByUser]);
            continue;
        }
        signals.skip.store(false, Ordering::Relaxed);
        let mut report = |value, now| say(&far.progress(number, value, now));
        match convert::convert(&how, job, &mut report) {
            Ok(convert::Outcome::Made(made)) => say(&Answer::File {
                number,
                end: End::Done,
                path: made.path.to_string_lossy().into_owned(),
                reason: String::new(),
                notes: made.notes,
                before: made.before,
                after: made.after,
            }),
            Ok(convert::Outcome::LeftOut(note)) => {
                far.left_out += far.lengths[number];
                over(number, End::Skipped, String::new(), vec![note]);
            }
            Err(why) => {
                far.left_out += far.lengths[number];
                broken(number, why);
            }
        }
    }
}

fn look(tools: &Tools, paths: &[String], below: bool, signals: &Signals) {
    let all = paths.iter().map(PathBuf::from).flat_map(|path| match path.is_dir() {
        true => convert::videos(&path, below),
        false => vec![path],
    });
    for path in all.take_while(|_| !signals.cancel.load(Ordering::Relaxed)) {
        if let Ok(file) = probe::look(&tools.ffprobe, &path) {
            let mut about = file.about();
            if file.video().is_some_and(|video| plus::is_in(&tools.ffprobe, &path, video)) {
                about.hdr =
                    if about.hdr == "HDR10" { "HDR10+".into() } else { format!("{}, HDR10+", about.hdr) };
            }
            say(&Answer::Looked { path: path.to_string_lossy().into_owned(), about });
        }
    }
    say(&Answer::LookedAll);
}

fn main() {
    let signals = Arc::new(Signals::default());
    let (send, orders) = std::sync::mpsc::channel();
    let hears = signals.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            // (These go past the work that is being done. What is not known is left out.)
            match talk::unpack::<Order>(&line) {
                Some(Order::Pause) => hears.pause.store(true, Ordering::Relaxed),
                Some(Order::GoOn) => hears.pause.store(false, Ordering::Relaxed),
                Some(Order::Skip) => hears.skip.store(true, Ordering::Relaxed),
                Some(Order::Cancel) => hears.cancel.store(true, Ordering::Relaxed),
                Some(order) => drop(send.send(order)),
                None => {}
            }
        }
        // ExoMotion has ended: nobody would see any more what is going on. Files that are complete stay.
        hears.gone.store(true, Ordering::Relaxed);
    });
    let mut tools = Tools { ffmpeg: "ffmpeg".into(), ffprobe: "ffprobe".into() };
    while let Ok(order) = orders.recv() {
        let works = matches!(order, Order::Cut(_) | Order::Convert(_) | Order::Look { .. });
        // (What came after the last work was over is not meant for this one.)
        for signal in [&signals.cancel, &signals.skip, &signals.pause] {
            signal.store(false, Ordering::Relaxed);
        }
        match order {
            Order::Tools(told) => tools = Tools { ffmpeg: told.ffmpeg.into(), ffprobe: told.ffprobe.into() },
            Order::Look { paths, below } => look(&tools, &paths, below, &signals),
            Order::Keys { path, parts } => {
                let begins = cut::begins(&tools, Path::new(&path), &parts).unwrap_or_default();
                say(&Answer::Keys { path, begins });
            }
            Order::Cut(cut) => do_cut(&tools, &cut, &signals),
            Order::Convert(convert) => do_convert(&tools, &convert, &signals),
            Order::Pause | Order::GoOn | Order::Skip | Order::Cancel => {}
        }
        if works {
            say(&Answer::Finished);
        }
    }
}
