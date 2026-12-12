use std::cell::Cell;
use std::ops::{Deref, DerefMut};

const LIMIT: usize = 2 << 20;
thread_local! {
    static INPUT: Cell<Vec<u8>> = const { Cell::new(Vec::new()) };
    static PACKED: Cell<Vec<u8>> = const { Cell::new(Vec::new()) };
}

pub(super) enum Source {
    Borrowed(&'static [u8]),
    Owned(Buffer),
}

impl Deref for Source {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Owned(buf) => buf,
        }
    }
}

// Readers overwrite every byte on success. Inflaters expose only their
// written prefix. Never pass a failed or partial read to a decoder.
pub(super) struct Buffer(
    Vec<u8>,
    &'static std::thread::LocalKey<Cell<Vec<u8>>>,
    usize,
);

impl Buffer {
    pub(super) fn truncate(&mut self, n: usize) {
        self.2 = self.2.min(n);
    }
    pub(super) fn take(size: usize, packed: bool) -> Self {
        let slot = if packed { &PACKED } else { &INPUT };
        let mut bytes = if size <= LIMIT {
            slot.take()
        } else {
            Vec::new()
        };
        if bytes.capacity() < size {
            bytes.reserve_exact(size - bytes.len());
        }
        // Keep the initialized tail for alternating large and small reads.
        if bytes.len() < size {
            bytes.resize(size, 0);
        }
        Self(bytes, slot, size)
    }
}

impl Deref for Buffer {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.0[..self.2]
    }
}

impl DerefMut for Buffer {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.0[..self.2]
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        if self.0.capacity() <= LIMIT {
            let _ = self
                .1
                .try_with(|slot| slot.set(std::mem::take(&mut self.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuse_and_isolation() {
        let mut input = Buffer::take(4096, false);
        input.fill(42);
        let ptr = input.as_ptr();
        let mut packed = Buffer::take(4096, true);
        packed.fill(7);
        packed.truncate(100);
        assert_eq!(input[0], 42);
        drop(input);
        let next = Buffer::take(128, false);
        assert_eq!(ptr, next.as_ptr());
        assert_eq!(next.len(), 128);
        assert_eq!(&packed[..], &[7; 100]);
    }

    #[test]
    fn oversized_does_not_evict() {
        let small = Buffer::take(256, true);
        let ptr = small.as_ptr();
        drop(small);
        drop(Buffer::take(LIMIT + 1, true));
        assert_eq!(Buffer::take(256, true).as_ptr(), ptr);
    }
}
