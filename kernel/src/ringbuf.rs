pub(crate) struct RingBuf<T, const N: usize> {
    items: [Option<T>; N],
    head: usize,
    tail: usize,
}

impl<T, const N: usize> RingBuf<T, N> {
    pub(crate) const fn new() -> Self {
        assert!(N > 1);
        Self {
            items: [const { None }; N],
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

    /// Discard the item and return false when the buffer is full.
    pub(crate) fn push(&mut self, item: T) -> bool {
        if self.is_full() {
            return false;
        }

        self.items[self.tail] = Some(item);
        self.tail = (self.tail + 1) % N;
        true
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        let item = self.items[self.head].take()?;
        self.head = (self.head + 1) % N;
        Some(item)
    }

    pub(crate) fn read(&mut self, buf: &mut [T]) -> usize {
        for (i, slot) in buf.iter_mut().enumerate() {
            let Some(item) = self.pop() else {
                return i;
            };
            *slot = item;
        }
        buf.len()
    }
}
