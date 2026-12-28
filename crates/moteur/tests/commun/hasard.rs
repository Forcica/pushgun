pub struct Hasard(u64);

impl Hasard {
    pub fn nouveau(graine: u64) -> Self {
        Hasard(graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn tirer(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }

    pub fn sous(&mut self, n: usize) -> usize {
        (self.tirer() % n as u64) as usize
    }

    #[allow(dead_code)]
    pub fn chance(&mut self, sur: usize) -> bool {
        self.sous(sur) == 0
    }
}
