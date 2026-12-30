//! Linux: two children in the Qt window of Slint. A QOpenGLWidget into which mpv draws, and above it a widget that paints the
//! content of Slint once more, so that the controls are seen over the picture. Neither of them takes the mouse: Slint gets
//! everything as usual.
// (The build script for the C++ would look for it beside this file.)
#[path = "qt/colours.rs"]
mod colours;
#[path = "qt/menus.rs"]
mod menus;
pub use colours::{add_colours, on_system_change, set_colours};

use super::Area;
use crate::mpv::{Drawing, GetProcAddress};
use crate::player::Player;
use crate::MainWindow;
use cpp::cpp;
use std::cell::{Cell, RefCell};
use std::ffi::{c_int, c_void};
use std::sync::Arc;

cpp! {{
    #include <QtWidgets/QApplication>
    #include <QtWidgets/QWidget>
    #include <QtOpenGLWidgets/QOpenGLWidget>
    #include <QtGui/QOpenGLContext>
    #include <QtGui/QPainter>
    #include <QtGui/QScreen>
    #include <QtGui/qguiapplication_platform.h>
    #include <QtCore/QPointer>
    #include <atomic>
    #include <clocale>

    static void *exo_proc_address(void *, const char *name) {
        auto *context = QOpenGLContext::currentContext();
        return context ? reinterpret_cast<void *>(context->getProcAddress(name)) : nullptr;
    }

    struct ExoPicture : QOpenGLWidget {
        std::atomic<bool> asked{false};
        explicit ExoPicture(QWidget *parent) : QOpenGLWidget(parent) {
            connect(this, &QOpenGLWidget::frameSwapped, this, [] { rust!(Exo_shown [] { shown() }); });
        }
        void initializeGL() override {
            // The display, so that unpacked pictures can stay on the graphics card.
            int kind = 0;
            void *display = nullptr;
            if (auto *x11 = qApp->nativeInterface<QNativeInterface::QX11Application>()) {
                kind = 8;
                display = x11->display();
            }
            #if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0) && QT_CONFIG(wayland)
            else if (auto *wayland = qApp->nativeInterface<QNativeInterface::QWaylandApplication>()) {
                kind = 9;
                display = wayland->display();
            }
            #endif
            void *find = reinterpret_cast<void *>(&exo_proc_address);
            rust!(Exo_begin [find: *mut c_void as "void *", kind: c_int as "int", display: *mut c_void as "void *"] {
                begin(find, kind, display)
            });
        }
        void paintGL() override {
            asked = false;
            const int fbo = int(defaultFramebufferObject());
            const int w = qRound(width() * devicePixelRatioF()), h = qRound(height() * devicePixelRatioF());
            rust!(Exo_draw [fbo: c_int as "int", w: c_int as "int", h: c_int as "int"] { draw(fbo, w, h) });
        }
    };

    struct ExoAbove : QWidget {
        QRect picture;
        explicit ExoAbove(QWidget *parent) : QWidget(parent) {}
        void paintEvent(QPaintEvent *) override {
            // As large as the window, because Slint begins at the corner of whatever it paints on. The background of the
            // window is left out, so the picture is seen where Slint draws nothing.
            QPainter painter(this);
            painter.setClipRect(picture);
            parentWidget()->render(&painter, picture.topLeft(), QRegion(picture), QWidget::RenderFlags());
        }
    };

    static QPointer<ExoPicture> exo_picture;
    static QPointer<ExoAbove> exo_above;
    // Where the picture shall be, until that is done.
    static QRect exo_place;
    static bool exo_moves = false;
}}

struct Shown {
    player: Arc<Player>,
    drawing: Option<Drawing>,
}

thread_local! {
    /// Only the thread of the window draws.
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    static LAST: Cell<Area> = const { Cell::new(Area { y: -1.0, height: 0.0, width: 0.0, window_width: 0.0, window_height: 0.0 }) };
}

pub fn prepare() -> Result<(), String> {
    Ok(())
}

/// Before the window is shown for the first time: the first OpenGL widget in a window that is already seen makes Qt build the
/// window anew, and it can crash when it is just drawing it.
pub fn attach(_window: &MainWindow, player: &Arc<Player>) -> Result<(), String> {
    menus::keep_on_screen();
    SHOWN.set(Some(Shown { player: player.clone(), drawing: None }));
    let found = cpp!(unsafe [] -> bool as "bool" {
        QWidget *window = nullptr;
        // The window of Slint among its helpers: it follows the mouse and may be seen through.
        for (QWidget *one : QApplication::topLevelWidgets()) {
            if (one->hasMouseTracking() && one->testAttribute(Qt::WA_TranslucentBackground) && one->windowType() != Qt::Popup) window = one;
        }
        if (!window || window->isVisible()) return false;
        exo_picture = new ExoPicture(window);
        exo_above = new ExoAbove(window);
        for (QWidget *child : {static_cast<QWidget *>(exo_picture), static_cast<QWidget *>(exo_above)}) {
            child->setAttribute(Qt::WA_TransparentForMouseEvents);
            child->setFocusPolicy(Qt::NoFocus);
            child->show();
        }
        return true;
    });
    if found {
        Ok(())
    } else {
        Err("the window was not found".into())
    }
}

/// The name of the monitor where the window is, such as "DP-1".
pub fn monitor() -> String {
    let name = cpp!(unsafe [] -> qttypes::QString as "QString" {
        QScreen *screen = exo_picture ? exo_picture->window()->screen() : nullptr;
        return screen ? screen->name() : QString();
    });
    name.to_string()
}

/// The window in front of the others, also when it was minimized. (Wayland decides itself; then it calls for attention.)
pub fn come_forward(_window: &MainWindow) {
    cpp!(unsafe [] {
        if (!exo_picture) return;
        QWidget *window = exo_picture->window();
        window->setWindowState((window->windowState() & ~Qt::WindowMinimized) | Qt::WindowActive);
        window->raise();
        window->activateWindow();
    });
}

/// Before the window goes: mpv gives back what it has on the graphics card.
pub fn detach() {
    let shown = SHOWN.take();
    cpp!(unsafe [] { if (exo_picture) exo_picture->makeCurrent(); });
    if let Some(Shown { player, drawing: Some(drawing) }) = shown {
        // SAFETY: the context of the widget is current.
        unsafe { drawing.end(player.mpv()) };
    }
    cpp!(unsafe [] { if (exo_picture) exo_picture->doneCurrent(); });
}

/// Qt sets the numbers of the language of the user, but mpv does not start without the dot. (Call it when Qt is there.)
pub fn numbers_for_mpv() {
    cpp!(unsafe [] {
        std::setlocale(LC_NUMERIC, "C");
        // Under this name Wayland looks for the icon (src/integrate.rs).
        QGuiApplication::setDesktopFileName(QStringLiteral("exomotion"));
    });
}

unsafe extern "C" fn picture_ready(_: *mut c_void) {
    cpp!(unsafe [] {
        auto *picture = exo_picture.data();
        if (!picture || picture->asked.exchange(true)) return;
        QMetaObject::invokeMethod(picture, [picture] { picture->update(); }, Qt::QueuedConnection);
    });
}

fn begin(find: *mut c_void, kind: c_int, display: *mut c_void) {
    let player = SHOWN.with_borrow_mut(|shown| {
        let shown = shown.as_mut()?;
        if shown.drawing.is_some() {
            return None;
        }
        let display = (!display.is_null()).then_some((kind, display));
        // SAFETY: Qt calls this with the context current; `find` is `exo_proc_address` above, which has this type and needs
        // no context of its own; `picture_ready` neither.
        let new = unsafe {
            let find = std::mem::transmute::<*mut c_void, GetProcAddress>(find);
            let none = std::ptr::null_mut();
            Drawing::new(shown.player.mpv(), (find, none), display, (picture_ready, none))
        };
        match new {
            Ok(drawing) => {
                shown.drawing = Some(drawing);
                Some(shown.player.clone())
            }
            Err(err) => {
                eprintln!("exomotion: OpenGL for mpv: {err}");
                None
            }
        }
    });
    if let Some(player) = player {
        player.can_draw();
    }
}

fn draw(fbo: c_int, width: c_int, height: c_int) {
    SHOWN.with_borrow(|shown| {
        if let Some(Shown { player, drawing: Some(drawing) }) = shown {
            // SAFETY: Qt has made the context current, and this is the framebuffer of the widget.
            unsafe { drawing.draw(player.mpv(), fbo, width, height) };
        }
    });
}

fn shown() {
    SHOWN.with_borrow(|shown| {
        if let Some(Shown { player, drawing: Some(drawing) }) = shown {
            drawing.shown(player.mpv());
        }
    });
}

pub fn place(_player: &Player, area: Area) {
    if LAST.replace(area) == area {
        return;
    }
    let (y, bottom) = (area.y.round() as c_int, (area.y + area.height).round() as c_int);
    let (width, height) = ((area.width.round() as c_int).max(1), (bottom - y).max(1));
    cpp!(unsafe [y as "int", width as "int", height as "int"] {
        if (!exo_picture || !exo_above) return;
        exo_place = QRect(0, y, width, height);
        if (exo_moves) return;
        exo_moves = true;
        // Not at once: Slint tells it also while Qt paints the window. Qt would go on with the old picture, which is gone after this,
        // and crash.
        QMetaObject::invokeMethod(exo_picture.data(), [] {
            exo_moves = false;
            if (!exo_picture || !exo_above) return;
            exo_picture->setGeometry(exo_place);
            exo_above->picture = exo_place;
            exo_above->setGeometry(exo_above->parentWidget()->rect());
            exo_above->raise();
            exo_above->update();
        }, Qt::QueuedConnection);
    });
}
