//! Control over resolving families the database does not own.

use super::FontDatabase;

impl FontDatabase {
    /// Returns whether the installed system faces have already been scanned.
    pub fn system_fonts_loaded(&self) -> bool {
        self.system_loaded
    }

    /// Allows or forbids resolving a family this database does not own against the
    /// shared system database.
    ///
    /// The first such lookup scans every installed face (hundreds of MiB on a
    /// desktop), far too expensive to pay while measuring text; callers that only
    /// need stable metrics turn it off. The rasterizer keeps the shared database
    /// for per-glyph fallback either way (CSS Fonts 4 §5.2).
    pub fn set_allow_system_fallback(&mut self, allow: bool) {
        if self.allow_system_fallback != allow {
            self.allow_system_fallback = allow;
            self.fallback_glyph_cache
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clear();
        }
    }
}
