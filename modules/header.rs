// Rust host reference for the mainnet header layout. No consensus checks.
#[derive(Debug, PartialEq)]
pub struct Header {
    pub version: u32,
    pub previous: [u8;32],
    pub merkle_root: [u8;32],
    pub commitment: [u8;32],
    pub time: u32,
    pub bits: u32,
    pub nonce: [u8;32],
    pub solution: [u8;1344],
}
impl Header {
    pub fn parse(b: &[u8]) -> Option<Self> {
        // Exactly one header, with canonical CompactSize(1344).
        if b.len()!=1487 || b[140..143]!=[0xfd,0x40,0x05] {return None}
        Some(Self {
            version:u32::from_le_bytes(b[..4].try_into().ok()?),
            previous:b[4..36].try_into().ok()?,
            merkle_root:b[36..68].try_into().ok()?,
            commitment:b[68..100].try_into().ok()?,
            time:u32::from_le_bytes(b[100..104].try_into().ok()?),
            bits:u32::from_le_bytes(b[104..108].try_into().ok()?),
            nonce:b[108..140].try_into().ok()?,
            solution:b[143..].try_into().ok()?,
        })
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b=self.version.to_le_bytes().to_vec();
        b.extend(self.previous);
        b.extend(self.merkle_root);
        b.extend(self.commitment);
        b.extend(self.time.to_le_bytes());
        b.extend(self.bits.to_le_bytes());
        b.extend(self.nonce);
        b.extend([0xfd,0x40,0x05]);
        b.extend(self.solution);
        b
    }
}
