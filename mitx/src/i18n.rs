//! Bilingual UI helper: English (default) and Vietnamese.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Vi,
}

impl Lang {
    pub fn from_code(code: Option<&str>) -> Self {
        match code.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("vi" | "vn") => Self::Vi,
            _ => Self::En,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Vi => "vi",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Vi,
            Self::Vi => Self::En,
        }
    }

    pub fn window_title(self) -> &'static str {
        match self {
            Self::En => "MiTx · Meeting Hub",
            Self::Vi => "MiTx · Sổ tay Cuộc họp",
        }
    }

    #[inline]
    pub fn t(self, en: &'static str, vi: &'static str) -> &'static str {
        match self {
            Self::En => en,
            Self::Vi => vi,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_english_and_parses_codes() {
        assert_eq!(Lang::from_code(None), Lang::En);
        assert_eq!(Lang::from_code(Some("")), Lang::En);
        assert_eq!(Lang::from_code(Some("en")), Lang::En);
        assert_eq!(Lang::from_code(Some("fr")), Lang::En);
        assert_eq!(Lang::from_code(Some("vi")), Lang::Vi);
        assert_eq!(Lang::from_code(Some("VN")), Lang::Vi);
    }

    #[test]
    fn toggle_and_translate() {
        assert_eq!(Lang::En.toggle(), Lang::Vi);
        assert_eq!(Lang::Vi.toggle(), Lang::En);
        assert_eq!(Lang::En.code(), "en");
        assert_eq!(Lang::Vi.code(), "vi");
        assert_eq!(Lang::En.t("Meetings", "Cuộc họp"), "Meetings");
        assert_eq!(Lang::Vi.t("Meetings", "Cuộc họp"), "Cuộc họp");
    }
}
