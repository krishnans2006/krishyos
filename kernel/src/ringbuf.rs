pub(crate) struct RingBuf<const N: usize> {
    bytes: [u8; N],
    head: usize,
    tail: usize,
}

impl<const N: usize> RingBuf<N> {
    pub(crate) const fn new() -> Self {
        assert!(N > 1);
        Self {
            bytes: [0; N],
            head: 0,
            tail: 0,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.head == self.tail
    }

    pub(crate) fn is_full(&self) -> bool {
        (self.tail + 1) % N == self.head
    }

    pub(crate) fn push(&mut self, byte: u8) -> bool {
        if self.is_full() {
            return false;
        }

        self.bytes[self.tail] = byte;
        self.tail = (self.tail + 1) % N;
        true
    }

    pub(crate) fn pop(&mut self) -> Option<u8> {
        if self.is_empty() {
            return None;
        }

        let byte = self.bytes[self.head];
        self.head = (self.head + 1) % N;
        Some(byte)
    }

    pub(crate) fn read(&mut self, buf: &mut [u8]) -> usize {
        for (i, slot) in buf.iter_mut().enumerate() {
            let Some(byte) = self.pop() else {
                return i;
            };
            *slot = byte;
        }
        buf.len()
    }
}
