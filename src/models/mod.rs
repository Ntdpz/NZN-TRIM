use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Video {
    pub path: PathBuf,
    pub bytes: u64,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub codec: String,
    pub stream: u32,
    pub(crate) data_tags: Vec<(u32, String)>,
    pub(crate) audio_codecs: Vec<String>,
}

impl Video {
    pub fn has_audio(&self) -> bool {
        !self.audio_codecs.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub start: f64,
    pub end: f64,
}

impl Range {
    pub fn validate(self, duration: f64) -> Result<Self, String> {
        if !self.start.is_finite()
            || !self.end.is_finite()
            || self.start < 0.0
            || self.end > duration
            || self.start >= self.end
        {
            return Err("Choose a start before the end, within the original duration.".into());
        }
        Ok(self)
    }

    pub fn duration(self) -> f64 {
        self.end - self.start
    }
}

#[derive(Debug)]
pub struct Exported {
    pub path: PathBuf,
    pub duration: f64,
    pub omitted_scene_data: bool,
}
