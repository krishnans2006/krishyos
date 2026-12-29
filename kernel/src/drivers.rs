pub(crate) mod uart;

pub(crate) trait Read {
    // Read at most buf.len() bytes, block if necessary for the first byte
    // Could read zero bytes if input ends
    // Return the number of bytes read
    fn read(&self, buf: &mut [u8]) -> usize;

    // Read until a newline, buffer is full, or input ends
    // Return the number of bytes read
    #[expect(dead_code)]
    fn read_line(&self, buf: &mut [u8]) -> usize {
        let mut byte = [0];

        for (i, slot) in buf.iter_mut().enumerate() {
            if self.read(&mut byte) == 0 || byte[0] == b'\n' {
                return i;
            }
            *slot = byte[0];
        }

        buf.len()
    }
}

pub(crate) trait Write: core::fmt::Write {
    fn write_byte(&mut self, byte: u8) -> core::fmt::Result;

    // write_str is provided by core::fmt::Write
}
