//! A WebM file written as it is recorded: VP8 picture on track 1, Opus
//! sound on track 2, in clusters that each start at a key picture. When it
//! is finished the length, the segment's size, an index of the clusters
//! (cues) and a table of contents (seek head) are filled in, so players can
//! show the length and jump anywhere. A file cut off before that still
//! plays from the start, as a browser's recording does.

use std::io::{self, Seek, SeekFrom, Write};

const SEGMENT: u32 = 0x1853_8067;
const SEEK_HEAD: u32 = 0x114D_9B74;
const INFO: u32 = 0x1549_A966;
const TRACKS: u32 = 0x1654_AE6B;
const CLUSTER: u32 = 0x1F43_B675;
const CUES: u32 = 0x1C53_BB6B;
const VOID: u32 = 0xEC;
/// Room at the start for the seek head, written when the file is finished.
const SEEK_ROOM: u64 = 100;
/// A block's time is 16 bits from its cluster's: start a new one before.
const LONGEST_CLUSTER: u64 = 30_000;

fn id_bytes(id: u32) -> Vec<u8> {
    let b = id.to_be_bytes();
    let skip = b.iter().take_while(|x| **x == 0).count().min(3);
    b[skip..].to_vec()
}

fn size_bytes(n: u64) -> Vec<u8> {
    let len = (1..=8).find(|l| n < (1u64 << (7 * l)) - 1).unwrap_or(8);
    let marked = n | (1u64 << (7 * len));
    marked.to_be_bytes()[8 - len..].to_vec()
}

fn el(id: u32, body: &[u8]) -> Vec<u8> {
    let mut out = id_bytes(id);
    out.extend(size_bytes(body.len() as u64));
    out.extend_from_slice(body);
    out
}

fn uint(id: u32, n: u64) -> Vec<u8> {
    let b = n.to_be_bytes();
    let skip = b.iter().take_while(|x| **x == 0).count().min(7);
    el(id, &b[skip..])
}

fn float(id: u32, f: f64) -> Vec<u8> {
    el(id, &f.to_be_bytes())
}

fn void(total: u64) -> Vec<u8> {
    let body = total.saturating_sub(9);
    let mut out = vec![VOID as u8];
    out.extend((body | (1u64 << 56)).to_be_bytes());
    out.extend(std::iter::repeat_n(0u8, body as usize));
    out
}

/// Opus's own header, which a player needs to start the decoder.
fn opus_head(pre_skip: u16, rate: u32) -> Vec<u8> {
    let mut h = b"OpusHead".to_vec();
    h.push(1);
    h.push(2);
    h.extend(pre_skip.to_le_bytes());
    h.extend(rate.to_le_bytes());
    h.extend([0, 0, 0]);
    h
}

fn tracks(width: u32, height: u32, pre_skip: u16) -> Vec<u8> {
    let video = [
        uint(0xD7, 1),
        uint(0x73C5, 1),
        uint(0x83, 1),
        el(0x86, b"V_VP8"),
        el(0xE0, &[uint(0xB0, width as u64), uint(0xBA, height as u64)].concat()),
    ]
    .concat();
    let audio = [
        uint(0xD7, 2),
        uint(0x73C5, 2),
        uint(0x83, 2),
        el(0x86, b"A_OPUS"),
        el(0x63A2, &opus_head(pre_skip, 48_000)),
        uint(0x56AA, pre_skip as u64 * 1_000_000_000 / 48_000),
        uint(0x56BB, 80_000_000),
        el(0xE1, &[float(0xB5, 48_000.), uint(0x9F, 2)].concat()),
    ]
    .concat();
    el(TRACKS, &[el(0xAE, &video), el(0xAE, &audio)].concat())
}

pub struct Webm<W: Write + Seek> {
    out: W,
    /// Where the segment's contents start: positions inside are from here.
    data_start: u64,
    duration_at: u64,
    info_at: u64,
    tracks_at: u64,
    cluster: Vec<u8>,
    cluster_ms: u64,
    cues: Vec<(u64, u64)>,
    last_ms: u64,
}

impl<W: Write + Seek> Webm<W> {
    pub fn new(mut out: W, width: u32, height: u32, pre_skip: u16) -> io::Result<Self> {
        let header = [
            uint(0x4286, 1),
            uint(0x42F7, 1),
            uint(0x42F2, 4),
            uint(0x42F3, 8),
            el(0x4282, b"webm"),
            uint(0x4287, 4),
            uint(0x4285, 2),
        ]
        .concat();
        out.write_all(&el(0x1A45_DFA3, &header))?;
        out.write_all(&id_bytes(SEGMENT))?;
        out.write_all(&[0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF])?;
        let data_start = out.stream_position()?;
        out.write_all(&void(SEEK_ROOM))?;
        let info_at = out.stream_position()? - data_start;
        let app = format!("Room {}", env!("CARGO_PKG_VERSION"));
        let head = [uint(0x2AD7B1, 1_000_000), el(0x4D80, app.as_bytes()), el(0x5741, app.as_bytes())].concat();
        // The length goes last in Info, so its place is known: its 8 bytes.
        let info = el(INFO, &[head, float(0x4489, 0.)].concat());
        out.write_all(&info)?;
        let duration_at = data_start + info_at + info.len() as u64 - 8;
        let tracks_at = out.stream_position()? - data_start;
        out.write_all(&tracks(width, height, pre_skip))?;
        Ok(Webm {
            out,
            data_start,
            duration_at,
            info_at,
            tracks_at,
            cluster: Vec::new(),
            cluster_ms: 0,
            cues: Vec::new(),
            last_ms: 0,
        })
    }

    /// A picture (track 1) or a piece of sound (track 2) at `ms`, written
    /// in the order they are shown.
    pub fn block(&mut self, track: u8, ms: u64, key: bool, data: &[u8]) -> io::Result<()> {
        let video_key = track == 1 && key;
        if self.cluster.is_empty() || video_key || ms.saturating_sub(self.cluster_ms) >= LONGEST_CLUSTER {
            self.flush()?;
            self.cluster_ms = ms;
            self.cluster = uint(0xE7, ms);
            if video_key {
                let at = self.out.stream_position()? - self.data_start;
                self.cues.push((ms, at));
            }
        }
        let rel = (ms.saturating_sub(self.cluster_ms) as i16).to_be_bytes();
        let mut body = vec![0x80 | track];
        body.extend(rel);
        body.push(if key { 0x80 } else { 0 });
        body.extend_from_slice(data);
        self.cluster.extend(el(0xA3, &body));
        self.last_ms = self.last_ms.max(ms);
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.cluster.is_empty() {
            let cluster = el(CLUSTER, &std::mem::take(&mut self.cluster));
            self.out.write_all(&cluster)?;
            self.out.flush()?;
        }
        Ok(())
    }

    /// The last cluster, then the length, cues and seek head.
    pub fn finish(mut self) -> io::Result<W> {
        self.flush()?;
        let cues_at = self.out.stream_position()? - self.data_start;
        let points: Vec<u8> = self
            .cues
            .iter()
            .flat_map(|(ms, at)| {
                el(0xBB, &[uint(0xB3, *ms), el(0xB7, &[uint(0xF7, 1), uint(0xF1, *at)].concat())].concat())
            })
            .collect();
        self.out.write_all(&el(CUES, &points))?;
        let end = self.out.stream_position()?;
        let seek = |id: u32, at: u64| el(0x4DBB, &[el(0x53AB, &id_bytes(id)), uint(0x53AC, at)].concat());
        let head =
            el(SEEK_HEAD, &[seek(INFO, self.info_at), seek(TRACKS, self.tracks_at), seek(CUES, cues_at)].concat());
        self.out.seek(SeekFrom::Start(self.data_start))?;
        self.out.write_all(&head)?;
        self.out.write_all(&void(SEEK_ROOM - head.len() as u64))?;
        self.out.seek(SeekFrom::Start(self.duration_at))?;
        self.out.write_all(&(self.last_ms as f64 + 20.).to_be_bytes())?;
        self.out.seek(SeekFrom::Start(self.data_start - 8))?;
        self.out.write_all(&((end - self.data_start) | (1u64 << 56)).to_be_bytes())?;
        self.out.seek(SeekFrom::Start(end))?;
        self.out.flush()?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn sizes_take_the_fewest_bytes() {
        assert_eq!(size_bytes(5), vec![0x85]);
        assert_eq!(size_bytes(200), vec![0x40, 200]);
        assert_eq!(id_bytes(0xA3), vec![0xA3]);
        assert_eq!(id_bytes(CLUSTER), vec![0x1F, 0x43, 0xB6, 0x75]);
        assert_eq!(void(20).len(), 20);
    }

    #[test]
    fn a_finished_file_knows_its_length() {
        let mut w = Webm::new(Cursor::new(Vec::new()), 64, 36, 312).unwrap();
        w.block(1, 0, true, &[0x10, 0, 0]).unwrap();
        w.block(2, 0, true, &[1, 2]).unwrap();
        w.block(2, 20, true, &[1, 2]).unwrap();
        w.block(1, 40, false, &[0x11, 0, 0]).unwrap();
        let bytes = w.finish().unwrap().into_inner();
        assert_eq!(&bytes[..4], &[0x1A, 0x45, 0xDF, 0xA3]);
        let find = |id: &[u8]| bytes.windows(id.len()).position(|w| w == id);
        assert!(find(&id_bytes(SEEK_HEAD)).is_some());
        assert!(find(&id_bytes(CUES)).is_some());
        assert!(find(b"OpusHead").is_some());
        assert!(find(&60f64.to_be_bytes()).is_some());
    }
}
