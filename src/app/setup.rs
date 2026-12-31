//! The question before something is set up (src/setup.rs), and what is seen while it happens.
use crate::setup::{plan, set_up, Step, Thing};
use crate::{SetupRow, SetupWindow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Why it is asked. In the order of `reason` in ui/setup.slint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason {
    Pages,
    // (Windows has its own button for these two.)
    #[cfg_attr(windows, allow(dead_code))]
    Recording,
    Wayland,
    #[cfg_attr(windows, allow(dead_code))]
    Cutting,
    #[cfg_attr(windows, allow(dead_code))]
    Playing,
}

thread_local! {
    static WINDOW: RefCell<Option<SetupWindow>> = const { RefCell::new(None) };
    /// "Not now" counts until the program ends, if it was not asked for with a button.
    static DECLINED: RefCell<Vec<Reason>> = const { RefCell::new(Vec::new()) };
}

fn megabytes(size: u64) -> i32 {
    size.div_ceil(1_000_000) as i32
}

/// `asked_for`: the user has pressed a button for it. `then`: once it is there.
pub fn offer(things: &[Thing], reason: Reason, asked_for: bool, then: impl Fn() + 'static) {
    let is_open =
        WINDOW.with_borrow(|window| window.as_ref().is_some_and(|window| window.window().is_visible()));
    if is_open || (!asked_for && DECLINED.with_borrow(|all| all.contains(&reason))) {
        return;
    }
    let window = match SetupWindow::new() {
        Ok(window) => window,
        Err(err) => return eprintln!("exomotion: setup: {err}"),
    };
    super::skins::dress_all_parts(&window);
    window.set_reason(reason as i32);
    window.set_state(0);
    let steps: Rc<RefCell<Vec<Step>>> = Rc::default();
    let stop = Arc::new(AtomicBool::new(false));

    let weak = window.as_weak();
    let ends = stop.clone();
    let close = move || {
        ends.store(true, Ordering::Relaxed);
        if let Some(window) = weak.upgrade() {
            let _ = window.hide();
        }
    };
    let later = close.clone();
    window.on_later(move || {
        DECLINED.with_borrow_mut(|all| all.push(reason));
        later();
    });

    let (weak, chosen, stops) = (window.as_weak(), steps.clone(), stop.clone());
    window.on_set_up(move || {
        let Some(window) = weak.upgrade() else { return };
        window.set_state(2);
        window.set_done(-1.0);
        stops.store(false, Ordering::Relaxed);
        let (weak, steps, stop) = (weak.clone(), chosen.borrow().clone(), stops.clone());
        std::thread::spawn(move || {
            let last = Cell::new(-2);
            let report = |share: f32| {
                let percent = if share < 0.0 { -1 } else { (share * 100.0) as i32 };
                if last.replace(percent) != percent {
                    let _ = weak.upgrade_in_event_loop(move |window| window.set_done(share));
                }
            };
            let result = set_up(&steps, &report, &stop);
            let _ = weak.upgrade_in_event_loop(move |window| match result {
                Ok(()) => window.invoke_ready(),
                // (Without a reason: the user has given it up.)
                Err(reason) if reason.is_empty() => window.set_state(1),
                Err(reason) => {
                    window.set_problem(reason.into());
                    window.set_state(3);
                }
            });
        });
    });
    let weak = window.as_weak();
    window.on_ready(move || {
        if let Some(window) = weak.upgrade() {
            let _ = window.hide();
        }
        then();
    });

    // The sizes are asked for beside: that may take a moment.
    let (weak, things) = (window.as_weak(), things.to_vec());
    let (send, planned) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(plan(&things));
        let _ = weak.upgrade_in_event_loop(|window| window.invoke_planned());
    });
    let weak = window.as_weak();
    window.on_planned(move || {
        let (Some(window), Ok(found)) = (weak.upgrade(), planned.try_recv()) else { return };
        let row = |step: &Step| SetupRow {
            name: step.name.as_str().into(),
            from: step.from.as_str().into(),
            size: megabytes(step.size),
            place: step.place.as_str().into(),
        };
        window.set_rows(ModelRc::new(VecModel::from(found.iter().map(row).collect::<Vec<_>>())));
        window.set_password(found.iter().any(Step::needs_password));
        window.set_state(if found.is_empty() { 4 } else { 1 });
        steps.replace(found);
    });
    if let Err(err) = window.show() {
        return eprintln!("exomotion: setup: {err}");
    }
    WINDOW.set(Some(window));
}

/// The program ends.
pub fn end() {
    WINDOW.set(None);
}
