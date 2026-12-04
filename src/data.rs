//! Extracts the pinned 26.3 worldgen data blob from the package's `runtime/` files.

use crate::MOD_ID;
use flate2::read::GzDecoder;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const BLOB_NAME: &str = "seedcracker_data.bin.gz";
const MAGIC: &[u8; 6] = b"SCXD1\n";

pub fn install(context: &mod_api::RegistrationContext) -> Result<PathBuf, String> {
    let files = context
        .runtime_files(MOD_ID)
        .map_err(|error| error.to_string())?;
    let blob = files
        .file(BLOB_NAME)
        .ok_or_else(|| format!("runtime/{BLOB_NAME} is not packaged"))?;
    let instance = context
        .instance_dir()
        .and_then(|dir| dir.to_path_buf())
        .ok_or_else(|| "the instance directory is not available".to_owned())?;

    let root = instance.join("seedcrackerx").join("data");
    let target = root.join(crate::config::VERSION);
    let marker = target.join(".blob");
    let digest = format!("{:016x}\n", fnv1a(blob));

    if fs::read_to_string(&marker).is_ok_and(|old| old == digest) {
        return Ok(target);
    }

    let mut raw = Vec::with_capacity(blob.len() * 8);
    GzDecoder::new(blob)
        .read_to_end(&mut raw)
        .map_err(|e| format!("decompress runtime/{BLOB_NAME}: {e}"))?;

    fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let temp = root.join(format!(
        ".{}-tmp-{}",
        crate::config::VERSION,
        std::process::id()
    ));
    if temp.exists() {
        fs::remove_dir_all(&temp).map_err(|e| format!("{}: {e}", temp.display()))?;
    }
    fs::create_dir_all(&temp).map_err(|e| format!("{}: {e}", temp.display()))?;

    if let Err(error) = unpack(&raw, &temp) {
        let _ = fs::remove_dir_all(&temp);
        return Err(error);
    }
    fs::write(temp.join(".blob"), &digest).map_err(|e| e.to_string())?;

    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    fs::rename(&temp, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    Ok(target)
}

fn unpack(raw: &[u8], root: &Path) -> Result<(), String> {
    if raw.get(..MAGIC.len()) != Some(MAGIC) {
        return Err("runtime data has the wrong magic".to_owned());
    }
    let mut at = MAGIC.len();
    let count = le_u32(raw, &mut at)? as usize;
    if count == 0 || count > 65_536 {
        return Err(format!("runtime data has {count} files"));
    }

    for _ in 0..count {
        let name_len = le_u16(raw, &mut at)? as usize;
        let name_bytes = take(raw, &mut at, name_len)?;
        let name = std::str::from_utf8(name_bytes)
            .map_err(|_| "runtime data has a non-UTF-8 path".to_owned())?;
        let len = le_u64(raw, &mut at)? as usize;
        let bytes = take(raw, &mut at, len)?;

        let relative =
            safe_relative(name).ok_or_else(|| format!("unsafe runtime path {name:?}"))?;
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let mut file = fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        file.write_all(bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }

    if at != raw.len() {
        return Err(format!(
            "runtime data has {} trailing bytes",
            raw.len() - at
        ));
    }
    Ok(())
}

fn safe_relative(name: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let path = Path::new(name);
    if path.is_absolute() {
        return None;
    }
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => output.push(part),
            _ => return None,
        }
    }
    Some(output)
}

fn take<'a>(raw: &'a [u8], at: &mut usize, len: usize) -> Result<&'a [u8], String> {
    let end = at.checked_add(len).ok_or("runtime data length overflow")?;
    let bytes = raw.get(*at..end).ok_or("runtime data is truncated")?;
    *at = end;
    Ok(bytes)
}

fn le_u16(raw: &[u8], at: &mut usize) -> Result<u16, String> {
    let bytes: [u8; 2] = take(raw, at, 2)?.try_into().unwrap();
    Ok(u16::from_le_bytes(bytes))
}

fn le_u32(raw: &[u8], at: &mut usize) -> Result<u32, String> {
    let bytes: [u8; 4] = take(raw, at, 4)?.try_into().unwrap();
    Ok(u32::from_le_bytes(bytes))
}

fn le_u64(raw: &[u8], at: &mut usize) -> Result<u64, String> {
    let bytes: [u8; 8] = take(raw, at, 8)?.try_into().unwrap();
    Ok(u64::from_le_bytes(bytes))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
