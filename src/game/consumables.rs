pub const STREAK_FREEZE_COST: i64 = 80;
pub const MAX_STREAK_FREEZES: i64 = 3;
pub const STEP_CHECK_COST: i64 = 10;

#[derive(Debug, Clone, Copy)]
pub struct ConsumableDef {
    pub id: &'static str,
    pub name: &'static str,
    pub cost_gold: i64,
    pub effect: &'static str,
}

pub const CONSUMABLE_CATALOG: &[ConsumableDef] = &[
    ConsumableDef {
        id: "time_freeze",
        name: "TIME FREEZE",
        cost_gold: 35,
        effect: "+60s timer freeze on current room",
    },
    ConsumableDef {
        id: "shield_patch",
        name: "SHIELD PATCH",
        cost_gold: 45,
        effect: "Restore +1 HP during active run",
    },
    ConsumableDef {
        id: "reroll",
        name: "REROLL SCROLL",
        cost_gold: 30,
        effect: "Replace current pending room task",
    },
    ConsumableDef {
        id: "double_down",
        name: "DOUBLE DOWN",
        cost_gold: 25,
        effect: "2x XP & Gold on current room (fail resets combo)",
    },
];

pub fn find_consumable(id: &str) -> Option<&'static ConsumableDef> {
    CONSUMABLE_CATALOG.iter().find(|c| c.id == id)
}

pub fn quantity_of(owned: &[(String, i64)], id: &str) -> i64 {
    owned
        .iter()
        .find(|(k, _)| k == id)
        .map(|(_, q)| *q)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_lookup_and_quantity_work() {
        assert_eq!(find_consumable("time_freeze").unwrap().cost_gold, 35);
        assert!(find_consumable("missing").is_none());
        let owned = vec![("reroll".to_string(), 2)];
        assert_eq!(quantity_of(&owned, "reroll"), 2);
        assert_eq!(quantity_of(&owned, "double_down"), 0);
    }
}
