//! Hold-to-hide: while `\` is held only the scene shows; while Shift+`\`
//! is held the panels go but the status readouts (brand, file name, sim
//! time, frame and fps) stay. Releasing the key, or anything that could
//! swallow the release (the window or the root losing focus), brings the
//! interface back.

/// How much of the interface shows over the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chrome {
    /// Everything: panels, top bar, overlays.
    #[default]
    Shown,
    /// The status readouts only (Shift+`\` held).
    StatusOnly,
    /// The scene alone (`\` held).
    SceneOnly,
}

impl Chrome {
    /// Start as if a hide key were held, as the environment variable `var`
    /// says (`scene` or `status`), for screenshots. Unset or anything else
    /// shows everything.
    pub fn from_env(var: &str) -> Chrome {
        Chrome::parse(&std::env::var(var).unwrap_or_default())
    }

    /// `scene` hides everything but the scene, `status` keeps the status
    /// readouts; anything else shows everything.
    pub fn parse(value: &str) -> Chrome {
        match value.trim() {
            "scene" => Chrome::SceneOnly,
            "status" => Chrome::StatusOnly,
            _ => Chrome::Shown,
        }
    }

    /// A key went down while the root has the keyboard. Returns whether it
    /// was a hide key, so the caller stops it there.
    ///
    /// macOS reports Shift+`\` as `|` without Shift; other platforms may
    /// report `\` with Shift, so both spellings count.
    pub fn press(&mut self, key: &str, shift: bool) -> bool {
        *self = match (key, shift) {
            ("|", _) | ("\\", true) => Chrome::StatusOnly,
            ("\\", false) => Chrome::SceneOnly,
            _ => return false,
        };
        true
    }

    /// A key came up. Returns whether that brought the interface back.
    ///
    /// Shift may be let go first, so either spelling ends either mode.
    pub fn release(&mut self, key: &str) -> bool {
        if *self == Chrome::Shown || !matches!(key, "\\" | "|") {
            return false;
        }
        *self = Chrome::Shown;
        true
    }

    /// Bring everything back (focus lost). Returns whether anything was
    /// hidden.
    pub fn restore(&mut self) -> bool {
        let hidden = *self != Chrome::Shown;
        *self = Chrome::Shown;
        hidden
    }

    /// Whether panels, buttons and dialogs draw.
    pub fn panels(self) -> bool {
        self == Chrome::Shown
    }

    /// Whether the status readouts draw on their own (the panels hidden).
    pub fn status_only(self) -> bool {
        self == Chrome::StatusOnly
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backslash_hides_everything_and_shift_keeps_the_status() {
        let mut c = Chrome::default();
        assert!(c.press("\\", false));
        assert_eq!(c, Chrome::SceneOnly);
        assert!(!c.panels() && !c.status_only());
        let mut c = Chrome::default();
        assert!(c.press("|", false));
        assert_eq!(c, Chrome::StatusOnly);
        let mut c = Chrome::default();
        assert!(c.press("\\", true));
        assert!(c.status_only());
    }

    #[test]
    fn the_dev_hook_names_a_mode() {
        assert_eq!(Chrome::parse("scene"), Chrome::SceneOnly);
        assert_eq!(Chrome::parse(" status "), Chrome::StatusOnly);
        assert_eq!(Chrome::parse(""), Chrome::Shown);
        assert_eq!(Chrome::parse("bogus"), Chrome::Shown);
    }

    #[test]
    fn other_keys_neither_hide_nor_restore() {
        let mut c = Chrome::default();
        assert!(!c.press("a", false));
        assert!(c.panels());
        c.press("\\", false);
        assert!(!c.release("a"));
        assert_eq!(c, Chrome::SceneOnly);
    }

    #[test]
    fn either_spelling_releases_and_restore_reports_a_change() {
        let mut c = Chrome::default();
        c.press("|", false);
        // Shift let go before the key: the release reads `\`
        assert!(c.release("\\"));
        assert!(c.panels());
        assert!(!c.release("\\"), "nothing to bring back");
        c.press("\\", false);
        assert!(c.restore());
        assert!(!c.restore());
    }
}
