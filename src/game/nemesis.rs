use chrono::{DateTime, Duration, Utc};

use crate::db::models::{NemesisEnemy, Room};

pub fn interval_days_for_tier(tier: i64) -> i64 {
    match tier {
        1 => 2,
        2 => 5,
        _ => 10,
    }
}

pub fn build_nemesis_name(topic: &str, tier: i64) -> String {
    let roman = match tier {
        1 => "I",
        2 => "II",
        _ => "III",
    };
    let short: String = topic.trim().chars().take(28).collect();
    format!("NEMESIS-{roman} // {}", short.to_uppercase())
}

pub fn promote_room_to_nemesis(
    subject_id: &str,
    room: &Room,
    existing: Option<&NemesisEnemy>,
    now: DateTime<Utc>,
) -> NemesisEnemy {
    if let Some(prev) = existing {
        let new_tier = (prev.tier + 1).min(3);
        let due_at = (now + Duration::days(interval_days_for_tier(new_tier))).to_rfc3339();
        return NemesisEnemy {
            id: prev.id.clone(),
            subject_id: prev.subject_id.clone(),
            rpg_name: build_nemesis_name(&prev.topic, new_tier),
            topic: prev.topic.clone(),
            prompt_markdown: prev.prompt_markdown.clone(),
            latex_display: prev.latex_display.clone(),
            sympy_expr: prev.sympy_expr.clone(),
            expected_units: prev.expected_units.clone(),
            solution_steps: prev.solution_steps.clone(),
            tier: new_tier,
            losses: prev.losses + 1,
            due_at,
            defeated_at: None,
        };
    }

    let due_at = (now + Duration::days(interval_days_for_tier(1))).to_rfc3339();
    NemesisEnemy {
        id: uuid::Uuid::new_v4().to_string(),
        subject_id: subject_id.to_string(),
        rpg_name: build_nemesis_name(&room.title, 1),
        topic: room.title.clone(),
        prompt_markdown: room.prompt_markdown.clone(),
        latex_display: room.latex_display.clone(),
        sympy_expr: room.sympy_expr.clone(),
        expected_units: room.expected_units.clone(),
        solution_steps: room.solution_steps.clone(),
        tier: 1,
        losses: 1,
        due_at,
        defeated_at: None,
    }
}

pub fn pick_due_nemesis(list: &[NemesisEnemy], now: DateTime<Utc>) -> Option<NemesisEnemy> {
    list.iter()
        .filter(|n| n.defeated_at.is_none())
        .filter(|n| {
            DateTime::parse_from_rfc3339(&n.due_at)
                .map(|d| d.with_timezone(&Utc) <= now)
                .unwrap_or(false)
        })
        .min_by_key(|n| n.due_at.clone())
        .cloned()
}

pub fn mark_defeated(mut enemy: NemesisEnemy, now: DateTime<Utc>) -> NemesisEnemy {
    enemy.defeated_at = Some(now.to_rfc3339());
    enemy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::RoomKind;

    fn sample_room() -> Room {
        Room {
            id: "rm".into(),
            run_id: "r".into(),
            room_index: 2,
            page_number: 2,
            kind: RoomKind::Miniboss,
            title: "Calkowanie przez czesci".into(),
            prompt_markdown: "Oblicz calke".into(),
            latex_display: r"\int x e^x dx".into(),
            sympy_expr: "x*exp(x) - exp(x)".into(),
            expected_units: String::new(),
            hints: vec![],
            solution_steps: vec!["u=x, dv=e^x".into()],
            crossroads_options: vec![],
            nemesis_id: None,
            time_limit_sec: 480,
            hints_used: 0,
            grade: None,
            status: "pending".into(),
            time_spent_sec: 0,
            card_png_path: String::new(),
        }
    }

    #[test]
    fn promotes_and_scales_nemesis_intervals() {
        let now = Utc::now();
        let room = sample_room();
        let n1 = promote_room_to_nemesis("matematyka", &room, None, now);
        assert_eq!(n1.tier, 1);
        assert!(n1.rpg_name.starts_with("NEMESIS-I //"));
        assert!(pick_due_nemesis(std::slice::from_ref(&n1), now).is_none());
        assert!(pick_due_nemesis(std::slice::from_ref(&n1), now + Duration::days(3)).is_some());

        let n2 = promote_room_to_nemesis("matematyka", &room, Some(&n1), now);
        assert_eq!(n2.tier, 2);
        assert_eq!(n2.losses, 2);
    }
}
