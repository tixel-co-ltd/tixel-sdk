use std::io::{Read, Write};

use crc::{CRC_32_ISO_HDLC, Crc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tixel_rs_core::protocol::FirmwareVersion;

const MAGIC: &[u8; 4] = b"TXLF";
const FORMAT_VERSION: u32 = 1;
const CRC32: Crc<u32> = Crc::<u32>::new(&CRC_32_ISO_HDLC);

#[derive(Debug, Error)]
pub enum BundleError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid magic: expected {expected:?}, found {found:?}")]
    InvalidMagic { expected: [u8; 4], found: [u8; 4] },
    #[error("Unsupported bundle format version: {0}")]
    UnsupportedVersion(u32),
    #[error("Header JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "Section CRC32 mismatch for `{section}`: expected {expected:#010x}, found {found:#010x}"
    )]
    SectionCrcMismatch {
        section: &'static str,
        expected: u32,
        found: u32,
    },
    #[error("Bundle CRC32 mismatch: expected {expected:#010x}, found {found:#010x}")]
    BundleCrcMismatch { expected: u32, found: u32 },
    #[error("Section `{0}` references bytes outside the bundle")]
    SectionOutOfBounds(&'static str),
    #[error("Section `{0}` is empty")]
    EmptySection(&'static str),
    #[error("Bundle truncated: expected at least {expected} bytes, found {found}")]
    Truncated { expected: usize, found: usize },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct VersionTriple {
    pub major: u8,
    pub minor: u8,
    pub patch: u16,
}

impl VersionTriple {
    pub const fn new(major: u8, minor: u8, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl From<FirmwareVersion> for VersionTriple {
    fn from(v: FirmwareVersion) -> Self {
        Self::new(v.major, v.minor, v.patch)
    }
}

impl From<VersionTriple> for FirmwareVersion {
    fn from(v: VersionTriple) -> Self {
        FirmwareVersion::new(v.major, v.minor, v.patch)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SectionMeta {
    version: VersionTriple,
    offset: u64,
    size: u64,
    crc32: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct HeaderJson {
    #[serde(default)]
    built_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    array: Option<SectionMeta>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gateway: Option<SectionMeta>,
}

#[derive(Debug, Clone)]
pub struct FirmwareSection {
    pub version: VersionTriple,
    pub binary: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct FirmwareBundle {
    pub built_at: String,
    pub array: Option<FirmwareSection>,
    pub gateway: Option<FirmwareSection>,
}

impl FirmwareBundle {
    pub fn read<R: Read>(mut reader: R) -> Result<Self, BundleError> {
        let mut all = Vec::new();
        reader.read_to_end(&mut all)?;
        Self::from_bytes(&all)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BundleError> {
        if bytes.len() < 16 {
            return Err(BundleError::Truncated {
                expected: 16,
                found: bytes.len(),
            });
        }

        let body_len = bytes.len() - 4;
        let mut found_magic = [0u8; 4];
        found_magic.copy_from_slice(&bytes[0..4]);
        if &found_magic != MAGIC {
            return Err(BundleError::InvalidMagic {
                expected: *MAGIC,
                found: found_magic,
            });
        }

        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if version != FORMAT_VERSION {
            return Err(BundleError::UnsupportedVersion(version));
        }

        let header_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let header_end = 12 + header_len;
        if header_end > body_len {
            return Err(BundleError::Truncated {
                expected: header_end + 4,
                found: bytes.len(),
            });
        }

        let header: HeaderJson = serde_json::from_slice(&bytes[12..header_end])?;

        let expected_crc = u32::from_le_bytes(bytes[body_len..body_len + 4].try_into().unwrap());
        let actual_crc = CRC32.checksum(&bytes[..body_len]);
        if actual_crc != expected_crc {
            return Err(BundleError::BundleCrcMismatch {
                expected: expected_crc,
                found: actual_crc,
            });
        }

        let array = if let Some(meta) = header.array {
            Some(load_section("array", &meta, bytes, body_len)?)
        } else {
            None
        };
        let gateway = if let Some(meta) = header.gateway {
            Some(load_section("gateway", &meta, bytes, body_len)?)
        } else {
            None
        };

        Ok(Self {
            built_at: header.built_at,
            array,
            gateway,
        })
    }

    pub fn write<W: Write>(&self, mut writer: W) -> Result<(), BundleError> {
        let bytes = self.to_bytes()?;
        writer.write_all(&bytes)?;
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, BundleError> {
        let mut header = HeaderJson {
            built_at: self.built_at.clone(),
            array: None,
            gateway: None,
        };

        let array_bin = self
            .array
            .as_ref()
            .map(|s| s.binary.as_slice())
            .unwrap_or(&[]);
        let gateway_bin = self
            .gateway
            .as_ref()
            .map(|s| s.binary.as_slice())
            .unwrap_or(&[]);

        if let Some(s) = &self.array {
            header.array = Some(SectionMeta {
                version: s.version,
                offset: 0,
                size: s.binary.len() as u64,
                crc32: CRC32.checksum(&s.binary),
            });
        }
        if let Some(s) = &self.gateway {
            header.gateway = Some(SectionMeta {
                version: s.version,
                offset: 0,
                size: s.binary.len() as u64,
                crc32: CRC32.checksum(&s.binary),
            });
        }

        for _ in 0..4 {
            let header_json = serde_json::to_vec(&header)?;
            let header_len = header_json.len();
            let array_offset = (12 + header_len) as u64;
            let gateway_offset = array_offset + array_bin.len() as u64;
            let mut changed = false;
            if let Some(meta) = header.array.as_mut()
                && meta.offset != array_offset
            {
                meta.offset = array_offset;
                changed = true;
            }
            if let Some(meta) = header.gateway.as_mut()
                && meta.offset != gateway_offset
            {
                meta.offset = gateway_offset;
                changed = true;
            }
            if !changed {
                break;
            }
        }

        let header_json = serde_json::to_vec(&header)?;
        let mut out =
            Vec::with_capacity(12 + header_json.len() + array_bin.len() + gateway_bin.len() + 4);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&(header_json.len() as u32).to_le_bytes());
        out.extend_from_slice(&header_json);
        out.extend_from_slice(array_bin);
        out.extend_from_slice(gateway_bin);
        let crc = CRC32.checksum(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(out)
    }
}

fn load_section(
    name: &'static str,
    meta: &SectionMeta,
    bytes: &[u8],
    body_len: usize,
) -> Result<FirmwareSection, BundleError> {
    if meta.size == 0 {
        return Err(BundleError::EmptySection(name));
    }
    let start = meta.offset as usize;
    let end = start
        .checked_add(meta.size as usize)
        .ok_or(BundleError::SectionOutOfBounds(name))?;
    if end > body_len {
        return Err(BundleError::SectionOutOfBounds(name));
    }
    let binary = bytes[start..end].to_vec();
    let actual_crc = CRC32.checksum(&binary);
    if actual_crc != meta.crc32 {
        return Err(BundleError::SectionCrcMismatch {
            section: name,
            expected: meta.crc32,
            found: actual_crc,
        });
    }
    Ok(FirmwareSection {
        version: meta.version,
        binary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_array_only() {
        let bundle = FirmwareBundle {
            built_at: "2026-04-29T00:00:00Z".into(),
            array: Some(FirmwareSection {
                version: VersionTriple::new(1, 2, 3),
                binary: (0u8..=255).collect(),
            }),
            gateway: None,
        };
        let bytes = bundle.to_bytes().unwrap();
        let parsed = FirmwareBundle::from_bytes(&bytes).unwrap();
        assert_eq!(parsed.built_at, "2026-04-29T00:00:00Z");
        assert!(parsed.gateway.is_none());
        let array = parsed.array.unwrap();
        assert_eq!(array.version, VersionTriple::new(1, 2, 3));
        assert_eq!(array.binary, (0u8..=255).collect::<Vec<_>>());
    }

    #[test]
    fn round_trip_both_sections() {
        let bundle = FirmwareBundle {
            built_at: "now".into(),
            array: Some(FirmwareSection {
                version: VersionTriple::new(0, 1, 0),
                binary: vec![0xAA; 4096],
            }),
            gateway: Some(FirmwareSection {
                version: VersionTriple::new(0, 0, 5),
                binary: vec![0xBB; 1024],
            }),
        };
        let bytes = bundle.to_bytes().unwrap();
        let parsed = FirmwareBundle::from_bytes(&bytes).unwrap();
        assert_eq!(parsed.array.as_ref().unwrap().binary.len(), 4096);
        assert_eq!(parsed.gateway.as_ref().unwrap().binary.len(), 1024);
        assert_eq!(parsed.array.as_ref().unwrap().binary[0], 0xAA);
        assert_eq!(parsed.gateway.as_ref().unwrap().binary[0], 0xBB);
    }

    fn assemble(header: &HeaderJson, payload: &[u8]) -> Vec<u8> {
        let json = serde_json::to_vec(header).unwrap();
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(&json);
        out.extend_from_slice(payload);
        let crc = CRC32.checksum(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        out
    }

    fn array_only(offset: u64, size: u64, crc32: u32) -> HeaderJson {
        HeaderJson {
            built_at: String::new(),
            array: Some(SectionMeta {
                version: VersionTriple::new(0, 1, 0),
                offset,
                size,
                crc32,
            }),
            gateway: None,
        }
    }

    #[test]
    fn an_empty_section_is_rejected() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: None,
            gateway: Some(FirmwareSection {
                version: VersionTriple::new(0, 1, 0),
                binary: Vec::new(),
            }),
        };
        assert!(matches!(
            FirmwareBundle::from_bytes(&bundle.to_bytes().unwrap()),
            Err(BundleError::EmptySection("gateway"))
        ));
    }

    #[test]
    fn a_section_running_past_the_body_is_rejected() {
        let bytes = assemble(&array_only(12, 1 << 20, 0), &[0xAA; 16]);
        assert!(matches!(
            FirmwareBundle::from_bytes(&bytes),
            Err(BundleError::SectionOutOfBounds("array"))
        ));

        let bytes = assemble(&array_only(u64::MAX, 16, 0), &[0xAA; 16]);
        assert!(matches!(
            FirmwareBundle::from_bytes(&bytes),
            Err(BundleError::SectionOutOfBounds("array"))
        ));
    }

    #[test]
    fn a_truncated_bundle_is_rejected() {
        let bytes = FirmwareBundle::default().to_bytes().unwrap();
        assert!(matches!(
            FirmwareBundle::from_bytes(&bytes[..15]),
            Err(BundleError::Truncated {
                expected: 16,
                found: 15
            })
        ));

        let mut bytes = assemble(&HeaderJson::default(), &[]);
        bytes[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            FirmwareBundle::from_bytes(&bytes),
            Err(BundleError::Truncated { .. })
        ));
    }

    #[test]
    fn invalid_magic_rejected() {
        let mut bytes = FirmwareBundle::default().to_bytes().unwrap();
        bytes[0] = b'X';
        assert!(matches!(
            FirmwareBundle::from_bytes(&bytes),
            Err(BundleError::InvalidMagic { .. })
        ));
    }

    #[test]
    fn corrupted_payload_detected_via_bundle_crc() {
        let bundle = FirmwareBundle {
            built_at: String::new(),
            array: Some(FirmwareSection {
                version: VersionTriple::new(0, 0, 1),
                binary: vec![1, 2, 3, 4],
            }),
            gateway: None,
        };
        let mut bytes = bundle.to_bytes().unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0xFF;
        let result = FirmwareBundle::from_bytes(&bytes);
        assert!(matches!(
            result,
            Err(BundleError::BundleCrcMismatch { .. })
                | Err(BundleError::SectionCrcMismatch { .. })
                | Err(BundleError::Json(_))
        ));
    }
}
