use crate::ai::vision_judge::JudgeResult;
use crate::db::models::{Room, Run};
use crate::sources::lecture_ranker::RankedSource;

pub enum WorkerResult {
    SourcesLoaded(Result<Vec<RankedSource>, String>),
    RunGenerated(Result<(Run, Vec<Room>), String>),
    Judged {
        room_id: String,
        result: Result<JudgeResult, String>,
    },
    CardRebuilt {
        room_id: String,
        card_png_path: String,
        xopp_path: String,
        error: Option<String>,
    },
    PluginInstalled(Result<String, String>),
    NlmSynced(Result<String, String>),
}
