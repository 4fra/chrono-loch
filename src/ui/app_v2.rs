use std::thread;
use std::time::Instant;

use chrono::Utc;
use eframe::egui;

use crate::audio::{self, SoundCue};
use crate::db::models::{ChestRarity, RoomKind, RunMode};
use crate::db::v2_models::{DebriefSummary, TelemetryEntry};
use crate::game::{bag, bounties, cooldowns, mastery, progress_sync, relics, scoring};
use crate::ui::app::{ChronoLochApp, Tab};
use crate::ui::ascii_widgets::ScoreTally;
use crate::ui::shop_view::ShopAction;
use crate::ui::worker::WorkerResult;

pub(crate) struct ClearEvent {
    pub run_id: String,
    pub subject_id: String,
    pub source_ids: Vec<String>,
    pub kind: RoomKind,
    pub topic: String,
    pub grade: String,
    pub no_hints: bool,
    pub elapsed_sec: i64,
    pub limit_sec: i64,
    pub combo_before: i64,
    pub base_xp: i64,
    pub base_gold: i64,
    pub cleared_count: usize,
    pub dispelled: usize,
}

impl ChronoLochApp {
    pub(crate) fn reload_v2_state(&mut self) {
        let today = bounties::today_utc_key();
        let mut daily = self.db.list_bounties_for_date(&today).unwrap_or_default();
        if daily.is_empty() {
            daily = bounties::generate_daily_bounties(&today);
            for b in &daily {
                let _ = self.db.upsert_bounty(b);
            }
        }
        self.daily_bounties = daily;
        self.owned_relics = self.db.list_owned_relics().unwrap_or_default();
        if let Some(subj) = self.subjects.get(self.selected_subject_idx) {
            self.mastery_list = self.db.list_mastery(&subj.id).unwrap_or_default();
        }
    }

    pub(crate) fn trigger_start_spark(&mut self, ctx: &egui::Context) {
        let Some(subj) = self.subjects.get(self.selected_subject_idx).cloned() else { return };
        let src_ids: Vec<String> = self.selected_source_ids.iter().cloned().collect();
        let orientation = self.profile.settings.page_orientation.clone();
        let runs_dir = self.profile.settings.runs_dir.clone();
        let db = self.db.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        self.status_line = "WORKING // GENERATING 1-MIN SPARK...".to_string();
        thread::spawn(move || {
            let res = progress_sync::generate_spark_run(&db, &subj, &src_ids, &orientation, &runs_dir);
            let _ = tx.send(WorkerResult::RunGenerated(res));
            ctx.request_repaint();
        });
    }

    pub(crate) fn trigger_sync_nlm(&mut self, ctx: &egui::Context) {
        let Some(subj) = self.subjects.get(self.selected_subject_idx).cloned() else { return };
        let db = self.db.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        self.busy = true;
        self.status_line = format!("WORKING // SYNCING PROGRESS LOG TO NLM ({})", subj.name);
        thread::spawn(move || {
            let res = progress_sync::sync_subject_progress_to_nlm(&db, &subj);
            let _ = tx.send(WorkerResult::NlmSynced(res));
            ctx.request_repaint();
        });
    }

    pub(crate) fn handle_shop_action(&mut self, act: ShopAction) {
        match act {
            ShopAction::Buy(id) => {
                let Some(def) = relics::find_relic(&id) else { return };
                if self.profile.gold < def.cost_gold {
                    self.status_line = "ERR // NOT ENOUGH GOLD".into();
                    return;
                }
                self.profile.gold -= def.cost_gold;
                let auto_equip = relics::can_equip_more(&self.owned_relics);
                let _ = self.db.upsert_relic(&id, auto_equip);
                let _ = self.db.save_profile(&self.profile);
                self.owned_relics = self.db.list_owned_relics().unwrap_or_default();
                audio::play_cue(SoundCue::Clear, self.profile.settings.muted);
                self.status_line = format!(
                    "OK // BOUGHT {}{}",
                    def.name,
                    if auto_equip { " (EQUIPPED)" } else { " (IN STASH)" }
                );
            }
            ShopAction::ToggleEquip(id) => {
                let cur = self.owned_relics.iter().find(|(r, _)| r == &id).map(|(_, e)| *e).unwrap_or(false);
                if !cur && !relics::can_equip_more(&self.owned_relics) {
                    self.status_line = "ERR // MAX 3 RELICS EQUIPPED".into();
                    return;
                }
                let _ = self.db.upsert_relic(&id, !cur);
                self.owned_relics = self.db.list_owned_relics().unwrap_or_default();
                self.status_line = format!("OK // {} {}", id.to_uppercase(), if !cur { "EQUIPPED" } else { "UNEQUIPPED" });
            }
            ShopAction::BuyConsumable(id) => self.handle_buy_consumable(&id),
            ShopAction::BuyStreakFreeze => self.handle_buy_streak_freeze(),
        }
    }

    pub(crate) fn handle_claim_bounty(&mut self, bounty_id: &str) {
        let Some(mut b) = self.daily_bounties.iter().find(|x| x.id == bounty_id).cloned() else { return };
        if !bounties::can_claim(&b) {
            return;
        }
        b.claimed = true;
        let _ = self.db.upsert_bounty(&b);
        scoring::apply_xp_gold(&mut self.profile, b.reward_xp, b.reward_gold);
        let _ = self.db.save_profile(&self.profile);
        if let Some(ref rarity_str) = b.reward_chest {
            if let Some(subj) = self.subjects.get(self.selected_subject_idx) {
                let c = cooldowns::build_chest(&subj.id, ChestRarity::parse(rarity_str), Utc::now());
                let _ = self.db.upsert_chest(&c);
                self.chests = self.db.list_chests(false).unwrap_or_default();
            }
        }
        self.daily_bounties = self.db.list_bounties_for_date(&bounties::today_utc_key()).unwrap_or_default();
        audio::play_cue(SoundCue::Crit, self.profile.settings.muted);
        self.status_line = format!("OK // CLAIMED BOUNTY: {}", b.label);
    }

    pub(crate) fn record_v2_clear(&mut self, ev: ClearEvent) -> (i64, i64) {
        let now = Utc::now();
        let (mod_xp, mod_gold, rel_mult) = relics::apply_xp_gold_modifiers(
            &self.owned_relics, ev.base_xp, ev.base_gold, ev.elapsed_sec, ev.limit_sec, ev.combo_before,
        );
        let mut bonus_gold = 0;
        let mut bonus_xp = 0;
        if ev.kind == RoomKind::Nemesis && relics::has_equipped(&self.owned_relics, "vendetta_sigil") {
            bonus_gold += 100;
        }
        if ev.dispelled > 0 && relics::has_equipped(&self.owned_relics, "curse_eater") {
            bonus_xp += 150;
            let c = cooldowns::build_chest(&ev.subject_id, ChestRarity::Silver, now);
            let _ = self.db.upsert_chest(&c);
            self.chests = self.db.list_chests(false).unwrap_or_default();
        }
        let room_id = self.active_run.as_ref().and_then(|(_, rs)| rs.get(self.current_room_idx)).map(|r| r.id.clone()).unwrap_or_default();
        let (xp, gold) = self.on_v3_room_cleared(&room_id, mod_xp + bonus_xp, mod_gold + bonus_gold);

        let mut run_bag = self.db.get_run_bag(&ev.run_id).ok().flatten().unwrap_or_else(|| bag::new_bag(&ev.run_id));
        bag::add_room_loot(&mut run_bag, xp, gold, ev.cleared_count);
        let _ = self.db.upsert_run_bag(&run_bag);
        self.active_bag = Some(run_bag);

        for sid in &ev.source_ids {
            let title = self.ranked_sources.iter().find(|s| &s.id == sid).map(|s| s.title.as_str()).unwrap_or(sid.as_str());
            let prev = self.mastery_list.iter().find(|m| &m.source_id == sid);
            let next = mastery::update_mastery(prev, sid, &ev.subject_id, title, &ev.grade, now);
            let _ = self.db.upsert_mastery(&next);
        }
        self.mastery_list = self.db.list_mastery(&ev.subject_id).unwrap_or_default();

        let _ = self.db.insert_telemetry(&TelemetryEntry {
            id: uuid::Uuid::new_v4().to_string(),
            subject_id: ev.subject_id,
            topic: ev.topic,
            grade: ev.grade.clone(),
            mistake_tag: None,
            source_ids: ev.source_ids,
            recorded_at: now.to_rfc3339(),
        });

        let is_boss_nem = matches!(ev.kind, RoomKind::Boss | RoomKind::Nemesis);
        if bounties::advance_bounties(&mut self.daily_bounties, ev.no_hints, ev.grade == "S", is_boss_nem) {
            for b in &self.daily_bounties { let _ = self.db.upsert_bounty(b); }
        }

        let grade_mult = match ev.grade.as_str() { "S" => 1.35, "A" => 1.15, "B" => 1.0, "C" => 0.8, _ => 0.0 };
        let combo_mult = 1.0 + (ev.combo_before.min(5) as f64) * 0.1;
        self.score_tally = Some(ScoreTally {
            started_at: Instant::now(),
            room_label: ev.kind.label().to_string(),
            base_xp: (ev.base_xp as f64 / (grade_mult * combo_mult).max(0.1)).round() as i64,
            grade: ev.grade,
            grade_mult,
            combo_mult,
            relic_mult: rel_mult,
            final_xp: xp,
            final_gold: gold,
        });
        (xp, gold)
    }

    pub(crate) fn finalize_run_with_debrief(&mut self, cashed_out: bool, ctx: &egui::Context) {
        let Some((mut run, rooms)) = self.active_run.take() else { return };
        let now = Utc::now();
        let prev_level = self.profile.level;
        let run_bag = self.active_bag.take().unwrap_or_else(|| {
            let mut b = bag::new_bag(&run.id);
            b.base_xp = run.xp_earned;
            b.base_gold = run.gold_earned;
            b.multiplier = bag::multiplier_for_cleared_count(rooms.iter().filter(|r| r.status == "cleared").count());
            b
        });
        let shield_broken = run.hp_current <= 0 && !cashed_out;
        let (final_xp, final_gold) = bag::settle_bag(&run_bag, shield_broken);
        let mut final_bag = run_bag.clone();
        final_bag.cashed_out = true;
        let _ = self.db.upsert_run_bag(&final_bag);

        scoring::apply_xp_gold(&mut self.profile, final_xp, final_gold);
        let _ = self.db.save_profile(&self.profile);
        let leveled_up = self.profile.level > prev_level;

        run.status = if cashed_out { "cashed_out" } else { "completed" }.to_string();
        run.xp_earned = final_xp;
        run.gold_earned = final_gold;
        run.completed_at = Some(now.to_rfc3339());
        let _ = self.db.update_run(&run);

        let mut dropped_chest = None;
        let mut gate_lock_hours = None;
        let mut subj_name = run.subject_id.clone();
        if let Ok(Some(mut subj)) = self.db.get_subject(&run.subject_id) {
            subj_name = subj.name.clone();
            if run.mode == RunMode::Campaign && !cashed_out && !shield_broken {
                cooldowns::lock_next_floor(&mut subj, self.profile.settings.cooldown_hours, now);
                let _ = self.db.update_subject_progress(&subj);
                gate_lock_hours = Some(self.profile.settings.cooldown_hours);
                if self.chests.len() < cooldowns::MAX_CHEST_SLOTS {
                    let s_cnt = rooms.iter().filter(|r| r.grade.as_deref() == Some("S")).count();
                    let rarity = cooldowns::roll_chest_rarity(s_cnt, run.floor_number);
                    let chest = cooldowns::build_chest(&run.subject_id, rarity, now);
                    let _ = self.db.upsert_chest(&chest);
                    dropped_chest = Some(format!("{} CHEST", rarity.as_str().to_uppercase()));
                }
            }
        }
        if run.mode == RunMode::Disarm {
            if let Some(cid) = rooms.first().and_then(|r| r.nemesis_id.as_deref()).and_then(|t| t.strip_prefix("chest:")) {
                if let Some(mut c) = self.chests.iter().find(|x| x.id == cid).cloned() {
                    c.disarmed = true;
                    let _ = self.db.upsert_chest(&c);
                }
            }
        }

        if run.mode == RunMode::Exam && !shield_broken && rooms.iter().filter(|r| r.status == "cleared").count() >= 4 {
            let chest = cooldowns::build_chest(&run.subject_id, ChestRarity::Gold, now);
            let _ = self.db.upsert_chest(&chest);
            dropped_chest = Some("GOLD CHEST (EXAM)".to_string());
        }
        let cue = if leveled_up { SoundCue::LevelUp } else if cashed_out { SoundCue::CashOut } else { SoundCue::Lock };
        audio::play_cue(cue, self.profile.settings.muted);
        let pact_summary = crate::game::pacts::summary_label(&self.v3.active_run_pacts);
        let mut summary = DebriefSummary {
            subject_name: subj_name, mode_label: run.mode.as_str().to_string(),
            rooms_cleared: rooms.iter().filter(|r| r.status == "cleared").count(), total_rooms: rooms.len(),
            base_xp: run_bag.base_xp, base_gold: run_bag.base_gold, multiplier: run_bag.multiplier,
            final_xp, final_gold, shield_broken, leveled_up, new_level: self.profile.level,
            dropped_chest, gate_lock_hours, nlm_sync_note: "SYNCING IN BACKGROUND...".to_string(),
            obsidian_export_note: String::new(), pact_summary, streak_days: self.v3.streak.current_days,
        };
        summary.obsidian_export_note = self.export_v3_obsidian(&run, &rooms, &summary);
        self.debrief = Some(summary);
        self.reload_meta();
        self.reload_v2_state();
        self.reload_v3_state();
        self.tab = Tab::Debrief;
        self.trigger_sync_nlm(ctx);
    }
}
