//! Codex — in-world documentation for game mechanics. Learning by doing:
//! entries are revealed as the player encounters systems, providing contextual
//! reference without intrusive popups.

use crate::engine::ui::localization::{I18n, Lang, t};

/// A codex entry: a title and body text, localized.
#[derive(Clone, Debug)]
pub struct CodexEntry {
    pub id: &'static str,
    pub title_en: &'static str,
    pub title_ru: &'static str,
    pub body_en: &'static str,
    pub body_ru: &'static str,
    /// Whether this entry has been discovered by the player.
    pub discovered: bool,
}

impl CodexEntry {
    pub fn new(id: &'static str, title_en: &'static str, title_ru: &'static str, body_en: &'static str, body_ru: &'static str) -> Self {
        CodexEntry {
            id,
            title_en,
            title_ru,
            body_en,
            body_ru,
            discovered: false,
        }
    }

    /// The localized title.
    pub fn title(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::English => self.title_en,
            Lang::Russian => self.title_ru,
        }
    }

    /// The localized body.
    pub fn body(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::English => self.body_en,
            Lang::Russian => self.body_ru,
        }
    }
}

/// The codex: a collection of entries, with discovery tracking.
pub struct Codex {
    entries: Vec<CodexEntry>,
    pub i18n: I18n,
}

impl Codex {
    pub fn new() -> Self {
        let mut entries = Vec::new();

        // Core mechanics.
        entries.push(CodexEntry::new(
            "movement",
            "Movement",
            "Движение",
            "Use WASD to move through the world. SHIFT sprints (drains stamina). C crouches for stealth or climbs when adjacent to a climbable surface. Each step costs stamina and provisions.",
            "Используйте WASD для движения по миру. SHIFT — бег (расходует выносливость). C — приседание для скрытности или подъём, если рядом есть поверхность для вскатывания. Каждый шаг расходует выносливость и провиант.",
        ));
        entries.push(CodexEntry::new(
            "survival",
            "Survival",
            "Выживание",
            "Five vitals govern survival: warmth, stamina, provisions, battery, and health. Cold biomes drain warmth; sprinting drains stamina; all movement drains provisions. Manage these by finding shelter, fire, food, and rest.",
            "Выживание управляется пятью показателями: тепло, выносливость, провиант, батарея и здоровье. Холодные биомы потребляют тепло; бег — выносливость; любое движение — провиант. Управляйте ими, находя укрытие, огонь, пищу и отдых.",
        ));
        entries.push(CodexEntry::new(
            "campfire",
            "Campfires",
            "Костры",
            "Campfires restore warmth and cook provisions. Approach a campfire to benefit from its warmth. They also provide light in the dark, making the night safer.",
            "Костры восстанавливают тепло и готовят провиант. Подойди к костру, чтобы воспользоваться его теплом. Они также дают свет в темноте, делая ночь безопаснее.",
        ));
        entries.push(CodexEntry::new(
            "weather",
            "Weather",
            "Погода",
            "Weather shifts dynamically: clear, fog, drizzle, rain, blizzard, and thunderstorm. Each affects visibility, warmth loss, and ambient sound. Thunderstorms bring lightning flashes that illuminate the world briefly.",
            "Погода动态变化: ясная, туман, моросящий дождь, дождь, метель и гроза. Каждое состояние влияет на видимость, потерю тепла и фоновый звук. Грозы приносят вспышки молний, кратковременно освещающие мир.",
        ));
        entries.push(CodexEntry::new(
            "radio",
            "Radio",
            "Радио",
            "Press R to toggle the radio. Tune with left/right arrows to find signals (towers, NPCs, SOS, storyline transmissions). Press SPACE to decode a received signal. The radio drains battery while active.",
            "Нажмите R для включения радио. Настраивайте частоту стрелками влево/вправо, чтобы найти сигналы (башни, NPC, SOS, сюжетные трансляции). Нажмите SPACE для расшифровки принятого сигнала. Радио расходует батарею при активации.",
        ));
        entries.push(CodexEntry::new(
            "map",
            "Map & Cartography",
            "Карта и картография",
            "Press M to open the full-screen map. Exploration reveals terrain (fog-of-war). Active towers reveal a radius of terrain around them. Place waypoints with N, remove with DEL, measure distance with CTRL.",
            "Нажмите M для открытия полноэкранной карты. Исследование раскрывает местность (туман войны). Активные башни раскрывают радиус местности вокруг себя. Устанавливайте отметки через N, удаляйте — DEL, измеряйте расстояние — CTRL.",
        ));
        entries.push(CodexEntry::new(
            "towers",
            "Tower Network",
            "Сеть башен",
            "Five towers form the main arc: Northgate, Eastfen, Highcrag, Westmoor, and Deepwater. Each tower has a unique puzzle (align relay, decode signal, route power, calibrate, handshake). Repair towers to activate them and restore fast travel.",
            "Пять башен образуют главную арку: Северные Ворота, Восточные Окраины, Высокий Утес, Западные Пустоши и Глубокая Вода. У каждой башни уникальная головоломка (выравнивание ретранслятора, расшифровка сигнала, маршрутизация мощности, калибровка, рукопожатие). Ремонтируйте башни для их активации и восстановления быстрого перемещения.",
        ));
        entries.push(CodexEntry::new(
            "traversal",
            "Traversal & Vehicles",
            "Перемещение и транспорт",
            "A rowboat allows crossing water; a rail dredge clears debris on rail lines for fast travel. Board the rowboat on water, ride the rail dredge on cleared tracks. Tower-to-tower fast travel unlocks after activating towers.",
            "Лодка позволяет пересекать воду; железнодорожный дредноут очищает завалы на путях для быстрого перемещения. Залезайте в лодку на воде, ездите на дредноуте по очищенным путям. Быстрое перемещение между башнями становится доступно после активации башен.",
        ));
        entries.push(CodexEntry::new(
            "stealth",
            "Stealth",
            "Скрытность",
            "Crouching (C) reduces detection. Enemies have a detection radius and awareness level. Stay out of their line of sight and reduce noise to avoid detection. Moving while crouched is slower but quieter.",
            "Приседание (C) снижает вероятность обнаружения. У врагов есть радиус обнаружения и уровень осознания. Держитесь вне их линии видимости и снижайте шум, чтобы избежать обнаружения. Движение в приседании медленнее, но тише.",
        ));
        entries.push(CodexEntry::new(
            "trader",
            "Trader & Economy",
            "Торговец и экономика",
            "The trader buys salvage and sells supplies. Complete quests for the trader to unlock better prices and new stock. Salvage found in the world (wreckage, machinery) can be sold for provisions and parts.",
            "Торговец покупает мусор и продает припасы. Выполняйте квесты для торговца, чтобы получить лучшие цены и новый ассортимент. Найденный в мире мусор (обломки, механизмы) можно продать для получения провианта и деталей.",
        ));
        entries.push(CodexEntry::new(
            "save",
            "Save System",
            "Система сохранения",
            "The game autosaves periodically. Manual saves go to slots 1-3. Quicksave (Q) saves instantly to a dedicated slot. All saves use atomic A/B writes with CRC32 verification, preventing corruption on crashes.",
            "Игра автоматически сохраняется периодически. Ручные сохранения идут в ячейки 1-3. Быстрое сохранение (Q) сохраняет мгновенно в отдельную ячейку. Все сохранения используют атомарную A/B запись с проверкой CRC32, предотвращая порчу при сбоях.",
        ));
        entries.push(CodexEntry::new(
            "ending",
            "The Ending",
            "Финал",
            "When all five towers are activated and the main arc quests are complete, the ending becomes available. The radio will receive a final transmission — tune to it and decode to trigger the ending sequence.",
            "Когда все пять башен активированы и квесты главной арки завершены, финал становится доступным. Радио примет финальную трансляцию — настройте её и расшифруйте, чтобы запустить финальную сцену.",
        ));

        Codex {
            entries,
            i18n: I18n::new(Lang::English),
        }
    }

    /// The number of codex entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the codex is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Get an entry by index.
    pub fn get(&self, idx: usize) -> Option<&CodexEntry> {
        self.entries.get(idx)
    }

    /// Get an entry by id.
    pub fn get_by_id(&self, id: &str) -> Option<&CodexEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Discover an entry by id. Returns true if newly discovered.
    pub fn discover(&mut self, id: &str) -> bool {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            if !e.discovered {
                e.discovered = true;
                return true;
            }
        }
        false
    }

    /// The number of discovered entries.
    pub fn discovered_count(&self) -> usize {
        self.entries.iter().filter(|e| e.discovered).count()
    }

    /// The fraction of discovered entries [0, 1].
    pub fn discovered_fraction(&self) -> f32 {
        if self.entries.is_empty() {
            return 0.0;
        }
        self.discovered_count() as f32 / self.entries.len() as f32
    }

    /// Switch the codex language.
    pub fn set_lang(&mut self, lang: Lang) {
        self.i18n.set_lang(lang);
    }

    /// The localized title for an entry.
    pub fn entry_title(&self, idx: usize) -> &'static str {
        match self.entries.get(idx) {
            Some(e) => e.title(self.i18n.lang),
            None => t(self.i18n.lang, "unknown"),
        }
    }

    /// The localized body for an entry.
    pub fn entry_body(&self, idx: usize) -> &'static str {
        match self.entries.get(idx) {
            Some(e) => e.body(self.i18n.lang),
            None => "",
        }
    }

    /// Whether an entry is discovered.
    pub fn is_discovered(&self, idx: usize) -> bool {
        self.entries.get(idx).map(|e| e.discovered).unwrap_or(false)
    }

    /// All entry ids.
    pub fn entry_ids(&self) -> Vec<&'static str> {
        self.entries.iter().map(|e| e.id).collect()
    }
}

impl Default for Codex {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_has_entries() {
        let c = Codex::new();
        assert!(c.len() > 5);
        assert!(!c.is_empty());
    }

    #[test]
    fn codex_starts_empty_discovery() {
        let c = Codex::new();
        assert_eq!(c.discovered_count(), 0);
        assert_eq!(c.discovered_fraction(), 0.0);
    }

    #[test]
    fn discover_marks_entry() {
        let mut c = Codex::new();
        assert!(c.discover("movement"));
        assert!(!c.discover("movement")); // already discovered
        assert_eq!(c.discovered_count(), 1);
    }

    #[test]
    fn get_by_id_works() {
        let c = Codex::new();
        let e = c.get_by_id("radio");
        assert!(e.is_some());
        assert_eq!(e.unwrap().title_en, "Radio");
    }

    #[test]
    fn get_by_id_missing_returns_none() {
        let c = Codex::new();
        assert!(c.get_by_id("nonexistent").is_none());
    }

    #[test]
    fn localized_titles() {
        let mut c = Codex::new();
        c.set_lang(Lang::English);
        assert_eq!(c.entry_title(0), "Movement");
        c.set_lang(Lang::Russian);
        assert_eq!(c.entry_title(0), "Движение");
    }

    #[test]
    fn localized_bodies() {
        let mut c = Codex::new();
        c.set_lang(Lang::English);
        assert!(c.entry_body(0).contains("WASD"));
        c.set_lang(Lang::Russian);
        assert!(c.entry_body(0).contains("WASD"));
    }

    #[test]
    fn discovered_fraction_increases() {
        let mut c = Codex::new();
        let before = c.discovered_fraction();
        c.discover("movement");
        c.discover("survival");
        assert!(c.discovered_fraction() > before);
    }

    #[test]
    fn is_discovered_works() {
        let mut c = Codex::new();
        assert!(!c.is_discovered(0));
        c.discover("movement");
        // Find the index of "movement"
        let idx = c.entry_ids().iter().position(|&id| id == "movement").unwrap();
        assert!(c.is_discovered(idx));
    }

    #[test]
    fn all_entries_have_both_languages() {
        let c = Codex::new();
        for e in &c.entries {
            assert!(!e.title_en.is_empty());
            assert!(!e.title_ru.is_empty());
            assert!(!e.body_en.is_empty());
            assert!(!e.body_ru.is_empty());
        }
    }
}
