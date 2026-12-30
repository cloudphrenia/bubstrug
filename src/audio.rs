use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};

const SOURCE_SAMPLE_RATE: f32 = 44100.0;

struct ActiveVoice {
    samples: Arc<Vec<f32>>,
    pos: f32,
    step: f32,
    gain: f32,
}

struct MixerState {
    voices: Vec<ActiveVoice>,
    master_volume: f32, // 0.0..=1.0
    enabled: bool,
}

pub struct AudioEngine {
    clips: HashMap<String, Arc<Vec<f32>>>,
    mixer: Arc<Mutex<MixerState>>,
    _stream: Option<cpal::Stream>,
    output_rate: f32,
}

fn decode_wav(bytes: &[u8]) -> Option<Arc<Vec<f32>>> {
    let reader = hound::WavReader::new(Cursor::new(bytes)).ok()?;
    let samples: Vec<f32> = reader
        .into_samples::<i16>()
        .filter_map(Result::ok)
        .map(|s| s as f32 / 32768.0)
        .collect();
    Some(Arc::new(samples))
}

impl AudioEngine {
    pub fn new(initial_volume_pct: f32, enabled: bool) -> Self {
        let mixer = Arc::new(Mutex::new(MixerState {
            voices: Vec::with_capacity(32),
            master_volume: (initial_volume_pct / 100.0).clamp(0.0, 1.0),
            enabled,
        }));

        let (stream, output_rate) = Self::init_cpal(Arc::clone(&mixer));

        Self {
            clips: HashMap::new(),
            mixer,
            _stream: stream,
            output_rate,
        }
    }

    pub fn load_from_cache(&mut self, cache_dir: &Path) {
        self.clips.clear();
        let wav_dir = cache_dir.join("wav");
        let Ok(entries) = fs::read_dir(&wav_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("wav") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if let Ok(bytes) = fs::read(&path) {
                if let Some(samples) = decode_wav(&bytes) {
                    self.clips.insert(stem.to_string(), samples);
                }
            }
        }
    }

    fn init_cpal(mixer: Arc<Mutex<MixerState>>) -> (Option<cpal::Stream>, f32) {
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            return (None, SOURCE_SAMPLE_RATE);
        };
        let Ok(supported) = device.default_output_config() else {
            return (None, SOURCE_SAMPLE_RATE);
        };
        let out_rate = supported.sample_rate().0 as f32;
        let channels = supported.channels() as usize;
        let config: cpal::StreamConfig = supported.into();

        let stream_res = device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                let mut state = match mixer.lock() {
                    Ok(g) => g,
                    Err(_) => {
                        data.fill(0.0);
                        return;
                    }
                };
                if !state.enabled || state.master_volume < 0.1 || state.voices.is_empty() {
                    data.fill(0.0);
                    return;
                }
                let master = state.master_volume;
                for frame in data.chunks_mut(channels) {
                    let mut mixed = 0.0f32;
                    let mut i = 0;
                    while i < state.voices.len() {
                        let v = &mut state.voices[i];
                        let idx = v.pos as usize;
                        if idx >= v.samples.len() {
                            state.voices.swap_remove(i);
                            continue;
                        }
                        let frac = v.pos - idx as f32;
                        let s0 = v.samples[idx];
                        let s1 = if idx + 1 < v.samples.len() {
                            v.samples[idx + 1]
                        } else {
                            0.0
                        };
                        mixed += (s0 + (s1 - s0) * frac) * v.gain;
                        v.pos += v.step;
                        i += 1;
                    }
                    let out = (mixed * master).clamp(-0.98, 0.98);
                    for ch in frame.iter_mut() {
                        *ch = out;
                    }
                }
            },
            |_err| {},
            None,
        );

        match stream_res {
            Ok(stream) => {
                let _ = stream.play();
                (Some(stream), out_rate)
            }
            Err(_) => (None, out_rate),
        }
    }

    pub fn set_volume(&self, volume_pct: f32, enabled: bool) {
        if let Ok(mut m) = self.mixer.lock() {
            m.master_volume = (volume_pct / 100.0).clamp(0.0, 1.0);
            m.enabled = enabled;
        }
    }

    pub fn play(&self, name: &str) {
        let Some(clip) = self.clips.get(name) else {
            return;
        };
        if let Ok(mut m) = self.mixer.lock() {
            if !m.enabled || m.master_volume < 0.1 {
                return;
            }
            if m.voices.len() >= 24 {
                m.voices.remove(0);
            }
            m.voices.push(ActiveVoice {
                samples: Arc::clone(clip),
                pos: 0.0,
                step: SOURCE_SAMPLE_RATE / self.output_rate,
                gain: 0.85,
            });
        }
    }

    pub fn stop_all(&self) {
        if let Ok(mut m) = self.mixer.lock() {
            m.voices.clear();
        }
    }
}
