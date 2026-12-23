//! Decides which language each phrase of a meeting is in.
//!
//! Speech models guess the language again for every phrase, and a "sí" or a "bueno" is too short to
//! guess from: in a real Spanish meeting one phrase in nine came out in another language. So the
//! language of the meeting is remembered. Short phrases are read in it, and long ones, which models
//! recognise well, are listened to freely and can change it.

use whatlang::{Detector, Lang};

/// Shorter phrases follow the meeting; this one and longer are trusted to show a change of language.
const LONG_PHRASE_MS: u64 = 3_000;

/// The languages considered when the person has not picked theirs.
const COMMON: &[&str] = &["en", "es", "pt", "fr", "de", "it", "zh", "ja", "ko", "ar", "hi", "ru"];

/// ISO 639-1 codes and the names `whatlang` uses for them.
const CODES: &[(&str, &str)] = &[
    ("ar", "ara"), ("bg", "bul"), ("ca", "cat"), ("cs", "ces"), ("da", "dan"), ("de", "deu"), ("el", "ell"),
    ("en", "eng"), ("es", "spa"), ("et", "est"), ("fa", "pes"), ("fi", "fin"), ("fr", "fra"), ("he", "heb"),
    ("hi", "hin"), ("hr", "hrv"), ("hu", "hun"), ("id", "ind"), ("it", "ita"), ("ja", "jpn"), ("ko", "kor"),
    ("lt", "lit"), ("lv", "lav"), ("mk", "mkd"), ("nl", "nld"), ("pl", "pol"), ("pt", "por"), ("ro", "ron"),
    ("ru", "rus"), ("sk", "slk"), ("sl", "slv"), ("sv", "swe"), ("th", "tha"), ("tr", "tur"), ("uk", "ukr"),
    ("vi", "vie"), ("zh", "cmn"),
];

fn to_lang(code: &str) -> Option<Lang> {
    CODES.iter().find(|(iso, _)| *iso == code).and_then(|(_, name)| Lang::from_code(*name))
}

pub struct MeetingLanguage {
    /// Set when there is nothing to detect: the person chose a language, or speaks only one.
    fixed: Option<String>,
    /// The language being spoken, as far as is known.
    current: Option<String>,
    candidates: Vec<(String, Lang)>,
}

impl MeetingLanguage {
    /// `choice` is a code such as "es", or "auto" to detect among `spoken`.
    pub fn new(choice: &str, spoken: &[String]) -> Self {
        let choice = choice.trim().to_ascii_lowercase();
        let fixed = match spoken {
            _ if !choice.is_empty() && choice != "auto" => Some(choice),
            [only] => Some(only.clone()),
            _ => None,
        };
        let picked: Vec<String> =
            if spoken.is_empty() { COMMON.iter().map(|c| c.to_string()).collect() } else { spoken.to_vec() };
        let candidates: Vec<_> = picked.iter().filter_map(|c| Some((c.clone(), to_lang(c)?))).collect();
        // Text in a language that cannot be told apart would be taken for another one.
        let candidates = if candidates.len() == picked.len() { candidates } else { Vec::new() };
        let current = spoken.first().filter(|_| !candidates.is_empty()).cloned();
        Self { fixed, current, candidates }
    }

    /// The language to tell the model for a phrase this long; "auto" lets the model listen for it.
    pub fn hint(&self, phrase_ms: u64) -> String {
        let known = self.fixed.as_ref().or(self.current.as_ref().filter(|_| phrase_ms < LONG_PHRASE_MS));
        known.cloned().unwrap_or_else(|| "auto".into())
    }

    /// Learn from what the model wrote. Returns a language when the phrase should be read again in it.
    pub fn check(&mut self, text: &str, phrase_ms: u64) -> Option<String> {
        if self.fixed.is_some() || self.candidates.is_empty() || !text.chars().any(char::is_alphabetic) {
            return None;
        }
        if phrase_ms < LONG_PHRASE_MS {
            return None;
        }
        let expected: Vec<Lang> = self.candidates.iter().map(|(_, l)| *l).collect();
        let foreign = whatlang::detect(text).is_some_and(|i| i.is_reliable() && !expected.contains(&i.lang()));
        let heard = Detector::with_allowlist(expected).detect(text).map(|i| i.lang());
        match heard.and_then(|l| self.candidates.iter().find(|(_, c)| *c == l)) {
            Some((code, _)) if !foreign => {
                self.current = Some(code.clone());
                None
            }
            _ => self.current.clone(), // a language nobody here speaks
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spoken(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|c| c.to_string()).collect()
    }

    #[test]
    fn a_choice_or_a_single_language_is_never_guessed() {
        let mut m = MeetingLanguage::new("fr", &spoken(&["es", "en"]));
        assert_eq!(m.hint(8_000), "fr");
        assert_eq!(m.check("This is clearly an English sentence about the weather.", 8_000), None);
        assert_eq!(m.hint(500), "fr");
        assert_eq!(MeetingLanguage::new("auto", &spoken(&["es"])).hint(8_000), "es");
    }

    #[test]
    fn short_phrases_follow_the_meeting_and_long_ones_can_change_it() {
        let mut m = MeetingLanguage::new("auto", &spoken(&["es", "en"]));
        assert_eq!(m.hint(900), "es"); // the main language, before anything is heard
        assert_eq!(m.hint(6_000), "auto");
        assert_eq!(m.check("Let's look at the budget for next year before we decide.", 6_000), None);
        assert_eq!(m.hint(900), "en");
        assert_eq!(m.check("Entonces quedamos en que lo revisamos la próxima semana.", 6_000), None);
        assert_eq!(m.hint(900), "es");
        // A short phrase does not change it.
        assert_eq!(m.check("So yeah.", 900), None);
        assert_eq!(m.hint(900), "es");
    }

    #[test]
    fn a_language_nobody_speaks_is_read_again() {
        let mut m = MeetingLanguage::new("auto", &spoken(&["es", "en"]));
        assert_eq!(m.check("Мы должны были встретиться завтра утром в офисе.", 5_000).as_deref(), Some("es"));
        assert_eq!(m.check("...", 5_000), None);
        assert_eq!(m.hint(900), "es");
    }

    #[test]
    fn without_picked_languages_the_first_long_phrase_decides() {
        let mut m = MeetingLanguage::new("auto", &[]);
        assert_eq!(m.hint(900), "auto");
        m.check("Entonces quedamos en que lo revisamos la próxima semana con el equipo.", 6_000);
        assert_eq!(m.hint(900), "es");
    }

    #[test]
    fn languages_that_cannot_be_told_apart_leave_the_model_alone() {
        let mut m = MeetingLanguage::new("auto", &spoken(&["gl", "es"]));
        assert_eq!(m.hint(900), "auto");
        assert_eq!(m.check("Entonces quedamos en que lo revisamos la próxima semana.", 6_000), None);
    }

    #[test]
    fn every_code_is_known() {
        assert!(CODES.iter().all(|(iso, _)| to_lang(iso).is_some()));
    }
}
