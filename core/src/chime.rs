//! Los sonidos de Notchi: notas cortas y redondas, como de marimba, y una gota
//! para el agua. Se calculan aquí en vez de llevar archivos de audio.

/// Muestras por segundo.
const RATE: u32 = 44_100;
/// Lo que tarda una nota en sonar entera: sin esto, el altavoz chasquea.
const ATTACK_S: f32 = 0.005;
/// El final se va a cero en este tiempo, por lo mismo.
const RELEASE_S: f32 = 0.04;

/// Qué se anuncia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    /// Acabó la concentración: sube, se ha conseguido.
    FocusDone,
    /// Acabó el descanso: dos notas que llaman.
    BreakDone,
    /// La hora de una tarea.
    Task,
    /// Toca beber: dos gotas.
    Water,
    /// Llegó un aviso de otro programa: un toque corto, que llegan muchos.
    Note,
}

impl Chime {
    pub const ALL: [Chime; 5] = [Chime::FocusDone, Chime::BreakDone, Chime::Task, Chime::Water, Chime::Note];
}

/// Con qué se tocan: las mismas melodías, con otro instrumento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Bells,
    /// Madera: más grave, y se apaga enseguida.
    Marimba,
    /// Una copa: aguda y larga.
    Glass,
    /// Casi un silbido, sin golpe.
    Soft,
    /// Una consola de las de antes.
    Arcade,
}

impl Voice {
    pub const ALL: [Voice; 5] = [Voice::Bells, Voice::Marimba, Voice::Glass, Voice::Soft, Voice::Arcade];

    /// Cuánto sube o baja la melodía, lo que tarda en sonar entera (s) y
    /// cuánto se alarga cada nota.
    fn touch(self) -> (f32, f32, f32) {
        match self {
            Voice::Bells => (1.0, ATTACK_S, 1.0),
            Voice::Marimba => (0.5, ATTACK_S, 0.6),
            Voice::Glass => (2.0, 0.012, 1.15),
            Voice::Soft => (0.75, 0.05, 1.1),
            Voice::Arcade => (0.5, ATTACK_S, 0.7),
        }
    }

    /// La onda en `turn` (radianes) cuando de la nota queda `fade` (1 a 0).
    fn tone(self, turn: f32, fade: f32) -> f32 {
        let h = |n: f32| (n * turn).sin();
        match self {
            // Los armónicos se apagan antes: el golpe de la baqueta.
            Voice::Bells => h(1.0) * fade + 0.22 * h(2.0) * fade * fade + 0.10 * h(4.0) * fade.powi(5),
            Voice::Marimba => h(1.0) * fade * 1.15 + 0.28 * h(4.0) * fade.powi(4) + 0.08 * h(10.0) * fade.powi(9),
            Voice::Glass => 0.8 * h(1.0) * fade + 0.18 * h(2.76) * fade.powi(2) + 0.06 * h(5.4) * fade.powi(4),
            Voice::Soft => 1.05 * h(1.0) * fade + 0.06 * h(2.0) * fade * fade,
            // Una onda cuadrada sin sus agudos, que rascan.
            Voice::Arcade => 0.85 * (h(1.0) + h(3.0) / 3.0 + h(5.0) / 5.0) * fade,
        }
    }
}

/// Una nota: cuándo empieza (s), su frecuencia y a la que resbala (Hz), lo que
/// tarda en apagarse (s) y su fuerza (0 a 1).
struct Note {
    at: f32,
    hz: f32,
    to_hz: f32,
    decay: f32,
    gain: f32,
}

const fn note(at: f32, hz: f32, decay: f32, gain: f32) -> Note {
    Note {
        at,
        hz,
        to_hz: hz,
        decay,
        gain,
    }
}

const fn drop(at: f32, hz: f32, to_hz: f32, gain: f32) -> Note {
    Note {
        at,
        hz,
        to_hz,
        decay: 0.07,
        gain,
    }
}

const C5: f32 = 523.25;
const E5: f32 = 659.26;
const G5: f32 = 783.99;
const C6: f32 = 1046.5;
const G4: f32 = 392.0;
const A5: f32 = 880.0;

/// Las notas y lo que dura todo (s).
fn score(c: Chime) -> (Vec<Note>, f32) {
    match c {
        Chime::FocusDone => (
            vec![
                note(0.0, C5, 0.22, 0.26),
                note(0.11, E5, 0.22, 0.26),
                note(0.22, G5, 0.24, 0.26),
                note(0.33, C6, 0.34, 0.22),
            ],
            1.3,
        ),
        Chime::BreakDone => (vec![note(0.0, G4, 0.2, 0.32), note(0.16, C5, 0.3, 0.32)], 1.0),
        Chime::Task => (vec![note(0.0, E5, 0.16, 0.3), note(0.12, A5, 0.28, 0.28)], 0.9),
        Chime::Note => (vec![note(0.0, G5, 0.1, 0.22), note(0.09, C6, 0.18, 0.22)], 0.6),
        Chime::Water => (vec![drop(0.0, 420.0, 980.0, 0.4), drop(0.15, 560.0, 1300.0, 0.3)], 0.6),
    }
}

/// Las muestras de `c`, de -1 a 1.
fn samples(c: Chime, voice: Voice) -> Vec<f32> {
    // La gota es una gota con cualquiera: solo cambia su timbre.
    let (pitch, attack, long) = voice.touch();
    let pitch = if c == Chime::Water { 1.0 } else { pitch };
    let (notes, secs) = score(c);
    let n = (secs * RATE as f32) as usize;
    let mut out = vec![0.0f32; n];
    for note in notes {
        let start = (note.at * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for (i, s) in out.iter_mut().skip(start).enumerate() {
            let t = i as f32 / RATE as f32;
            // Las gotas resbalan hacia arriba mientras se apagan.
            let slide = 1.0 - (-t / 0.03).exp();
            let hz = note.hz + (note.to_hz - note.hz) * slide;
            // Sin volver a cero: los armónicos que no son enteros saltarían.
            phase += pitch * hz / RATE as f32;
            let turn = std::f32::consts::TAU * phase;
            let fade = (-t / (note.decay * long)).exp();
            *s += voice.tone(turn, fade) * note.gain * (t / attack).min(1.0);
        }
    }
    for (i, s) in out.iter_mut().rev().enumerate() {
        *s *= (i as f32 / RATE as f32 / RELEASE_S).min(1.0);
    }
    out
}

/// `c` como archivo WAV (PCM de 16 bits, mono), para `PlaySound`.
pub fn wav(c: Chime, voice: Voice) -> Vec<u8> {
    let samples = samples(c, voice);
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn each() -> impl Iterator<Item = (Chime, Voice)> {
        Voice::ALL.into_iter().flat_map(|v| Chime::ALL.map(|c| (c, v)))
    }

    #[test]
    fn short_and_never_loud() {
        for c in each() {
            let s = samples(c.0, c.1);
            let secs = s.len() as f32 / RATE as f32;
            assert!((0.4..=1.5).contains(&secs), "{c:?}: {secs} s");
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((0.2..0.7).contains(&peak), "{c:?}: {peak}");
        }
    }

    #[test]
    fn no_clicks() {
        for c in each() {
            let s = samples(c.0, c.1);
            assert!(
                s[0].abs() < 1e-3 && s[s.len() - 1].abs() < 1e-3,
                "{c:?}: empieza y acaba en silencio"
            );
            let jump = s.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(jump < 0.15, "{c:?}: {jump}");
        }
    }

    #[test]
    fn a_wav_windows_can_read() {
        for c in Chime::ALL {
            let w = wav(c, Voice::Bells);
            assert_eq!((&w[0..4], &w[8..16], &w[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
            let len = |at: usize| u32::from_le_bytes(w[at..at + 4].try_into().unwrap()) as usize;
            assert_eq!(len(4), w.len() - 8);
            assert_eq!(len(40), w.len() - 44);
        }
    }

    #[test]
    fn each_one_is_its_own() {
        let all: Vec<_> = each().map(|(c, v)| wav(c, v)).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a != b), "{i}");
        }
    }

    /// Para escucharlos: `CHIME_OUT=<carpeta> cargo test -p notchi-core -- --ignored listen`.
    #[test]
    #[ignore]
    fn listen() {
        let dir = std::path::PathBuf::from(std::env::var("CHIME_OUT").unwrap());
        for (c, v) in each() {
            std::fs::write(dir.join(format!("{v:?}-{c:?}.wav")), wav(c, v)).unwrap();
        }
    }
}
