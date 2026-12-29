use chrono::Utc;

use crate::db::models::ChestRarity;
use crate::db::v2_models::DailyBounty;

pub fn today_utc_key() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

pub fn generate_daily_bounties(date_utc: &str) -> Vec<DailyBounty> {
    vec![
        DailyBounty {
            id: format!("{date_utc}:clean_solves"),
            date_utc: date_utc.to_string(),
            kind: "clean_solves".to_string(),
            label: "CLEAN SOLVES (NO HINTS)".to_string(),
            progress: 0,
            target: 3,
            reward_xp: 0,
            reward_gold: 80,
            reward_chest: None,
            claimed: false,
        },
        DailyBounty {
            id: format!("{date_utc}:s_ranks"),
            date_utc: date_utc.to_string(),
            kind: "s_ranks".to_string(),
            label: "S-RANK CLEARS".to_string(),
            progress: 0,
            target: 2,
            reward_xp: 120,
            reward_gold: 0,
            reward_chest: None,
            claimed: false,
        },
        DailyBounty {
            id: format!("{date_utc}:boss_or_nemesis"),
            date_utc: date_utc.to_string(),
            kind: "boss_or_nemesis".to_string(),
            label: "DEFEAT BOSS OR NEMESIS".to_string(),
            progress: 0,
            target: 1,
            reward_xp: 60,
            reward_gold: 40,
            reward_chest: Some(ChestRarity::Silver.as_str().to_string()),
            claimed: false,
        },
    ]
}

pub fn advance_bounties(
    bounties: &mut [DailyBounty],
    no_hints: bool,
    is_s_rank: bool,
    is_boss_or_nemesis: bool,
) -> bool {
    let mut changed = false;
    for b in bounties.iter_mut() {
        if b.claimed || b.progress >= b.target {
            continue;
        }
        let hit = match b.kind.as_str() {
            "clean_solves" => no_hints,
            "s_ranks" => is_s_rank,
            "boss_or_nemesis" => is_boss_or_nemesis,
            _ => false,
        };
        if hit {
            b.progress = (b.progress + 1).min(b.target);
            changed = true;
        }
    }
    changed
}

pub fn can_claim(b: &DailyBounty) -> bool {
    !b.claimed && b.progress >= b.target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_and_marks_claimable_once_target_hit() {
        let mut list = generate_daily_bounties("2026-12-29");
        assert_eq!(list.len(), 3);
        assert!(advance_bounties(&mut list, true, true, false));
        assert_eq!(list[0].progress, 1);
        assert_eq!(list[1].progress, 1);
        assert!(!can_claim(&list[1]));
        advance_bounties(&mut list, true, true, true);
        assert!(can_claim(&list[1]));
        assert!(can_claim(&list[2]));
    }
}
