//! Deterministic bundled-font constructors.

use super::*;

impl FontDatabase {
    /// Loads the deterministic bundled fonts first (preserving bundled DejaVu priority
    /// for Latin and CSS generic families), then loads installed system fonts so
    /// per-glyph fallback can render CJK, Arabic, Hebrew, and emoji scripts.
    pub fn new_with_bundled_and_system_fonts() -> Self {
        let mut db = Self::new_with_bundled_fonts();
        db.load_system_fonts();
        db
    }
}

/// Bundled deterministic fonts used for reproducible rendering and tests:
/// `(file_name, bytes)` for DejaVu Sans regular + bold (Bitstream Vera / DejaVu
/// license in `assets/LICENSE-DejaVu.txt`).
pub const BUNDLED_FONTS: &[(&str, &[u8])] = &[
    (
        "DejaVuSans.ttf",
        include_bytes!("../../assets/DejaVuSans.ttf"),
    ),
    (
        "DejaVuSans-Bold.ttf",
        include_bytes!("../../assets/DejaVuSans-Bold.ttf"),
    ),
    // Chromium's Linux standard font is "Times New Roman", which fontconfig
    // resolves to Liberation Serif; the CSS initial `font-family` therefore asks
    // for a serif face on every page that authors no typography. Bundled-only
    // renders used to answer with the sans last resort, which is measurably wider
    // and wrong for exactly those legacy pages (the HN visual-parity gate exists
    // for that regression). Liberation Serif is metric-compatible with Times New
    // Roman and is what a system-fonts render picks anyway (#parity).
    (
        "LiberationSerif-Regular.ttf",
        include_bytes!("../../assets/LiberationSerif-Regular.ttf"),
    ),
    (
        "LiberationSerif-Bold.ttf",
        include_bytes!("../../assets/LiberationSerif-Bold.ttf"),
    ),
    // Chrome's Linux `sans-serif` is Arial, substituted by fontconfig with the
    // metric-compatible Liberation Sans; without it the bundled generic fell
    // through to DejaVu Sans, which is measurably wider (#live-parity).
    (
        "LiberationSans-Regular.ttf",
        include_bytes!("../../assets/LiberationSans-Regular.ttf"),
    ),
    (
        "LiberationSans-Bold.ttf",
        include_bytes!("../../assets/LiberationSans-Bold.ttf"),
    ),
    // Chrome's Linux `system-ui` is Noto Sans (CSS Fonts 4 §3.1), first in
    // SYSTEM_UI_FALLBACKS; without a bundled face the bundled-only render
    // fell through to DejaVu Sans, whose advances run ~7% wider and shift
    // every system-ui line (measured on example.com: ink 115px vs Chrome's
    // 107px). Bundling Noto makes the deterministic render pick the same
    // face Chrome picks here. SIL OFL 1.1 (`assets/LICENSE-Noto.txt`).
    (
        "NotoSans-Regular.ttf",
        include_bytes!("../../assets/NotoSans-Regular.ttf"),
    ),
    (
        "NotoSans-Bold.ttf",
        include_bytes!("../../assets/NotoSans-Bold.ttf"),
    ),
    // Chrome's Linux `monospace` is DejaVu Sans Mono; without a bundled face the
    // `pre`/`code` UA style degraded to the proportional sans last resort, so code
    // blocks on documentation pages were painted in the wrong font class.
    (
        "DejaVuSansMono.ttf",
        include_bytes!("../../assets/DejaVuSansMono.ttf"),
    ),
    (
        "DejaVuSansMono-Bold.ttf",
        include_bytes!("../../assets/DejaVuSansMono-Bold.ttf"),
    ),
];
