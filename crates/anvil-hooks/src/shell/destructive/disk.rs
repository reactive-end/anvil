//! Commands that format, partition, wipe, or write straight to a disk device. None of them can be
//! undone, so they are refused even while safe mode is off.

use super::super::expand::Invocation;

const DISK: &str = "formatting or overwriting a disk device";
const BACKUPS: &str = "deleting the system's backups";

/// Programs that only ever change disks.
const DISK_WRITERS: &[&str] = &[
    "diskpart",
    "format-volume",
    "clear-disk",
    "initialize-disk",
    "remove-partition",
    "reset-physicaldisk",
    "wipefs",
    "blkdiscard",
];
/// Partition editors, which also list what is there.
const PARTITIONERS: &[&str] = &["fdisk", "sfdisk", "cfdisk", "gdisk", "sgdisk", "parted"];
const PARTITION_READS: &[&str] =
    &["-l", "--list", "--dump", "-p", "--print", "print", "-v", "--verify", "--version"];
/// Subcommands or options that make a disk tool destructive.
const DISK_VERBS: &[(&str, &[&str])] = &[
    ("cryptsetup", &["luksformat", "lukserase", "erase", "reencrypt"]),
    ("nvme", &["format", "sanitize", "delete-ns", "write", "write-zeroes"]),
    (
        "diskutil",
        &[
            "erasedisk",
            "erasevolume",
            "partitiondisk",
            "zerodisk",
            "randomdisk",
            "secureerase",
            "reformat",
            "deletecontainer",
            "deletevolume",
        ],
    ),
    (
        "hdparm",
        &[
            "--security-erase",
            "--security-erase-enhanced",
            "--trim-sector-ranges",
            "--write-sector",
            "--make-bad-sector",
        ],
    ),
    ("badblocks", &["-w"]),
];
/// Names a block device starts with under `/dev`.
const BLOCK_DEVICES: &[&str] =
    &["sd", "hd", "vd", "xvd", "nvme", "mmcblk", "disk", "rdisk", "md", "dm-", "mapper/", "vg"];

/// Describes a disk command that cannot be undone, or `None`.
pub fn describe(inv: &Invocation) -> Option<&'static str> {
    let name = inv.name.as_str();
    let lower: Vec<String> = inv.args.iter().map(|a| a.to_ascii_lowercase()).collect();
    let has = |words: &[&str]| lower.iter().any(|a| words.contains(&a.as_str()));
    if matches!(name, "vssadmin" | "wbadmin" | "wmic") && has(&["delete"]) {
        let backups = has(&["shadows", "shadowcopy", "catalog", "systemstatebackup", "backup"]);
        return backups.then_some(BACKUPS);
    }
    let formats_drive = name == "format" && lower.iter().any(|a| is_drive(a));
    let verbs = DISK_VERBS.iter().find(|(tool, _)| *tool == name).map(|(_, verbs)| *verbs);
    let destroys = name.starts_with("mkfs")
        || DISK_WRITERS.contains(&name)
        || formats_drive
        || (PARTITIONERS.contains(&name) && !has(PARTITION_READS))
        || verbs.is_some_and(has)
        || writes_to_device(inv);
    destroys.then_some(DISK)
}

fn is_drive(arg: &str) -> bool {
    let bytes = arg.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn writes_to_device(inv: &Invocation) -> bool {
    if inv.outputs.iter().any(|out| is_block_device(out)) {
        return true;
    }
    let mut operands = inv.args.iter().filter(|a| !a.starts_with('-'));
    match inv.name.as_str() {
        "dd" => operands.any(|a| a.strip_prefix("of=").is_some_and(is_block_device)),
        "tee" | "shred" | "truncate" => operands.any(|a| is_block_device(a)),
        "cp" | "mv" | "install" => operands.next_back().is_some_and(|a| is_block_device(a)),
        _ => false,
    }
}

fn is_block_device(path: &str) -> bool {
    let unified = path.trim().replace('\\', "/").to_ascii_lowercase();
    unified.starts_with("//./physicaldrive")
        || unified
            .strip_prefix("/dev/")
            .is_some_and(|name| BLOCK_DEVICES.iter().any(|prefix| name.starts_with(prefix)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::expand::expand;

    fn described(cmd: &str) -> bool {
        expand(cmd).invocations.iter().any(|inv| describe(inv).is_some())
    }

    #[test]
    fn disk_writes_are_described_however_they_are_spelled() {
        for cmd in [
            "mkfs.ext4 /dev/sda1",
            "format C: /q /y",
            "cmd /c 'format D: /q'",
            "Remove-Partition -DiskNumber 0 -PartitionNumber 1",
            "Initialize-Disk -Number 1",
            "cat /dev/zero > /dev/sda",
            "dd if=/dev/zero of=/dev/nvme0n1",
            "dd if=x.img of=\\\\.\\PhysicalDrive0",
            "shred -n 1 /dev/sda",
            "blkdiscard /dev/nvme0n1",
            "sgdisk --zap-all /dev/sda",
            "parted /dev/sda mklabel gpt",
            "cryptsetup luksFormat /dev/sda2",
            "hdparm --security-erase p /dev/sda",
            "diskutil eraseDisk JHFS+ x disk2",
            "vssadmin delete shadows /all /quiet",
            "cp image.iso /dev/sdb",
        ] {
            assert!(described(cmd), "{cmd}");
        }
    }

    #[test]
    fn reading_disks_and_the_null_device_is_routine() {
        for cmd in [
            "fdisk -l",
            "parted /dev/sda print",
            "dd if=/dev/zero of=/dev/null bs=1M count=10",
            "dd if=/dev/urandom of=sample.bin count=1",
            "cargo build > /dev/null",
            "cp a.txt b.txt",
            "cargo fmt",
            "npm run format",
            "diskutil list",
            "hdparm -I /dev/sda",
        ] {
            assert!(!described(cmd), "{cmd}");
        }
    }
}
