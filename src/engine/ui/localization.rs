//! Localization — string table for Russian + English, switchable live.
//!
//! Strict typography in both languages: no emoji, ASCII/Latin + Cyrillic
//! only. The [`Lang`] enum selects the active language; [`t()`] looks up a
//! string by key. The table is a flat map of keys to (en, ru) tuples.

/// Supported languages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    English,
    Russian,
}

impl Lang {
    pub fn from_code(code: &str) -> Lang {
        match code.to_lowercase().as_str() {
            "ru" | "russian" => Lang::Russian,
            _ => Lang::English,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Lang::English => "en",
            Lang::Russian => "ru",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Lang::English => "English",
            Lang::Russian => "Русский",
        }
    }
}

/// A translatable string: (english, russian).
pub struct Str {
    pub en: &'static str,
    pub ru: &'static str,
}

impl Str {
    pub const fn new(en: &'static str, ru: &'static str) -> Self {
        Str { en, ru }
    }
}

/// The string table.
pub const STRINGS: &[(&str, Str)] = &[
    ("new_game", Str::new("New Game", "Новая игра")),
    ("continue", Str::new("Continue", "Продолжить")),
    ("saves", Str::new("Saves", "Сохранения")),
    ("settings", Str::new("Settings", "Настройки")),
    ("exit", Str::new("Exit", "Выход")),
    ("language", Str::new("Language", "Язык")),
    ("master_volume", Str::new("Master Volume", "Громкость")),
    ("music_volume", Str::new("Music Volume", "Музыка")),
    ("sfx_volume", Str::new("Sound Effects", "Эффекты")),
    ("ambient_volume", Str::new("Ambient", "Атмосфера")),
    ("simplified_motion", Str::new("Simplified Motion", "Упрощённая анимация")),
    ("type_scale", Str::new("Type Scale", "Размер текста")),
    ("colorblind_safe", Str::new("Colorblind-Safe Palette", "Палитра для дальтоников")),
    ("map", Str::new("Map", "Карта")),
    ("radio", Str::new("Radio", "Радио")),
    ("inventory", Str::new("Inventory", "Инвентарь")),
    ("codex", Str::new("Codex", "Кодекс")),
    ("dialogue", Str::new("Dialogue", "Диалог")),
    ("save", Str::new("Save", "Сохранить")),
    ("load", Str::new("Load", "Загрузить")),
    ("delete", Str::new("Delete", "Удалить")),
    ("confirm", Str::new("Confirm", "Подтвердить")),
    ("cancel", Str::new("Cancel", "Отмена")),
    ("back", Str::new("Back", "Назад")),
    ("apply", Str::new("Apply", "Применить")),
    ("autosave", Str::new("Autosave", "Автосохранение")),
    ("quicksave", Str::new("Quicksave", "Быстрое сохранение")),
    ("slot", Str::new("Slot", "Ячейка")),
    ("no_saves", Str::new("No saves", "Нет сохранений")),
    ("empty", Str::new("(empty)", "(пусто)")),
    ("objective", Str::new("Objective", "Цель")),
    ("warmth", Str::new("Warmth", "Тепло")),
    ("stamina", Str::new("Stamina", "Выносливость")),
    ("provisions", Str::new("Provisions", "Провиант")),
    ("battery", Str::new("Battery", "Батарея")),
    ("health", Str::new("Health", "Здоровье")),
    ("coordinates", Str::new("Coords", "Координаты")),
    ("time", Str::new("Time", "Время")),
    ("danger", Str::new("Danger", "Опасность")),
    ("threat", Str::new("Threat", "Угроза")),
    ("menu", Str::new("Menu", "Меню")),
    ("map_hint", Str::new("M map · N waypoint · Del remove · Ctrl measure", "M карта · N отметка · Del удалить · Ctrl измерить")),
    ("radio_on", Str::new("Radio on. Tuning...", "Радио включено. Настройка...")),
    ("radio_off", Str::new("Radio off.", "Радио выключено.")),
    ("signal_decoded", Str::new("Signal decoded", "Сигнал расшифрован")),
    ("waypoint_placed", Str::new("Waypoint placed.", "Отметка установлена.")),
    ("waypoint_removed", Str::new("Waypoint removed.", "Отметка удалена.")),
    ("measure_start", Str::new("Measuring...", "Измерение...")),
    ("measure_cancel", Str::new("Measure cancelled.", "Измерение отменено.")),
    ("move_hint", Str::new("WASD move · SHIFT sprint · C crouch/climb · Q quit", "WASD движение · SHIFT бег · C присесть/взять · Q выход")),
    ("closed", Str::new("closed", "закрыта")),
    ("open", Str::new("open", "открыта")),
    ("unknown", Str::new("Unknown", "Неизвестно")),
    ("loading", Str::new("Loading...", "Загрузка...")),
    ("saved", Str::new("Game saved.", "Игра сохранена.")),
    ("loaded", Str::new("Game loaded.", "Игра загружена.")),
    ("delete_confirm", Str::new("Delete this save? This cannot be undone.", "Удалить это сохранение? Действие необратимо.")),
    ("inventory_empty", Str::new("Inventory is empty.", "Инвентарь пуст.")),
    ("codex_empty", Str::new("No codex entries yet.", "Записи кодекса отсутствуют.")),
    ("press_key", Str::new("Press a key", "Нажмите ключ")),
    ("north", Str::new("N", "С")),
    ("east", Str::new("E", "В")),
    ("south", Str::new("S", "Ю")),
    ("west", Str::new("W", "З")),
    ("tower_discovered", Str::new("Tower discovered", "Башня обнаружена")),
    ("tower_repairing", Str::new("Tower repairing", "Башня ремонтируется")),
    ("tower_active", Str::new("Tower active", "Башня активна")),
];

/// Look up a string by key for a given language. Returns the key itself if
/// not found (so missing translations degrade gracefully).
pub fn t(lang: Lang, key: &'static str) -> &'static str {
    for (k, s) in STRINGS.iter() {
        if *k == key {
            return match lang {
                Lang::English => s.en,
                Lang::Russian => s.ru,
            };
        }
    }
    key
}

/// A translation context that holds the current language.
#[derive(Clone, Copy, Debug)]
pub struct I18n {
    pub lang: Lang,
}

impl I18n {
    pub fn new(lang: Lang) -> Self {
        I18n { lang }
    }

    pub fn t(&self, key: &'static str) -> &'static str {
        t(self.lang, key)
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    pub fn toggle(&mut self) {
        self.lang = match self.lang {
            Lang::English => Lang::Russian,
            Lang::Russian => Lang::English,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_lookup() {
        assert_eq!(t(Lang::English, "new_game"), "New Game");
    }

    #[test]
    fn russian_lookup() {
        assert_eq!(t(Lang::Russian, "new_game"), "Новая игра");
    }

    #[test]
    fn unknown_key_returns_key() {
        assert_eq!(t(Lang::English, "nonexistent"), "nonexistent");
    }

    #[test]
    fn lang_from_code() {
        assert_eq!(Lang::from_code("ru"), Lang::Russian);
        assert_eq!(Lang::from_code("en"), Lang::English);
        assert_eq!(Lang::from_code("fr"), Lang::English);
    }

    #[test]
    fn i18n_toggle() {
        let mut i = I18n::new(Lang::English);
        assert_eq!(i.t("exit"), "Exit");
        i.toggle();
        assert_eq!(i.t("exit"), "Выход");
        i.toggle();
        assert_eq!(i.t("exit"), "Exit");
    }

    #[test]
    fn lang_codes() {
        assert_eq!(Lang::English.code(), "en");
        assert_eq!(Lang::Russian.code(), "ru");
    }

    #[test]
    fn lang_names() {
        assert_eq!(Lang::English.name(), "English");
        assert_eq!(Lang::Russian.name(), "Русский");
    }

    #[test]
    fn all_strings_have_both_langs() {
        for (k, s) in STRINGS.iter() {
            assert!(!s.en.is_empty(), "key {} has empty en", k);
            assert!(!s.ru.is_empty(), "key {} has empty ru", k);
        }
    }
}
