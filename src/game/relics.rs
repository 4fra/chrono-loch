pub const MAX_EQUIPPED_RELICS: usize = 3;

#[derive(Debug, Clone, Copy)]
pub struct RelicDef {
    pub id: &'static str,
    pub name: &'static str,
    pub cost_gold: i64,
    pub effect: &'static str,
}

pub const RELIC_CATALOG: &[RelicDef] = &[
    RelicDef {
        id: "chronometer",
        name: "CHRONOMETER",
        cost_gold: 120,
        effect: "Clear under 60% time limit -> +40% XP",
    },
    RelicDef {
        id: "glass_cannon",
        name: "GLASS CANNON",
        cost_gold: 150,
        effect: "Start run with 2/2 HP, all XP & Gold x1.50",
    },
    RelicDef {
        id: "eulers_lens",
        name: "EULER'S LENS",
        cost_gold: 110,
        effect: "First hint per run costs 0G and preserves S rank",
    },
    RelicDef {
        id: "overclock",
        name: "OVERCLOCK",
        cost_gold: 140,
        effect: "Combo step +0.25x per room (instead of +0.10x)",
    },
    RelicDef {
        id: "vendetta_sigil",
        name: "VENDETTA SIGIL",
        cost_gold: 120,
        effect: "Defeating Nemesis grants +100G and +1 HP",
    },
    RelicDef {
        id: "curse_eater",
        name: "CURSE EATER",
        cost_gold: 130,
        effect: "Dispelling a Curse grants +150 XP and Silver Chest",
    },
];

pub fn find_relic(id: &str) -> Option<&'static RelicDef> {
    RELIC_CATALOG.iter().find(|r| r.id == id)
}

pub fn has_equipped(owned: &[(String, bool)], id: &str) -> bool {
    owned.iter().any(|(rid, eq)| *eq && rid == id)
}

pub fn equipped_count(owned: &[(String, bool)]) -> usize {
    owned.iter().filter(|(_, eq)| *eq).count()
}

pub fn can_equip_more(owned: &[(String, bool)]) -> bool {
    equipped_count(owned) < MAX_EQUIPPED_RELICS
}

pub fn starting_hp(owned: &[(String, bool)], base_hp: i64) -> i64 {
    if has_equipped(owned, "glass_cannon") {
        base_hp.min(2)
    } else {
        base_hp
    }
}

pub fn apply_xp_gold_modifiers(
    owned: &[(String, bool)],
    base_xp: i64,
    base_gold: i64,
    elapsed_sec: i64,
    limit_sec: i64,
    combo: i64,
) -> (i64, i64, f64) {
    let mut mult = 1.0_f64;
    let mut xp_mult = 1.0_f64;
    if has_equipped(owned, "overclock") {
        mult *= 1.0 + (combo.min(5) as f64) * 0.15;
    }
    if has_equipped(owned, "glass_cannon") {
        mult *= 1.5;
    }
    if has_equipped(owned, "chronometer") && limit_sec > 0 && elapsed_sec * 100 <= limit_sec * 60 {
        xp_mult *= 1.4;
    }
    let xp = ((base_xp as f64) * mult * xp_mult).round() as i64;
    let gold = ((base_gold as f64) * mult).round() as i64;
    (xp, gold, mult * xp_mult)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_three_slot_cap_and_modifiers() {
        let owned = vec![
            ("chronometer".into(), true),
            ("glass_cannon".into(), true),
            ("overclock".into(), true),
        ];
        assert!(!can_equip_more(&owned));
        assert_eq!(starting_hp(&owned, 3), 2);
        let (xp, gold, m) = apply_xp_gold_modifiers(&owned, 100, 50, 60, 180, 2);
        assert!(xp > 200);
        assert!(gold > 80);
        assert!(m > 2.0);
    }
}
