//! Terminal output - bounded history, each chunk numbered.
use super::{SCROLLBACK_LIMIT, answered_queries};

#[derive(Clone, Debug)]
pub struct OutputChunk {
    pub sequence: u64,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Scrollback {
    chunks: Vec<PrintedChunk>,
    bytes: usize,
    sequence: u64,
}
struct PrintedChunk {
    output: OutputChunk,
    seen_live: bool,
}
impl Scrollback {
    pub(super) fn push(&mut self, bytes: &[u8], seen_live: bool) -> OutputChunk {
        self.sequence += 1;
        let output = OutputChunk {
            sequence: self.sequence,
            bytes: bytes.to_vec(),
        };
        self.chunks.push(PrintedChunk {
            output: output.clone(),
            seen_live,
        });
        self.bytes += bytes.len();
        while self.bytes > SCROLLBACK_LIMIT && self.chunks.len() > 1 {
            self.bytes -= self.chunks.remove(0).output.bytes.len();
        }
        output
    }
    /// The number of the last chunk printed, which tells whether anything has been since.
    pub(crate) fn last_sequence(&self) -> u64 {
        self.sequence
    }
    pub(super) fn replay(&self) -> Vec<u8> {
        let mut replay = Vec::with_capacity(self.bytes);
        for stretch in self
            .chunks
            .chunk_by(|before, after| before.seen_live == after.seen_live)
        {
            let printed: Vec<u8> = stretch
                .iter()
                .flat_map(|chunk| chunk.output.bytes.iter().copied())
                .collect();
            if stretch[0].seen_live {
                replay.extend(answered_queries::without_answered_queries(&printed));
            } else {
                replay.extend(printed);
            }
        }
        replay
    }
    /// Everything kept, for a terminal attaching now: what it replays, and the number of the
    /// last chunk in it.
    pub fn attachment(&self) -> OutputChunk {
        OutputChunk {
            sequence: self.sequence,
            bytes: self.replay(),
        }
    }
}
