use crc::{CRC_32_ISO_HDLC, Crc};
use serde::{Deserialize, Serialize};

const CRC32: Crc<u32> = Crc::<u32>::new(&CRC_32_ISO_HDLC);

mod base64_bytes {
    use base64::{Engine, prelude::BASE64_STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64_STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        BASE64_STANDARD
            .decode(String::deserialize(d)?)
            .map_err(D::Error::custom)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmwareSection {
    pub crc32: u32,
    #[serde(with = "base64_bytes")]
    pub binary: Vec<u8>,
}

impl FirmwareSection {
    pub fn new(binary: Vec<u8>) -> Self {
        let crc32 = CRC32.checksum(&binary);
        Self { crc32, binary }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmwareBundle {
    pub built_at: String,
    pub version: String,
    pub array: FirmwareSection,
    pub gateway: FirmwareSection,
}

impl FirmwareBundle {
    pub fn new(version: String, array: Vec<u8>, gateway: Vec<u8>) -> Self {
        Self {
            built_at: jiff::Timestamp::now()
                .strftime("%Y-%m-%dT%H:%M:%SZ")
                .to_string(),
            version,
            array: FirmwareSection::new(array),
            gateway: FirmwareSection::new(gateway),
        }
    }

    pub fn verify(&self) -> bool {
        CRC32.checksum(&self.array.binary) == self.array.crc32
            && CRC32.checksum(&self.gateway.binary) == self.gateway.crc32
    }
}
