//! Light or dark colours for Qt (from ExoImageViewer, src/theme.rs).
use cpp::cpp;

cpp! {{
    #include <QtGui/QPalette>
    #include <QtGui/QStyleHints>
    #include <QtWidgets/QApplication>
}}

/// QPalette::ColorRole, and its colour in Breeze Light and Breeze Dark.
const BREEZE: [[u32; 3]; 19] = [
    [0, 0x232629, 0xfcfcfc],  // WindowText
    [1, 0xfcfcfc, 0x292c30],  // Button
    [2, 0xffffff, 0x40464c],  // Light
    [3, 0xd8dadc, 0x33383c],  // Midlight
    [4, 0x888e93, 0x101112],  // Dark
    [5, 0xb9bcbe, 0x4c5257],  // Mid
    [6, 0x232629, 0xfcfcfc],  // Text
    [7, 0xffffff, 0xffffff],  // BrightText
    [8, 0x232629, 0xfcfcfc],  // ButtonText
    [9, 0xffffff, 0x141618],  // Base
    [10, 0xeff0f1, 0x202326], // Window
    [11, 0x000000, 0x000000], // Shadow
    [12, 0x3daee9, 0x3daee9], // Highlight
    [13, 0xffffff, 0xfcfcfc], // HighlightedText
    [14, 0x2980b9, 0x1d99f3], // Link
    [16, 0xf7f7f7, 0x1d1f22], // AlternateBase
    [18, 0xf7f7f7, 0x292c30], // ToolTipBase
    [19, 0x232629, 0xfcfcfc], // ToolTipText
    [20, 0x707d8a, 0xa1a9b1], // PlaceholderText
];
/// Text that cannot be used now, light and dark.
const DISABLED: [u32; 2] = [0xa0a3a6, 0x6e7175];

/// `choice`: 0 as the system, 1 light, 2 dark.
pub fn set_colours(choice: i32) {
    let (roles, count) = (BREEZE.as_ptr().cast::<u32>(), BREEZE.len());
    let disabled = DISABLED.as_ptr();
    // SAFETY: called on the thread of the window; the two tables are read only here.
    cpp!(unsafe [choice as "int", roles as "const quint32 *", count as "size_t", disabled as "const quint32 *"] {
        if (!qApp) return;
        // Back to the colours of the system first, then the desktop is asked (Qt 6.8 and newer): so the frame of the window
        // can follow too, where it plays along.
        QApplication::setPalette(QPalette());
        #if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
            QGuiApplication::styleHints()->setColorScheme(static_cast<Qt::ColorScheme>(choice));
        #endif
        const bool dark_now = QApplication::palette().color(QPalette::Window).lightness() < 128;
        if (choice == 0 || dark_now == (choice == 2)) return;
        // It did not (yet): our own colours.
        QPalette p;
        for (size_t i = 0; i < count; ++i)
            p.setColor(QPalette::All, static_cast<QPalette::ColorRole>(roles[3 * i]), QColor(QRgb(roles[3 * i + choice])));
        for (auto role : {QPalette::WindowText, QPalette::Text, QPalette::ButtonText})
            p.setColor(QPalette::Disabled, role, QColor(QRgb(disabled[choice - 1])));
        QApplication::setPalette(p);
    })
}
