use super::*;

#[test]
fn profile_requires_an_explicit_payload_and_excludes_peers() {
    assert!(check_profile(&features, Some(&features)).is_ok());
    assert!(check_profile(&features, None).is_err());
    assert!(check_profile(&[feature], Some(&features)).is_err());
    assert!(check_profile(&[features[0]], Some(&features)).is_err());
    assert!(
        check_profile(
            &[features[0], feature, "ny_serial_peer_test"],
            Some(&features)
        )
        .is_err()
    );
    assert!(check_profile(&[features[0], "ny_serial_peer_test"], None).is_ok());
    assert!(check_profile(&[], None).is_ok());
    assert!(check_profile(&loader_features, Some(&loader_features)).is_ok());
    assert!(check_profile(&loader_features, None).is_err());
    assert!(check_profile(&[loader_feature], None).is_err());
    assert!(check_profile(&loader_features, Some(&features)).is_err());
    assert!(check_profile(&features, Some(&loader_features)).is_err());
}

#[test]
fn both_disk_extents_must_match_the_manifest() {
    let extent = |bytes: &[u8]| image_extent {
        file_size: bytes.len() as u32,
        sector_count: 1,
        hash: fnv_1a(bytes),
    };
    let manifest = threshold_manifest {
        stage_2: extent(b"boot"),
        kernel: extent(b"code"),
        kernel_memory_size: 4,
        kernel_entry_address: kernel_load_address,
    };
    let stage = (stage_2_lba * sector_size) as usize;
    let kernel = stage + sector_size as usize;
    let mut disk = vec![0; kernel + 4];
    disk[stage..stage + 4].copy_from_slice(b"boot");
    disk[kernel..].copy_from_slice(b"code");
    assert_eq!(checked_extents(&disk, &manifest).unwrap(), b"code");
    for index in [stage, kernel] {
        disk[index] ^= 1;
        assert!(checked_extents(&disk, &manifest).is_err());
        disk[index] ^= 1;
    }
    disk.pop();
    assert!(checked_extents(&disk, &manifest).is_err());
}

// Use the real binding and linker script, with inert stand-ins for the user
// functions. No compiler SDK or kernel is required and no ELF is executed.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linked {
    use super::*;

    struct fixture(PathBuf);

    impl Drop for fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn link(label: &str) -> fixture {
        let source = repository_root().unwrap().join("vessels/ny-vessel");
        let path =
            env::temp_dir().join(format!("anomalous-console-{label}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let directory = fixture(path);
        let root = &directory.0;
        fs::write(
            root.join("stub.S"),
            r#"
            .text
            .global nyrt_heap_init, nyrt_str_length, nyrt_mem_copy, __ny_entry, anomalous_main
            nyrt_heap_init: ret
            nyrt_str_length: ret
            nyrt_mem_copy: ret
            __ny_entry: ret
            anomalous_main: ret
            .section .note.GNU-stack,"",@progbits
        "#,
        )
        .unwrap();
        let assembled = Command::new("as")
            .current_dir(root)
            .args(["--64", "-o", "binding.o"])
            .arg(source.join("entry.S"))
            .arg("stub.S")
            .status()
            .unwrap();
        assert!(assembled.success());
        let linked = Command::new("ld")
            .current_dir(root)
            .args([
                "--build-id=none",
                "--no-undefined",
                "-nostdlib",
                "-static",
                "-z",
                "max-page-size=0x1000",
                "-T",
            ])
            .arg(source.join("vessel.ld"))
            .args(["-o", "vessel.elf", "binding.o"])
            .status()
            .unwrap();
        assert!(linked.success());
        directory
    }

    #[test]
    fn digest_pins_the_whole_elf_and_the_wrapper_carries_only_rx_bytes() {
        let directory = link("digest");
        let root = &directory.0;
        let path = root.join("vessel.elf");
        let mut bytes = fs::read(&path).unwrap();
        let digest = program_manifest::hex(&anomalous_program_manifest::sha256(&bytes));
        let payload = package_image(root, &path, &digest).unwrap();
        assert_eq!(payload.entry, image_base);
        assert!(payload.object.is_file());
        let rx = parse_elf64(&bytes).unwrap().program_headers[0];
        let wrapped = fs::read(&payload.object).unwrap();
        let object = parse_elf64(&wrapped).unwrap();
        let section = object
            .section_headers
            .iter()
            .find(|s| s.name == ".rodata.ny_vessel")
            .unwrap();
        assert_eq!(
            &wrapped[section.offset as usize..(section.offset + section.size) as usize],
            payload.image
        );
        let expected = &bytes[rx.offset as usize..(rx.offset + rx.file_size) as usize];
        assert_eq!(
            fs::read(root.join("build/console-vessel/vessel_rx.bin")).unwrap(),
            expected
        );
        assert!(package_image(root, &path, &digest.to_uppercase()).is_err());
        assert!(package_image(root, &path, &digest[..63]).is_err());
        // Flip an unused identification byte outside both LOADs.
        bytes[15] ^= 1;
        fs::write(&path, bytes).unwrap();
        assert!(
            matches!(package_image(root, &path, &digest), Err(reason) if reason.contains("SHA-256 mismatch"))
        );
    }

    fn approved_pair(root: &Path, name: &str, bytes: &[u8]) -> [OsString; 2] {
        let path = root.join(name);
        fs::write(&path, bytes).unwrap();
        let digest = program_manifest::hex(&anomalous_program_manifest::sha256(bytes));
        [path.into_os_string(), digest.into()]
    }

    #[test]
    fn loader_accepts_only_one_to_eight_distinct_approved_bounded_executables() {
        let directory = link("loader-input");
        let root = &directory.0;
        let mut bytes = fs::read(root.join("vessel.elf")).unwrap();
        let first = approved_pair(root, "first.elf", &bytes);
        let alias = approved_pair(root, "alias.elf", &bytes);
        assert!(package_catalog(root, std::iter::empty()).is_err());
        assert!(package_catalog(root, first.clone().into_iter().take(1)).is_err());
        let duplicate = first.clone().into_iter().chain(alias);
        assert!(
            matches!(package_catalog(root, duplicate), Err(reason) if reason.contains("duplicate"))
        );
        let wrong = [first[0].clone(), "0".repeat(64).into()];
        assert!(
            matches!(package_catalog(root, wrong.into_iter()), Err(reason) if reason.contains("mismatch"))
        );
        let invalid = approved_pair(root, "short.elf", b"ELF");
        assert!(package_catalog(root, first.clone().into_iter().chain(invalid)).is_err());
        bytes.resize(65537, 0);
        let huge = approved_pair(root, "huge.elf", &bytes);
        assert!(
            matches!(package_catalog(root, huge.into_iter()), Err(reason) if reason.contains("byte limit"))
        );
        assert!(!root.join("build/console-loader").exists());

        bytes.pop();
        // Distinct complete files can have identical code. Preserve approval order.
        let mut arguments = Vec::new();
        let mut hashes = Vec::new();
        for index in 0..8 {
            bytes[15] = index;
            arguments.extend(approved_pair(root, &format!("app {index}.elf"), &bytes));
            hashes.push(anomalous_program_manifest::sha256(&bytes));
        }
        let extra = arguments.clone().into_iter().chain(first);
        assert!(matches!(package_catalog(root, extra), Err(reason) if reason.contains("1 to 8")));
        package_catalog(root, arguments.into_iter()).unwrap();
        let records = fs::read(root.join("build/console-loader/catalog.bin")).unwrap();
        assert_eq!(records.len(), 8 * 152);
        for (record, hash) in records.chunks_exact(152).zip(hashes) {
            assert_eq!(record[..32], hash);
            assert_eq!(elf_u64(record, 32).unwrap(), 65536);
        }
    }

    #[test]
    fn loader_links_only_the_catalog_and_checks_it_against_the_final_disk() {
        let directory = link("loader-disk");
        let root = &directory.0;
        let bytes = fs::read(root.join("vessel.elf")).unwrap();
        let pair = approved_pair(root, "reviewed.elf", &bytes);
        let roster = package_catalog(root, pair.into_iter()).unwrap();
        let output = root.join("build/console-loader");
        assert!(!output.join("vessel_rx.bin").exists());
        assert!(!root.join("build/console-vessel").exists());
        let payload = inspect(&bytes, PathBuf::new()).unwrap();
        let mut record = anomalous_program_manifest::sha256(&bytes).to_vec();
        record.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        record.extend(
            header_words(&payload)
                .into_iter()
                .flat_map(u64::to_le_bytes),
        );
        assert_eq!(record.len(), 152);
        assert_eq!(fs::read(output.join("catalog.bin")).unwrap(), record);
        let wrapper = fs::read(&roster.object).unwrap();
        let object = parse_elf64(&wrapper).unwrap();
        let section = object
            .section_headers
            .iter()
            .find(|s| s.name == ".rodata.console_catalog")
            .unwrap();
        assert_eq!(section.flags, 2);
        assert_eq!(
            &wrapper[section.offset as usize..(section.offset + section.size) as usize],
            record
        );
        assert!(
            !wrapper
                .windows(payload.image.len())
                .any(|w| w == payload.image)
        );
        let labels = listing(root, &roster.object).unwrap();
        assert_eq!(
            symbol_u64_from_listing(&labels, "x86_64_console_catalog_start").unwrap(),
            0
        );
        assert_eq!(
            symbol_u64_from_listing(&labels, "x86_64_console_catalog_end").unwrap(),
            152
        );

        let base = kernel_load_address as usize;
        let end = base + record.len();
        let symbols = format!(
            "kernel_rodata_start R {base:x}\nkernel_rodata_end R {end:x}\n\
             x86_64_console_catalog_start R {base:x}\nx86_64_console_catalog_end R {end:x}\n"
        );
        roster.verify(&record, &record, &symbols).unwrap();
        let legacy = format!("{symbols}x86_64_ny_vessel_payload_start R {end:x}\n");
        assert!(roster.verify(&record, &record, &legacy).is_err());
        for index in [0, 31, 32, 39, 40, 151] {
            record[index] ^= 1;
            assert!(roster.verify(&record, &record, &symbols).is_err());
            record[index] ^= 1;
        }
        let mut disk = record.clone();
        disk.extend_from_slice(&payload.image);
        assert!(roster.verify(&disk, &record, &symbols).is_err());
    }

    #[test]
    fn disk_ranges_must_match_the_approved_header_and_payload() {
        let directory = link("disk");
        let bytes = fs::read(directory.0.join("vessel.elf")).unwrap();
        let payload = inspect(&bytes, PathBuf::new()).unwrap();
        let mut kernel = vec![0u8; 16];
        kernel.extend(
            header_words(&payload)
                .into_iter()
                .flat_map(u64::to_le_bytes),
        );
        let start = kernel.len();
        kernel.extend_from_slice(&payload.image);
        let base = kernel_load_address as usize;
        let mut symbols = String::new();
        for (name, position) in [
            ("kernel_rodata_start", 16),
            ("kernel_rodata_end", kernel.len()),
            ("x86_64_ny_vessel_header_start", 16),
            ("x86_64_ny_vessel_header_end", start),
            ("x86_64_ny_vessel_payload_start", start),
            ("x86_64_ny_vessel_payload_end", kernel.len()),
        ] {
            symbols.push_str(&format!("{name} R {:x}\n", base + position));
        }
        verify_linked(&kernel, &symbols, &payload).unwrap();
        for index in [16, start - 1, start, kernel.len() - 1] {
            kernel[index] ^= 1;
            assert!(verify_linked(&kernel, &symbols, &payload).is_err());
            kernel[index] ^= 1;
        }
        kernel.pop();
        assert!(verify_linked(&kernel, &symbols, &payload).is_err());
    }

    #[test]
    fn rejects_foreign_loads_relocations_unresolved_imports_and_bad_cells() {
        let directory = link("layout");
        let bytes = fs::read(directory.0.join("vessel.elf")).unwrap();
        let elf = parse_elf64(&bytes).unwrap();
        let sh = elf_u64(&bytes, 40).unwrap() as usize;
        let sym = &elf.section_headers[5];
        let strings = &elf.section_headers[6];
        let symbol = |name: &[u8]| {
            (sym.offset as usize..(sym.offset + sym.size) as usize)
                .step_by(24)
                .find(|&offset| {
                    let start = strings.offset as usize + elf_u32(&bytes, offset).unwrap() as usize;
                    bytes[start..].starts_with(name)
                })
                .unwrap()
        };
        let mode = symbol(b"anomalous_ny_vessel_mode\0");
        let console = symbol(b"anomalous_ny_vessel_console_return\0") + 8;
        let exit = symbol(b"anomalous_ny_vessel_exit_return\0") + 8;
        let mut duplicate = bytes.clone();
        duplicate[console..console + 8].copy_from_slice(&bytes[exit..exit + 8]);
        assert!(inspect(&duplicate, PathBuf::new()).is_err());
        let gate = (elf_u64(&bytes, console).unwrap() - image_base + page_size - 2) as usize;
        let rx = 64;
        let rw = rx + 56;
        assert!(inspect(&bytes, PathBuf::new()).is_ok());
        for (offset, value, reason) in [
            (gate, 0, "missing INT instruction"),
            (gate + 1, 0, "wrong interrupt vector"),
            (16, 3, "ET_DYN"),
            (18, 3, "machine"),
            (24, 1, "entry"),
            (56, 3, "extra segment"),
            (rx, 2, "PT_DYNAMIC"),
            (rx + 4, 7, "RWX"),
            (rx + 16, 1, "RX base"),
            (rx + 40, 0, "RX memory size"),
            (rw + 4, 7, "executable state"),
            (rw + 32, 1, "initialized state"),
            (rw + 41, 0x30, "arena crosses mailbox"),
            (sh + 2 * 64 + 4, 4, "SHT_RELA"),
            (sh + 5 * 64 + 40, 7, "wrong string table"),
            (mode + 6, 0, "undefined import"),
            (mode + 8, 1, "unaligned mode"),
            (mode + 9, 0x40, "mode inside arena"),
        ] {
            let mut changed = bytes.clone();
            changed[offset] = value;
            assert!(
                inspect(&changed, PathBuf::new()).is_err(),
                "accepted {reason}"
            );
        }
        // A defined symbol at the right address still needs its ABI name.
        let mut unnamed = bytes.clone();
        unnamed[mode..mode + 4].fill(0);
        assert!(inspect(&unnamed, PathBuf::new()).is_err());
        for length in [0, 63, rx + 8, sh, bytes.len() - 1] {
            assert!(inspect(&bytes[..length], PathBuf::new()).is_err());
        }
    }
}
