//! Traders & quests — traveling traders with rotating stock, and quest givers
//! tied to the main arc.
//!
//! A [`Trader`] has a route, a stock list (items with prices), and gold. The
//! player can buy/sell. Quests are simple objective records: a description, a
//! target, and a completion condition. Quest state is tracked in the
//! [`QuestLog`]. All deterministic and allocation-light.

/// A tradeable item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemKind {
    pub id: u32,
    pub name: &'static str,
    pub price: u32,
    pub kind: ItemCategory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemCategory {
    Food,
    Water,
    Medicine,
    Battery,
    Tool,
    Ammo,
    Lore,
}

/// Well-known items. IDs are stable.
pub mod items {
    use super::{ItemCategory, ItemKind};
    pub const RATION: ItemKind = ItemKind { id: 1, name: "Ration", price: 12, kind: ItemCategory::Food };
    pub const WATER_CANTEEN: ItemKind = ItemKind { id: 2, name: "Water canteen", price: 8, kind: ItemCategory::Water };
    pub const MEDKIT: ItemKind = ItemKind { id: 3, name: "Medkit", price: 40, kind: ItemCategory::Medicine };
    pub const BATTERY: ItemKind = ItemKind { id: 4, name: "Battery", price: 20, kind: ItemCategory::Battery };
    pub const WRENCH: ItemKind = ItemKind { id: 5, name: "Wrench", price: 25, kind: ItemCategory::Tool };
    pub const ROPE: ItemKind = ItemKind { id: 6, name: "Rope", price: 18, kind: ItemCategory::Tool };
    pub const FLARE: ItemKind = ItemKind { id: 7, name: "Flare", price: 30, kind: ItemCategory::Ammo };
    pub const MAP_FRAGMENT: ItemKind = ItemKind { id: 8, name: "Map fragment", price: 60, kind: ItemCategory::Lore };
}

/// A trader with a stock of items and gold.
pub struct Trader {
    pub name: &'static str,
    pub x: i32,
    pub y: i32,
    /// Stock: (ItemKind, quantity).
    pub stock: Vec<(ItemKind, u32)>,
    pub gold: u32,
    /// Rotating stock index (changes stock on each visit).
    pub rotation: u32,
}

impl Trader {
    pub fn new(name: &'static str, x: i32, y: i32) -> Self {
        Trader {
            name,
            x,
            y,
            stock: Vec::new(),
            gold: 200,
            rotation: 0,
        }
    }

    /// Roll a fresh stock based on the rotation. Deterministic per rotation.
    pub fn roll_stock(&mut self, seed: u64) {
        let mut rng = crate::engine::world::prng::Rng::new(seed ^ (self.rotation as u64) * 0x9E37);
        self.stock.clear();
        // Always carry rations and water.
        self.stock.push((items::RATION, rng.range_i32(3, 8) as u32));
        self.stock.push((items::WATER_CANTEEN, rng.range_i32(2, 6) as u32));
        // Randomly carry other goods.
        let others = [
            items::MEDKIT,
            items::BATTERY,
            items::WRENCH,
            items::ROPE,
            items::FLARE,
            items::MAP_FRAGMENT,
        ];
        for item in others {
            if rng.next_u32() % 2 == 0 {
                self.stock.push((item, rng.range_i32(1, 4) as u32));
            }
        }
        self.rotation += 1;
    }

    /// Buy an item from the trader. Returns `true` on success.
    pub fn buy(&mut self, item: ItemKind, qty: u32, player_gold: u32) -> Option<u32> {
        let cost = item.price * qty;
        if player_gold < cost {
            return None;
        }
        // Find the stock entry.
        if let Some((_, stock_qty)) = self.stock.iter().find(|(k, _)| *k == item) {
            if *stock_qty < qty {
                return None;
            }
        }
        self.gold += cost;
        // Deduct from stock.
        if let Some((_, stock_qty)) = self.stock.iter_mut().find(|(k, _)| *k == item) {
            *stock_qty -= qty;
            if *stock_qty == 0 {
                self.stock.retain(|(k, _)| *k != item);
            }
        }
        Some(cost)
    }
}

/// A quest objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestObjective {
    /// Reach a world cell.
    ReachCell(i32, i32),
    /// Collect N units of an item.
    Collect(u32, u32),
    /// Defeat/clear a threat.
    ClearThreat,
    /// Repair a tower (main arc).
    RepairTower(u8),
}

/// A quest.
#[derive(Clone, Debug)]
pub struct Quest {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub objective: QuestObjective,
    pub active: bool,
    pub completed: bool,
}

/// The quest log: tracks active and completed quests.
pub struct QuestLog {
    pub quests: Vec<Quest>,
}

impl QuestLog {
    pub fn new() -> Self {
        QuestLog { quests: Vec::new() }
    }

    pub fn add(&mut self, quest: Quest) {
        self.quests.push(quest);
    }

    pub fn active(&self) -> impl Iterator<Item = &Quest> {
        self.quests.iter().filter(|q| q.active && !q.completed)
    }

    /// Check and complete quests whose objectives are satisfied. Returns the
    /// titles of quests newly completed.
    pub fn check(&mut self, player_cell: (i32, i32), collected: u32, towers_repaired: u8) -> Vec<String> {
        let mut newly_completed = Vec::new();
        for q in self.quests.iter_mut() {
            if !q.active || q.completed {
                continue;
            }
            let done = match q.objective {
                QuestObjective::ReachCell(x, y) => player_cell == (x, y),
                QuestObjective::Collect(id, _) => collected >= id,
                QuestObjective::ClearThreat => false, // set externally
                QuestObjective::RepairTower(t) => towers_repaired >= t,
            };
            if done {
                q.completed = true;
                newly_completed.push(q.title.clone());
            }
        }
        newly_completed
    }
}

impl Default for QuestLog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trader_rolls_stock() {
        let mut t = Trader::new("Wanderer", 128, 128);
        t.roll_stock(42);
        assert!(!t.stock.is_empty());
        assert!(t.stock.iter().any(|(i, _)| *i == items::RATION));
        assert!(t.stock.iter().any(|(i, _)| *i == items::WATER_CANTEEN));
    }

    #[test]
    fn trader_buy_deducts() {
        let mut t = Trader::new("Wanderer", 128, 128);
        t.stock.push((items::MEDKIT, 2));
        t.gold = 0;
        // Buy 1 medkit for 40.
        let r = t.buy(items::MEDKIT, 1, 100);
        assert!(r.is_some());
        assert_eq!(t.gold, 40);
        // Stock should now have 1.
        let left = t.stock.iter().find(|(i, _)| *i == items::MEDKIT).unwrap().1;
        assert_eq!(left, 1);
    }

    #[test]
    fn trader_buy_insufficient_gold() {
        let mut t = Trader::new("Wanderer", 128, 128);
        t.stock.push((items::MEDKIT, 2));
        assert!(t.buy(items::MEDKIT, 1, 10).is_none());
    }

    #[test]
    fn trader_buy_insufficient_stock() {
        let mut t = Trader::new("Wanderer", 128, 128);
        t.stock.push((items::MEDKIT, 1));
        assert!(t.buy(items::MEDKIT, 2, 100).is_none());
    }

    #[test]
    fn quest_reach_cell_completes() {
        let mut log = QuestLog::new();
        log.add(Quest {
            id: 1,
            title: "Reach the tower".into(),
            description: "Travel to the relay.".into(),
            objective: QuestObjective::ReachCell(128, 128),
            active: true,
            completed: false,
        });
        assert!(log.check((0, 0), 0, 0).is_empty());
        let done = log.check((128, 128), 0, 0);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0], "Reach the tower");
    }

    #[test]
    fn quest_collect_completes() {
        let mut log = QuestLog::new();
        log.add(Quest {
            id: 2,
            title: "Gather rations".into(),
            description: "Collect 3 rations.".into(),
            objective: QuestObjective::Collect(3, 1),
            active: true,
            completed: false,
        });
        assert!(log.check((0, 0), 2, 0).is_empty());
        assert_eq!(log.check((0, 0), 3, 0).len(), 1);
    }

    #[test]
    fn quest_repair_tower_completes() {
        let mut log = QuestLog::new();
        log.add(Quest {
            id: 3,
            title: "Repair tower 2".into(),
            description: "Re-energize relay #2.".into(),
            objective: QuestObjective::RepairTower(2),
            active: true,
            completed: false,
        });
        assert!(log.check((0, 0), 0, 1).is_empty());
        assert_eq!(log.check((0, 0), 0, 2).len(), 1);
    }
}
