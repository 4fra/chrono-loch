use crate::db::v2_models::RunBag;

pub const DEPTH_MULTIPLIERS: &[f64] = &[1.00, 1.25, 1.60, 2.00];

pub fn multiplier_for_cleared_count(cleared_count: usize) -> f64 {
    if cleared_count == 0 {
        return 1.00;
    }
    let idx = (cleared_count - 1).min(DEPTH_MULTIPLIERS.len() - 1);
    DEPTH_MULTIPLIERS[idx]
}

pub fn next_multiplier(current_cleared_count: usize) -> f64 {
    multiplier_for_cleared_count(current_cleared_count + 1)
}

pub fn new_bag(run_id: &str) -> RunBag {
    RunBag {
        run_id: run_id.to_string(),
        base_xp: 0,
        base_gold: 0,
        multiplier: 1.00,
        cashed_out: false,
    }
}

pub fn add_room_loot(bag: &mut RunBag, xp: i64, gold: i64, cleared_count: usize) {
    bag.base_xp += xp.max(0);
    bag.base_gold += gold.max(0);
    bag.multiplier = multiplier_for_cleared_count(cleared_count);
}

/// Final payout: if shield_broken is true, base loot is safe and only bonus multiplier is lost.
pub fn settle_bag(bag: &RunBag, shield_broken: bool) -> (i64, i64) {
    if shield_broken {
        (bag.base_xp, bag.base_gold)
    } else {
        let xp = ((bag.base_xp as f64) * bag.multiplier).round() as i64;
        let gold = ((bag.base_gold as f64) * bag.multiplier).round() as i64;
        (xp, gold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escalates_multiplier_and_protects_base_on_shield_break() {
        let mut bag = new_bag("r1");
        add_room_loot(&mut bag, 40, 20, 1);
        assert_eq!(bag.multiplier, 1.00);
        add_room_loot(&mut bag, 60, 60, 2);
        assert_eq!(bag.multiplier, 1.25);
        add_room_loot(&mut bag, 100, 80, 4);
        assert_eq!(bag.multiplier, 2.00);

        assert_eq!(settle_bag(&bag, false), (400, 320));
        assert_eq!(settle_bag(&bag, true), (200, 160));
    }
}
