//! Interface translations.

use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    French,
    Russian,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::English, Language::French, Language::Russian];

    /// Name of the language, in that language.
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::French => "Français",
            Language::Russian => "Русский",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::French => "fr",
            Language::Russian => "ru",
        }
    }

    pub fn from_code(code: &str) -> Option<Language> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The display language of Windows, or English if it is not translated.
    pub fn detect() -> Language {
        Self::from_langid(unsafe { GetUserDefaultUILanguage() })
    }

    fn from_langid(langid: u16) -> Language {
        // The low 10 bits are the primary language, the others the region.
        match langid & 0x3ff {
            0x0c => Language::French,
            0x19 => Language::Russian,
            _ => Language::English,
        }
    }
}

pub struct Strings {
    pub shortcut_action: &'static str,
    pub shortcut_keys: &'static str,
    pub start_with_windows: &'static str,
    pub language: &'static str,
    pub automatic: &'static str,
    pub background_hint: &'static str,
    pub menu_settings: &'static str,
    pub menu_quit: &'static str,
    pub error_startup_setting: &'static str,
    pub error_language_setting: &'static str,
    pub error_com: &'static str,
    pub error_unsupported: &'static str,
    pub error_already_running: &'static str,
    pub error_window: &'static str,
    pub error_hotkeys: &'static str,
}

static ENGLISH: Strings = Strings {
    shortcut_action: "Move the active window and follow it",
    shortcut_keys: "Win + Ctrl + Shift + ← / →",
    start_with_windows: "Start with Windows",
    language: "Language",
    automatic: "Automatic",
    background_hint: "Closing this window keeps WindowPuller running. Its icon is near the clock.",
    menu_settings: "Settings",
    menu_quit: "Quit WindowPuller",
    error_startup_setting: "The startup setting could not be changed.",
    error_language_setting: "The language could not be saved.",
    error_com: "COM initialization failed.",
    error_unsupported: "The virtual desktop API is not available on this version of Windows (Windows 11 24H2 or later is required).",
    error_already_running: "Another instance is already running and could not be closed.",
    error_window: "The window could not be created.",
    error_hotkeys: "Win+Ctrl+Shift+Left/Right could not be registered. Another program may be using them.",
};

static FRENCH: Strings = Strings {
    shortcut_action: "Déplacer la fenêtre active et la suivre",
    shortcut_keys: "Win + Ctrl + Maj + ← / →",
    start_with_windows: "Lancer au démarrage de Windows",
    language: "Langue",
    automatic: "Automatique",
    background_hint: "Fermer cette fenêtre laisse WindowPuller actif. Son icône se trouve près de l'horloge.",
    menu_settings: "Paramètres",
    menu_quit: "Quitter WindowPuller",
    error_startup_setting: "Le lancement au démarrage n'a pas pu être modifié.",
    error_language_setting: "La langue n'a pas pu être enregistrée.",
    error_com: "L'initialisation de COM a échoué.",
    error_unsupported: "L'API des bureaux virtuels n'est pas disponible sur cette version de Windows (Windows 11 24H2 ou plus récent est requis).",
    error_already_running: "Une autre instance est déjà lancée et n'a pas pu être fermée.",
    error_window: "La fenêtre n'a pas pu être créée.",
    error_hotkeys: "Le raccourci Win+Ctrl+Maj+Gauche/Droite n'a pas pu être enregistré. Un autre programme l'utilise peut-être.",
};

static RUSSIAN: Strings = Strings {
    shortcut_action: "Переместить активное окно и перейти за ним",
    shortcut_keys: "Win + Ctrl + Shift + ← / →",
    start_with_windows: "Запускать вместе с Windows",
    language: "Язык",
    automatic: "Автоматически",
    background_hint: "После закрытия этого окна WindowPuller продолжит работать. Его значок находится рядом с часами.",
    menu_settings: "Настройки",
    menu_quit: "Выйти из WindowPuller",
    error_startup_setting: "Не удалось изменить параметр автозапуска.",
    error_language_setting: "Не удалось сохранить язык.",
    error_com: "Не удалось инициализировать COM.",
    error_unsupported: "API виртуальных рабочих столов недоступен в этой версии Windows (требуется Windows 11 24H2 или новее).",
    error_already_running: "Другой экземпляр уже запущен, и его не удалось закрыть.",
    error_window: "Не удалось создать окно.",
    error_hotkeys: "Не удалось зарегистрировать сочетание Win+Ctrl+Shift+Влево/Вправо. Возможно, его использует другая программа.",
};

static CURRENT: AtomicU8 = AtomicU8::new(Language::English as u8);

/// Uses the chosen language, or the one of Windows if there is none.
pub fn set_language(choice: Option<Language>) {
    let language = choice.unwrap_or_else(Language::detect);
    CURRENT.store(language as u8, Ordering::Relaxed);
}

/// The texts in the current language.
pub fn strings() -> &'static Strings {
    match Language::ALL[CURRENT.load(Ordering::Relaxed) as usize] {
        Language::English => &ENGLISH,
        Language::French => &FRENCH,
        Language::Russian => &RUSSIAN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_primary_language_in_any_region() {
        assert_eq!(Language::from_langid(0x040c), Language::French); // fr-FR
        assert_eq!(Language::from_langid(0x0c0c), Language::French); // fr-CA
        assert_eq!(Language::from_langid(0x0419), Language::Russian);
        assert_eq!(Language::from_langid(0x0809), Language::English); // en-GB
        assert_eq!(Language::from_langid(0x0407), Language::English); // de-DE
    }

    #[test]
    fn codes_round_trip() {
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(Language::from_code("auto"), None);
    }

    #[test]
    fn discriminants_match_the_order_of_all() {
        for (index, language) in Language::ALL.into_iter().enumerate() {
            assert_eq!(language as usize, index);
        }
    }
}
