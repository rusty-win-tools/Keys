use std::{
    fs, io,
    path::Path,
    sync::{Arc, Mutex},
};

#[path = r"..\..\..\src\design.rs"]
pub mod design;
#[path = r"..\..\..\src\output.rs"]
pub mod output;
#[path = r"..\..\..\src\synth.rs"]
pub mod synth;

// Adapt just the two shell services used by the original design and WASAPI modules.
// WinUI polls the worker's latest status instead of posting a repaint to a UI context.
extern crate self as pulse_ui;
pub mod egui {
    pub type Context = ();
}

pub struct Latest<T>(Mutex<Option<T>>);

impl<T> Latest<T> {
    pub fn new(_: &()) -> Arc<Self> {
        Arc::new(Self(Mutex::new(None)))
    }

    pub fn post(&self, value: T) {
        *self.0.lock().unwrap() = Some(value);
    }

    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap().take()
    }
}

pub fn save(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let pending = path.with_added_extension(format!("pending-{}", std::process::id()));
    fs::write(&pending, bytes)?;
    fs::rename(pending, path)
}
