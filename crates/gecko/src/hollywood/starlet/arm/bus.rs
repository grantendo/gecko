pub trait Bus {
    fn read8(&mut self, address: u32) -> u8;
    fn read16(&mut self, address: u32) -> u16;
    fn read32(&mut self, address: u32) -> u32;

    fn write8(&mut self, address: u32, value: u8);
    fn write16(&mut self, address: u32, value: u16);
    fn write32(&mut self, address: u32, value: u32);

    fn fetch16(&mut self, address: u32) -> u16;
    fn fetch32(&mut self, address: u32) -> u32;

    fn semihosting_write(&mut self, _bytes: &[u8]) -> Option<u32> {
        None
    }

    /// The JIT compiled code from this physical 4 KiB page (address >> 12): watch it for writes
    /// from outside the Starlet (the PowerPC, DMA).
    fn note_code_page(&mut self, _page: u32) {}

    /// Moves the watched pages written from outside the Starlet since the last call into `pages`.
    /// The Starlet's own stores don't count: like the ARM9, it invalidates its instruction cache
    /// after writing code.
    fn take_written_code_pages(&mut self, _pages: &mut Vec<u32>) {}

    /// The JIT dropped every block: stop watching all pages.
    fn forget_code_pages(&mut self) {}
}
