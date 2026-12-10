use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioCue {
    Footstep,
    Attack,
    EnemyAlert,
    EnemyAttack,
    PlayerHit,
    Hit,
    EnemyDeath,
    PlayerDeath,
    LevelUp,
    InventoryToggle,
    MinimapToggle,
    UiClick,
    UiHover,
}

#[derive(Clone, Copy)]
enum WaveKind {
    Sine,
    Triangle,
    Saw,
    Noise,
    ThumpNoise,
}

struct ActiveVoice {
    wave: WaveKind,
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    elapsed: f32,
    delay: f32,
    gain: f32,
    phase: f32,
}

impl ActiveVoice {
    fn new(
        wave: WaveKind,
        freq_start: f32,
        freq_end: f32,
        duration: f32,
        delay: f32,
        gain: f32,
    ) -> Self {
        Self {
            wave,
            freq_start,
            freq_end,
            duration: duration.max(0.005),
            elapsed: 0.0,
            delay,
            gain,
            phase: 0.0,
        }
    }
}

struct MixerState {
    voices: Vec<ActiveVoice>,
    rng_state: u32,
}

impl MixerState {
    fn next_noise(&mut self) -> f32 {
        // Xorshift32 rápido para ruído procedural sem alocações
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn push_voice(&mut self, voice: ActiveVoice) {
        if self.voices.len() >= 32 {
            self.voices.remove(0);
        }
        self.voices.push(voice);
    }
}

#[allow(dead_code)]
pub struct AudioSystem {
    mixer: Arc<Mutex<MixerState>>,
    master_volume_bits: Arc<AtomicU32>,
    _stream: Option<cpal::Stream>,
}

impl AudioSystem {
    pub fn new(master_volume: f32) -> Self {
        let mixer = Arc::new(Mutex::new(MixerState {
            voices: Vec::with_capacity(32),
            rng_state: 0x1234_5678,
        }));
        let master_volume_bits = Arc::new(AtomicU32::new(master_volume.clamp(0.0, 1.0).to_bits()));

        let stream = Self::init_stream(Arc::clone(&mixer), Arc::clone(&master_volume_bits));
        if stream.is_none() {
            log::warn!("AudioSystem: nenhum dispositivo de saída cpal disponível; rodando em modo silencioso.");
        }

        Self {
            mixer,
            master_volume_bits,
            _stream: stream,
        }
    }

    fn init_stream(
        mixer: Arc<Mutex<MixerState>>,
        volume_bits: Arc<AtomicU32>,
    ) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported_config = device.default_output_config().ok()?;
        let sample_format = supported_config.sample_format();
        let config: cpal::StreamConfig = supported_config.into();
        let sample_rate = config.sample_rate.0 as f32;
        let channels = config.channels as usize;

        let err_fn = |err| {
            log::warn!("Erro no stream de áudio cpal: {err}");
        };

        let stream = match sample_format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    Self::fill_buffer_f32(data, channels, sample_rate, &mixer, &volume_bits);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    Self::fill_buffer_i16(data, channels, sample_rate, &mixer, &volume_bits);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    Self::fill_buffer_u16(data, channels, sample_rate, &mixer, &volume_bits);
                },
                err_fn,
                None,
            ),
            _ => return None,
        };

        let stream = stream.ok()?;
        if stream.play().is_err() {
            return None;
        }
        log::info!(
            "AudioSystem cpal inicializado ({} Hz, {} canais, {:?})",
            sample_rate,
            channels,
            sample_format
        );
        Some(stream)
    }

    fn render_sample(state: &mut MixerState, dt: f32, master_vol: f32) -> f32 {
        let mut mix = 0.0f32;
        let mut i = 0;
        while i < state.voices.len() {
            let noise_val = state.next_noise();
            let v = &mut state.voices[i];

            if v.delay > 0.0 {
                v.delay -= dt;
                i += 1;
                continue;
            }

            let t = (v.elapsed / v.duration).clamp(0.0, 1.0);
            let freq = v.freq_start + (v.freq_end - v.freq_start) * t;
            v.phase = (v.phase + freq * dt) % 1.0;

            // Envelope suave (ataque rápido de 5% e decaimento exponencial/quadrático)
            let attack = (t / 0.06).min(1.0);
            let decay = (1.0 - t).powf(1.6);
            let env = attack * decay;

            let raw = match v.wave {
                WaveKind::Sine => (v.phase * TAU).sin(),
                WaveKind::Triangle => 1.0 - 4.0 * (v.phase - 0.5).abs(),
                WaveKind::Saw => 2.0 * v.phase - 1.0,
                WaveKind::Noise => noise_val,
                WaveKind::ThumpNoise => {
                    let thump = (v.phase * TAU).sin();
                    thump * 0.72 + noise_val * 0.28
                }
            };

            mix += raw * env * v.gain;
            v.elapsed += dt;

            if v.elapsed >= v.duration {
                state.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }

        (mix * master_vol).tanh()
    }

    fn fill_buffer_f32(
        data: &mut [f32],
        channels: usize,
        sample_rate: f32,
        mixer: &Arc<Mutex<MixerState>>,
        volume_bits: &Arc<AtomicU32>,
    ) {
        let master_vol = f32::from_bits(volume_bits.load(Ordering::Relaxed));
        let dt = 1.0 / sample_rate;
        let Ok(mut state) = mixer.try_lock() else {
            data.fill(0.0);
            return;
        };

        for frame in data.chunks_mut(channels.max(1)) {
            let s = Self::render_sample(&mut state, dt, master_vol);
            for out in frame.iter_mut() {
                *out = s;
            }
        }
    }

    fn fill_buffer_i16(
        data: &mut [i16],
        channels: usize,
        sample_rate: f32,
        mixer: &Arc<Mutex<MixerState>>,
        volume_bits: &Arc<AtomicU32>,
    ) {
        let master_vol = f32::from_bits(volume_bits.load(Ordering::Relaxed));
        let dt = 1.0 / sample_rate;
        let Ok(mut state) = mixer.try_lock() else {
            data.fill(0);
            return;
        };

        for frame in data.chunks_mut(channels.max(1)) {
            let s = (Self::render_sample(&mut state, dt, master_vol) * i16::MAX as f32) as i16;
            for out in frame.iter_mut() {
                *out = s;
            }
        }
    }

    fn fill_buffer_u16(
        data: &mut [u16],
        channels: usize,
        sample_rate: f32,
        mixer: &Arc<Mutex<MixerState>>,
        volume_bits: &Arc<AtomicU32>,
    ) {
        let master_vol = f32::from_bits(volume_bits.load(Ordering::Relaxed));
        let dt = 1.0 / sample_rate;
        let Ok(mut state) = mixer.try_lock() else {
            data.fill(u16::MAX / 2);
            return;
        };

        for frame in data.chunks_mut(channels.max(1)) {
            let s = ((Self::render_sample(&mut state, dt, master_vol) * 0.5 + 0.5)
                * u16::MAX as f32) as u16;
            for out in frame.iter_mut() {
                *out = s;
            }
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.master_volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn play(&self, cue: AudioCue) {
        let Ok(mut state) = self.mixer.lock() else {
            return;
        };

        let jitter = 0.94 + (state.next_noise() * 0.06 + 0.06);

        match cue {
            AudioCue::Footstep => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::ThumpNoise,
                    115.0 * jitter,
                    58.0,
                    0.08,
                    0.0,
                    0.18,
                ));
            }
            AudioCue::Attack => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Noise,
                    600.0,
                    200.0,
                    0.13,
                    0.0,
                    0.22,
                ));
                state.push_voice(ActiveVoice::new(
                    WaveKind::Triangle,
                    340.0 * jitter,
                    140.0,
                    0.12,
                    0.0,
                    0.24,
                ));
            }
            AudioCue::EnemyAlert => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Saw,
                    280.0,
                    440.0,
                    0.10,
                    0.0,
                    0.16,
                ));
                state.push_voice(ActiveVoice::new(
                    WaveKind::Triangle,
                    440.0,
                    620.0,
                    0.12,
                    0.07,
                    0.18,
                ));
            }
            AudioCue::EnemyAttack => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Saw,
                    190.0 * jitter,
                    85.0,
                    0.16,
                    0.0,
                    0.22,
                ));
            }
            AudioCue::PlayerHit => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::ThumpNoise,
                    170.0,
                    65.0,
                    0.18,
                    0.0,
                    0.34,
                ));
            }
            AudioCue::Hit => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::ThumpNoise,
                    260.0 * jitter,
                    110.0,
                    0.11,
                    0.0,
                    0.28,
                ));
            }
            AudioCue::EnemyDeath => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Saw,
                    240.0,
                    65.0,
                    0.32,
                    0.0,
                    0.25,
                ));
                state.push_voice(ActiveVoice::new(
                    WaveKind::Noise,
                    400.0,
                    120.0,
                    0.22,
                    0.04,
                    0.15,
                ));
            }
            AudioCue::PlayerDeath => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Saw,
                    220.0,
                    75.0,
                    0.55,
                    0.0,
                    0.30,
                ));
                state.push_voice(ActiveVoice::new(
                    WaveKind::Triangle,
                    165.0,
                    55.0,
                    0.65,
                    0.12,
                    0.28,
                ));
            }
            AudioCue::LevelUp => {
                // Arpejo ascendente C5 -> E5 -> G5 -> C6
                let notes = [523.25, 659.25, 783.99, 1046.50];
                for (idx, &freq) in notes.iter().enumerate() {
                    state.push_voice(ActiveVoice::new(
                        WaveKind::Triangle,
                        freq,
                        freq * 1.01,
                        0.22,
                        idx as f32 * 0.085,
                        0.24,
                    ));
                }
            }
            AudioCue::InventoryToggle => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Triangle,
                    420.0,
                    560.0,
                    0.07,
                    0.0,
                    0.16,
                ));
            }
            AudioCue::MinimapToggle => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Sine,
                    680.0,
                    880.0,
                    0.09,
                    0.0,
                    0.15,
                ));
            }
            AudioCue::UiClick => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Triangle,
                    720.0,
                    460.0,
                    0.045,
                    0.0,
                    0.18,
                ));
            }
            AudioCue::UiHover => {
                state.push_voice(ActiveVoice::new(
                    WaveKind::Sine,
                    980.0,
                    1040.0,
                    0.025,
                    0.0,
                    0.07,
                ));
            }
        }
    }
}
