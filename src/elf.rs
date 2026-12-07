//! Tiny ELF header reader, used by the platform probe to learn which ABI the TV's own
//! binaries use (32-bit ARM? hard-float or soft-float?) without needing `readelf`.

/// Facts from the ELF file header.
#[derive(Debug, PartialEq, Eq)]
pub struct ElfInfo {
    /// 1 = 32-bit, 2 = 64-bit.
    pub class: u8,
    pub little_endian: bool,
    pub elf_type: u16,
    pub machine: u16,
    pub flags: u32,
}

/// EM_ARM
pub const MACHINE_ARM: u16 = 40;

const EF_ARM_ABI_FLOAT_SOFT: u32 = 0x200;
const EF_ARM_ABI_FLOAT_HARD: u32 = 0x400;

/// Parses the header of an ELF file from its first bytes (52 bytes are enough for ELF32,
/// 64 for ELF64).
pub fn parse_header(b: &[u8]) -> Result<ElfInfo, String> {
    if b.len() < 52 {
        return Err("shorter than an ELF header".to_string());
    }
    if &b[0..4] != b"\x7fELF" {
        return Err("not an ELF file".to_string());
    }
    let class = b[4];
    let little_endian = match b[5] {
        1 => true,
        2 => false,
        other => return Err(format!("invalid EI_DATA {}", other)),
    };
    let flags_offset = match class {
        1 => 36,
        2 => 48,
        other => return Err(format!("invalid EI_CLASS {}", other)),
    };
    if b.len() < flags_offset + 4 {
        return Err("truncated ELF header".to_string());
    }
    let u16_at = |o: usize| -> u16 {
        let raw = [b[o], b[o + 1]];
        if little_endian {
            u16::from_le_bytes(raw)
        } else {
            u16::from_be_bytes(raw)
        }
    };
    let u32_at = |o: usize| -> u32 {
        let raw = [b[o], b[o + 1], b[o + 2], b[o + 3]];
        if little_endian {
            u32::from_le_bytes(raw)
        } else {
            u32::from_be_bytes(raw)
        }
    };
    Ok(ElfInfo {
        class,
        little_endian,
        elf_type: u16_at(16),
        machine: u16_at(18),
        flags: u32_at(flags_offset),
    })
}

impl ElfInfo {
    pub fn machine_name(&self) -> &'static str {
        match self.machine {
            3 => "x86",
            8 => "MIPS",
            40 => "ARM",
            62 => "x86-64",
            183 => "AArch64",
            _ => "other",
        }
    }

    pub fn is_arm32(&self) -> bool {
        self.class == 1 && self.machine == MACHINE_ARM
    }

    /// ARM EABI version from e_flags (5 = EABI5, what every current toolchain emits).
    pub fn arm_eabi_version(&self) -> u32 {
        (self.flags >> 24) & 0xff
    }

    /// Float ABI as far as e_flags can say. A softfp binary carries neither flag; the
    /// authoritative answer then lives in the `.ARM.attributes` section (Tag_ABI_VFP_args).
    pub fn arm_float_abi(&self) -> &'static str {
        if self.flags & EF_ARM_ABI_FLOAT_HARD != 0 {
            "hard-float (EF_ARM_ABI_FLOAT_HARD)"
        } else if self.flags & EF_ARM_ABI_FLOAT_SOFT != 0 {
            "soft-float (EF_ARM_ABI_FLOAT_SOFT)"
        } else {
            "no float flag in e_flags (softfp, or see .ARM.attributes)"
        }
    }

    /// One-line human description.
    pub fn describe(&self) -> String {
        let mut s = format!(
            "ELF{} {} {} e_type={} e_flags=0x{:08x}",
            if self.class == 1 { 32 } else { 64 },
            if self.little_endian { "LE" } else { "BE" },
            self.machine_name(),
            self.elf_type,
            self.flags
        );
        if self.is_arm32() {
            s.push_str(&format!(" EABI{} {}", self.arm_eabi_version(), self.arm_float_abi()));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 52-byte little-endian ELF32 header with the given machine and flags.
    fn header32(machine: u16, flags: u32) -> Vec<u8> {
        let mut h = vec![0u8; 52];
        h[0..4].copy_from_slice(b"\x7fELF");
        h[4] = 1; // ELF32
        h[5] = 1; // little endian
        h[6] = 1; // version
        h[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
        h[18..20].copy_from_slice(&machine.to_le_bytes());
        h[36..40].copy_from_slice(&flags.to_le_bytes());
        h
    }

    #[test]
    fn arm_hard_float_eabi5() {
        let info = parse_header(&header32(40, 0x0500_0400)).unwrap();
        assert!(info.is_arm32());
        assert_eq!(info.arm_eabi_version(), 5);
        assert_eq!(info.arm_float_abi(), "hard-float (EF_ARM_ABI_FLOAT_HARD)");
        assert!(info.describe().contains("EABI5"));
    }

    #[test]
    fn arm_soft_float_eabi5() {
        let info = parse_header(&header32(40, 0x0500_0200)).unwrap();
        assert_eq!(info.arm_float_abi(), "soft-float (EF_ARM_ABI_FLOAT_SOFT)");
    }

    #[test]
    fn arm_without_float_flag_is_softfp_or_unknown() {
        let info = parse_header(&header32(40, 0x0500_0000)).unwrap();
        assert!(info.arm_float_abi().starts_with("no float flag"));
    }

    #[test]
    fn x86_64_is_not_arm32() {
        let mut h = header32(62, 0);
        h[4] = 2; // ELF64
        h.resize(64, 0);
        let info = parse_header(&h).unwrap();
        assert!(!info.is_arm32());
        assert_eq!(info.machine_name(), "x86-64");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_header(b"MZ").is_err());
        assert!(parse_header(&[0u8; 64]).is_err());
        let mut bad = header32(40, 0);
        bad[5] = 9;
        assert!(parse_header(&bad).is_err());
    }
}
