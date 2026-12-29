use std::path::PathBuf;
use std::thread;

use eframe::egui;

use crate::ai::ollama_judge::{self, OllamaJudgeRequest};
use crate::ai::vision_judge;
use crate::game::scoring;
use crate::ui::app::ChronoLochApp;
use crate::ui::worker::WorkerResult;
use crate::xopp::launcher;

impl ChronoLochApp {
    pub(crate) fn trigger_check_vision(&mut self, ctx: &egui::Context) {
        let Some((ref run, ref rooms)) = self.active_run else { return };
        let Some(room) = rooms.get(self.current_room_idx).cloned() else { return };
        if scoring::is_room_finalized(&room.status) {
            self.feedback = "Room already finalized — click NEXT ROOM / FINISH RUN.".to_string();
            self.feedback_ok = None;
            return;
        }
        let provider = self.profile.settings.vision_provider.clone();
        if provider == "off" {
            self.feedback = "Vision is disabled in CFG.".to_string();
            self.feedback_ok = None;
            return;
        }
        let xopp = PathBuf::from(&run.xopp_path);
        let key = self.profile.settings.gemini_api_key.clone();
        let ollama_url = self.profile.settings.ollama_url.clone();
        let ollama_model = self.profile.settings.ollama_model.clone();
        let elapsed = self.room_started_at.elapsed().as_secs() as i64;
        let tmp_dir = PathBuf::from(&self.profile.settings.runs_dir)
            .join(&run.id)
            .join("exports");

        self.busy = true;
        self.status_line = if provider == "ollama" {
            format!("WORKING // OLLAMA VISION ({ollama_model}) + SYMPY...")
        } else {
            "WORKING // EXPORTING XOPP & GEMINI VISION...".to_string()
        };
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let res = launcher::export_handwriting_png(&xopp, room.page_number, &tmp_dir).and_then(|png| {
                if provider == "ollama" {
                    ollama_judge::judge_tier2_ollama(&OllamaJudgeRequest {
                        ollama_url: &ollama_url,
                        model: &ollama_model,
                        png_path: &png,
                        expected_expr: &room.sympy_expr,
                        expected_units: &room.expected_units,
                        hints_used: room.hints_used,
                        elapsed_sec: elapsed,
                        limit_sec: room.time_limit_sec,
                    })
                } else {
                    vision_judge::judge_tier2_gemini(
                        &key,
                        &png,
                        &room.prompt_markdown,
                        &room.sympy_expr,
                        &room.solution_steps,
                    )
                }
            });
            let _ = tx.send(WorkerResult::Judged {
                room_id: room.id,
                result: res,
            });
            ctx.request_repaint();
        });
    }
}
