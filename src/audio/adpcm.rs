//! A small reader for IMA ADPCM WAV files (format tag 0x11), the format `scripts/build-sounds.py` writes.
//!
//! Layout: a RIFF/WAVE container with `fmt `, `fact` (the true sample count) and `data` chunks. The data is
//! a run of blocks of `block_align` bytes. Each block starts, per channel, with a 4-byte header: the first
//! sample as a little-endian i16, the step index, and a reserved byte. After the header come 4-bit codes,
//! low nibble first. The last block is padded, so the output is cut to the `fact` count.

/// Decoded mono audio.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub rate: u32,
    pub data: Vec<f32>,
}

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88,
    97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658,
    724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660,
    4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818,
    18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// The parts of a WAV file the decoder needs.
struct Wav<'a> {
    rate: u32,
    channels: u16,
    tag: u16,
    block: usize,
    fact: Option<usize>,
    data: &'a [u8],
}

fn chunks(b: &[u8]) -> Result<Wav<'_>, String> {
    if b.get(0..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") {
        return Err("not a RIFF/WAVE file".into());
    }
    let (mut fmt, mut fact, mut data) = (None, None, None);
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32_at(b, i + 4).ok_or("truncated chunk")? as usize;
        let body = b.get(i + 8..(i + 8 + len).min(b.len())).ok_or("truncated chunk")?;
        match id {
            b"fmt " => fmt = Some(body),
            b"fact" => fact = u32_at(body, 0).map(|n| n as usize),
            b"data" => data = Some(body),
            _ => {}
        }
        // Chunks are padded to an even length.
        i += 8 + len + (len & 1);
    }
    let fmt = fmt.ok_or("no fmt chunk")?;
    let bad = || "short fmt chunk".to_string();
    Ok(Wav {
        tag: u16_at(fmt, 0).ok_or_else(bad)?,
        channels: u16_at(fmt, 2).ok_or_else(bad)?,
        rate: u32_at(fmt, 4).ok_or_else(bad)?,
        block: u16_at(fmt, 12).ok_or_else(bad)? as usize,
        fact,
        data: data.ok_or("no data chunk")?,
    })
}

/// The sample count stored in the `fact` chunk.
pub fn fact(b: &[u8]) -> Option<usize> {
    chunks(b).ok()?.fact
}

/// Decodes every block, without cutting the padding off the last one.
fn blocks(w: &Wav) -> Vec<i16> {
    let mut out = Vec::with_capacity(w.data.len() * 2 + 1);
    for blk in w.data.chunks(w.block) {
        if blk.len() < 4 {
            break;
        }
        let mut pred = i32::from(i16::from_le_bytes([blk[0], blk[1]]));
        let mut idx = i32::from(blk[2]).clamp(0, 88);
        out.push(pred as i16);
        for &byte in &blk[4..] {
            for code in [byte & 0x0f, byte >> 4] {
                let step = STEPS[idx as usize];
                let mut diff = step >> 3;
                if code & 4 != 0 {
                    diff += step;
                }
                if code & 2 != 0 {
                    diff += step >> 1;
                }
                if code & 1 != 0 {
                    diff += step >> 2;
                }
                pred = if code & 8 != 0 { pred - diff } else { pred + diff }.clamp(-32768, 32767);
                idx = (idx + INDEX[code as usize]).clamp(0, 88);
                out.push(pred as i16);
            }
        }
    }
    out
}

/// Decodes a mono IMA ADPCM WAV file to samples in -1..1.
pub fn decode(b: &[u8]) -> Result<Clip, String> {
    let w = chunks(b)?;
    if w.tag != 0x11 {
        return Err(format!("format tag {:#x}, expected IMA ADPCM (0x11)", w.tag));
    }
    if w.channels != 1 {
        return Err(format!("{} channels, expected mono", w.channels));
    }
    if w.block < 5 {
        return Err(format!("block of {} bytes", w.block));
    }
    let mut s = blocks(&w);
    if let Some(n) = w.fact {
        if n > s.len() {
            return Err(format!("fact says {n} samples, data holds {}", s.len()));
        }
        s.truncate(n);
    }
    Ok(Clip { rate: w.rate, data: s.into_iter().map(|v| f32::from(v) / 32768.0).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encodes with the reference algorithm so the decoder can be checked against known input.
    fn encode(src: &[i16], block: usize) -> Vec<u8> {
        let per = (block - 4) * 2 + 1;
        let mut data = vec![];
        let mut idx = 0i32;
        for part in src.chunks(per) {
            let mut pred = i32::from(part[0]);
            data.extend_from_slice(&part[0].to_le_bytes());
            data.extend_from_slice(&[idx as u8, 0]);
            let mut codes = vec![];
            for &x in &part[1..] {
                let step = STEPS[idx as usize];
                let mut d = i32::from(x) - pred;
                let mut code = 0u8;
                if d < 0 {
                    code = 8;
                    d = -d;
                }
                let mut diff = step >> 3;
                for (bit, s) in [(4u8, step), (2, step >> 1), (1, step >> 2)] {
                    if d >= s {
                        code |= bit;
                        d -= s;
                        diff += s;
                    }
                }
                pred = if code & 8 != 0 { pred - diff } else { pred + diff }.clamp(-32768, 32767);
                idx = (idx + INDEX[code as usize]).clamp(0, 88);
                codes.push(code);
            }
            codes.resize(per - 1, 0);
            for p in codes.chunks(2) {
                data.push(p[0] | p[1] << 4);
            }
        }
        let mut f = b"RIFF\0\0\0\0WAVEfmt \x14\0\0\0".to_vec();
        f.extend_from_slice(&0x11u16.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&8000u32.to_le_bytes());
        f.extend_from_slice(&4000u32.to_le_bytes());
        f.extend_from_slice(&(block as u16).to_le_bytes());
        f.extend_from_slice(&[4, 0, 2, 0]);
        f.extend_from_slice(&(per as u16).to_le_bytes());
        f.extend_from_slice(b"fact\x04\0\0\0");
        f.extend_from_slice(&(src.len() as u32).to_le_bytes());
        f.extend_from_slice(b"data");
        f.extend_from_slice(&(data.len() as u32).to_le_bytes());
        f.extend_from_slice(&data);
        f
    }

    #[test]
    fn round_trips_a_tone() {
        let src: Vec<i16> = (0..3000)
            .map(|i| ((i as f32 * 0.05).sin() * 12000.0 + (i as f32 * 0.31).sin() * 3000.0) as i16)
            .collect();
        let c = decode(&encode(&src, 256)).expect("decodes");
        assert_eq!(c.rate, 8000);
        assert_eq!(c.data.len(), src.len(), "cut to the fact count");
        // The step size starts at its smallest, so allow the encoder a few samples to catch up.
        let err = c
            .data
            .iter()
            .zip(&src)
            .skip(40)
            .map(|(a, b)| (a * 32768.0 - f32::from(*b)).abs())
            .fold(0.0, f32::max);
        assert!(err < 900.0, "decoded close to the source (max error {err})");
    }

    #[test]
    fn rejects_other_formats() {
        let mut f = encode(&[0; 100], 64);
        f[20] = 1;
        assert!(decode(&f).is_err());
        assert!(decode(b"RIFFxxxxWAVE").is_err());
        assert!(decode(b"nonsense").is_err());
    }
}
