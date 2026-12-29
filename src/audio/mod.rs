use std::thread;
use std::time::Duration;

use rodio::source::{SineWave, Source};
use rodio::{OutputStream, Sink};

#[derive(Debug, Clone, Copy)]
pub enum SoundCue {
    Portal,
    Clear,
    Crit,
    Hint,
    Fail,
    Lock,
    LevelUp,
    CashOut,
}

fn tones_for(cue: SoundCue) -> &'static [(f32, u64)] {
    match cue {
        SoundCue::Portal => &[(260.0, 55), (390.0, 70), (520.0, 90)],
        SoundCue::Clear => &[(440.0, 60), (554.0, 65), (659.0, 95)],
        SoundCue::Crit => &[(523.0, 50), (659.0, 50), (784.0, 60), (1046.0, 120)],
        SoundCue::Hint => &[(360.0, 55), (480.0, 60)],
        SoundCue::Fail => &[(220.0, 100), (165.0, 140)],
        SoundCue::Lock => &[(300.0, 60), (200.0, 110)],
        SoundCue::LevelUp => &[(440.0, 45), (554.0, 45), (659.0, 50), (880.0, 65), (1108.0, 130)],
        SoundCue::CashOut => &[(523.0, 40), (659.0, 40), (784.0, 50), (988.0, 90)],
    }
}

pub fn play_cue(cue: SoundCue, muted: bool) {
    if muted {
        return;
    }
    let notes = tones_for(cue);
    thread::spawn(move || {
        let Ok((_stream, handle)) = OutputStream::try_default() else {
            return;
        };
        let Ok(sink) = Sink::try_new(&handle) else {
            return;
        };
        for &(freq, ms) in notes {
            let src = SineWave::new(freq)
                .take_duration(Duration::from_millis(ms))
                .amplify(0.08);
            sink.append(src);
        }
        sink.sleep_until_end();
    });
}
