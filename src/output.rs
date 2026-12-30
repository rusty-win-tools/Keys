use crate::{
    design::Design,
    synth::{RATE, Stroke, Synth},
};
use anyhow::{Result, ensure};
use pulse_ui::{Latest, egui};
use std::{
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        Media::{Audio::*, Multimedia::WAVE_FORMAT_IEEE_FLOAT},
        System::{
            Com::{
                CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
            },
            Threading::{CreateEventW, WaitForSingleObject},
        },
        UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW},
    },
    core::Owned,
};

pub fn animations_disabled() -> bool {
    let mut enabled = 1_i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast()),
            Default::default(),
        )
        .is_ok()
            && enabled == 0
    }
}

enum Message {
    Hit(Design, Stroke, Instant),
    Hush,
}

pub struct Output {
    send: Option<mpsc::Sender<Message>>,
    worker: Option<thread::JoinHandle<()>>,
    status: Arc<Latest<Result<(), String>>>,
}

impl Output {
    pub fn new(ctx: &egui::Context) -> Self {
        Self {
            send: None,
            worker: None,
            status: Latest::new(ctx),
        }
    }

    pub fn status(&self) -> Option<Result<(), String>> {
        self.status.take()
    }

    pub fn hit(&mut self, design: Design, stroke: Stroke) {
        if self.send.is_none() {
            let (tx, rx) = mpsc::channel();
            let status = self.status.clone();
            let worker = thread::Builder::new()
                .name("Keys output".into())
                .spawn(move || {
                    while let Ok(msg) = rx.recv() {
                        if let Message::Hit(..) = msg {
                            status.post(play(msg, &rx).map_err(|e| e.to_string()));
                        }
                    }
                });
            match worker {
                Ok(worker) => {
                    self.worker = Some(worker);
                    self.send = Some(tx);
                }
                Err(e) => return self.status.post(Err(e.to_string())),
            }
        }
        if let Some(tx) = &self.send {
            let _ = tx.send(Message::Hit(design, stroke, Instant::now()));
        }
    }

    pub fn hush(&self) {
        if let Some(tx) = &self.send {
            let _ = tx.send(Message::Hush);
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.send.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn play(first: Message, rx: &mpsc::Receiver<Message>) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let result = Endpoint::open().and_then(|stream| stream.play(first, rx));
    unsafe { CoUninitialize() };
    result
}

struct Endpoint {
    renderer: IAudioRenderClient,
    client: IAudioClient,
    event: Owned<HANDLE>,
    capacity: u32,
}

impl Endpoint {
    fn open() -> Result<Self> {
        // WASAPI converts our interleaved stereo floats to the mix format in shared mode.
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_NOPERSIST;
        unsafe {
            let event = Owned::new(CreateEventW(None, false, false, None)?);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, &format, None)?;
            client.SetEventHandle(*event)?;
            Ok(Self {
                renderer: client.GetService()?,
                capacity: client.GetBufferSize()?,
                client,
                event,
            })
        }
    }

    fn play(&self, first: Message, rx: &mpsc::Receiver<Message>) -> Result<()> {
        let mut upcoming = Some(first);
        let mut synth = Synth::default();
        let mut started = false;
        let mut last = None;
        loop {
            loop {
                let message = match upcoming.take().map(Ok).unwrap_or_else(|| rx.try_recv()) {
                    Ok(msg) => msg,
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                };
                match message {
                    Message::Hush => return Ok(()),
                    Message::Hit(design, stroke, when) => {
                        if when.elapsed() < Duration::from_millis(400) {
                            synth.strike(design, stroke);
                            last = Some(Instant::now());
                        }
                    }
                }
            }
            if last.is_none_or(|time| time.elapsed() > Duration::from_secs(1)) {
                return Ok(());
            }
            unsafe {
                let frames = self
                    .capacity
                    .saturating_sub(self.client.GetCurrentPadding()?);
                if frames != 0 {
                    // This buffer belongs to this thread until ReleaseBuffer, two f32s per frame.
                    let ptr = self.renderer.GetBuffer(frames)?.cast::<f32>();
                    synth.render(std::slice::from_raw_parts_mut(ptr, frames as usize * 2));
                    self.renderer.ReleaseBuffer(frames, 0)?;
                }
                if !started {
                    self.client.Start()?;
                    started = true;
                }
                ensure!(
                    WaitForSingleObject(*self.event, 400) == WAIT_OBJECT_0,
                    "The audio device stopped responding."
                );
            }
        }
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
