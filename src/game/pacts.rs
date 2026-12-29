#[derive(Debug, Clone, Copy)]
pub struct PactDef {
    pub id: &'static str,
    pub name: &'static str,
    pub bonus_label: &'static str,
    pub xp_bonus: f64,
    pub gold_bonus: f64,
}

pub const PACT_CATALOG: &[PactDef] = &[
    PactDef {
        id: "no_hints",
        name: "NO HINTS",
        bonus_label: "+25%G",
        xp_bonus: 0.0,
        gold_bonus: 0.25,
    },
    PactDef {
        id: "half_timer",
        name: "HALF TIMER",
        bonus_label: "+35%XP",
        xp_bonus: 0.35,
        gold_bonus: 0.0,
    },
    PactDef {
        id: "glass_shield",
        name: "1 HP GLASS",
        bonus_label: "+50%G",
        xp_bonus: 0.0,
        gold_bonus: 0.50,
    },
    PactDef {
        id: "no_retreat",
        name: "NO RETREAT",
        bonus_label: "+20%XP",
        xp_bonus: 0.20,
        gold_bonus: 0.0,
    },
];

pub fn has_pact(active: &[String], id: &str) -> bool {
    active.iter().any(|p| p == id)
}

pub fn compute_multipliers(active: &[String]) -> (f64, f64) {
    let mut xp_mult = 1.0;
    let mut gold_mult = 1.0;
    for def in PACT_CATALOG {
        if has_pact(active, def.id) {
            xp_mult += def.xp_bonus;
            gold_mult += def.gold_bonus;
        }
    }
    (xp_mult, gold_mult)
}

pub fn apply_pact_time_limit(base_sec: i64, active: &[String]) -> i64 {
    if has_pact(active, "half_timer") {
        (base_sec / 2).max(60)
    } else {
        base_sec
    }
}

pub fn apply_pact_hp(base_hp: i64, active: &[String]) -> i64 {
    if has_pact(active, "glass_shield") {
        1
    } else {
        base_hp
    }
}

pub fn summary_label(active: &[String]) -> String {
    if active.is_empty() {
        return "NONE".to_string();
    }
    let names: Vec<&str> = PACT_CATALOG
        .iter()
        .filter(|d| has_pact(active, d.id))
        .map(|d| d.name)
        .collect();
    if names.is_empty() {
        "NONE".to_string()
    } else {
        let (xm, gm) = compute_multipliers(active);
        format!("{} (XP x{xm:.2} / G x{gm:.2})", names.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipliers_timers_and_hp_constraints_work() {
        let active = vec!["half_timer".to_string(), "glass_shield".to_string()];
        let (xm, gm) = compute_multipliers(&active);
        assert!((xm - 1.35).abs() < 1e-6);
        assert!((gm - 1.50).abs() < 1e-6);
        assert_eq!(apply_pact_time_limit(180, &active), 90);
        assert_eq!(apply_pact_time_limit(80, &active), 60);
        assert_eq!(apply_pact_hp(3, &active), 1);
        assert!(!has_pact(&active, "no_hints"));
    }
}
