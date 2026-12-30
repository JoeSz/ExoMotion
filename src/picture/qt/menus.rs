//! Linux: the menus stay on the screen (from ExoImageViewer, src/theme.rs).
use cpp::cpp;

cpp! {{
    #include <QtCore/QEvent>
    #include <QtGui/QCursor>
    #include <QtGui/QScreen>
    #include <QtWidgets/QApplication>
    #include <QtWidgets/QWidget>

    // Slint puts a menu where the mouse is, even if only its first lines have room there. Wayland moves it by itself.
    // A menu gets its real size only after it was shown, so the place that was asked for is remembered.
    static void exo_keep_on_screen(QWidget *menu, QEvent::Type why) {
        static bool moving = false;
        if (moving || QGuiApplication::platformName().startsWith(QLatin1String("wayland"))) return;
        if (why == QEvent::Show || (why == QEvent::Move && menu->pos() != menu->property("exo_put").toPoint())) {
            menu->setProperty("exo_wanted", menu->pos());
            menu->setProperty("exo_mouse", QCursor::pos());
        }
        QPoint at = menu->property("exo_wanted").toPoint();
        const QPoint mouse = menu->property("exo_mouse").toPoint();
        const QScreen *screen = QGuiApplication::screenAt(mouse);
        if (!screen) screen = menu->screen();
        // Some X11 desktops report no free area at all.
        QRect room = screen->availableGeometry();
        if (room.isEmpty()) room = screen->geometry();
        if (menu->width() > room.width() || menu->height() > room.height()) return;
        if (at.y() + menu->height() > room.bottom() + 1) {
            // Above the mouse where it fits, like the menus of other programs; otherwise as far down as possible.
            const bool at_mouse = (at - mouse).manhattanLength() <= 6;
            const int above = mouse.y() - menu->height();
            at.setY(at_mouse && above >= room.top() ? above : room.bottom() + 1 - menu->height());
        }
        at.setX(qMax(room.left(), qMin(at.x(), room.right() + 1 - menu->width())));
        at.setY(qMax(room.top(), at.y()));
        menu->setProperty("exo_put", at);
        if (at == menu->pos()) return;
        moving = true;
        menu->move(at);
        moving = false;
    }

    struct ExoMenus : QObject {
        bool eventFilter(QObject *object, QEvent *event) override {
            const QEvent::Type why = event->type();
            if ((why == QEvent::Show || why == QEvent::Move || why == QEvent::Resize) && object->isWidgetType()) {
                auto *widget = static_cast<QWidget *>(object);
                if (widget->isWindow() && widget->isVisible() && widget->windowType() == Qt::Popup) exo_keep_on_screen(widget, why);
            }
            return false;
        }
    };
}}

pub fn keep_on_screen() {
    // SAFETY: called on the thread of the window; the filter lives as long as the program.
    cpp!(unsafe [] {
        static ExoMenus *filter = nullptr;
        if (!qApp || filter) return;
        filter = new ExoMenus;
        filter->setParent(qApp);
        qApp->installEventFilter(filter);
    })
}
