//! First Android boundary, before the linker services any dependencies.
//! The reviewed inputs are an API 35 NDK command and an Android 36 linker.
//! No libc, Linux file-service binding or host search paths participate.
use super::*;

pub(super) const program: program_facts = program_facts {
    path_variable: "ANOMALOUS_ANDROID_PROGRAM",
    argv: &[android_process::guest_path],
    filename: "anomalous-hello.elf",
    hash: "b64b3957f9c6d26aab841197af31f406a7a7eb17bf8ad6714f4a5fed94a5358f",
    veil_feature: "android-linker",
    entry: 0x4000_4600,
    pages: 4,
};

pub(super) const linker_hash: &str =
    "781ba95a7bfb45a33147d2cb8b3f5d3ae541a955db431705d8ba0fb08c6c1052";
// Fixed AT_RANDOM test bytes make the entire stack and import reproducible.
// They are public fixture data and must never be treated as entropy.
pub(super) const random: [u8; 16] = *b"0123456789abcdef";
const data_canary: u64 = 0x454c_465f_4441_5441;
const stack_hash: &str = "be5325fd38b3660a451e91e09be17e4e5dfed645cc24398dc8c67071ce37403d";
const source_hash: &str = "a6068a9a0a635467269571de33e2758c76d6142f10c65d74a2d2dd76464ecbfd";
const plan_hash: &str = "12465c3dcde8964fe893664e28228556487ecebc232d25028db5dd69caf31dd4";

pub(super) fn paths() -> Result<(PathBuf, PathBuf), String> {
    let required = |name: &str| {
        env::var_os(name)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| format!("Android linker proof requires {name}"))
    };
    Ok((
        required(program.path_variable)?,
        required("ANOMALOUS_ANDROID_RUNTIME")?.join("linker64"),
    ))
}

pub(super) fn validate_plan(plan: &process_plan) -> Result<(), String> {
    let encoded = plan
        .words
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect::<Vec<_>>();
    if plan.stack_used != 256
        || plan.words[5] != 0x7fff_0000_ff00
        || plan.source.len() != 2_068_648
        || sha256(&plan.stack)? != stack_hash
        || sha256(&plan.source)? != source_hash
        || sha256(&encoded)? != plan_hash
    {
        return Err(
            "Android packed plan differs from the measured program, linker or initial stack".into(),
        );
    }
    Ok(())
}

fn validate_data(data: &[u8]) -> Result<(), String> {
    let mut expected = [0; 168];
    expected[128..136].copy_from_slice(&data_canary.to_le_bytes());
    if data != expected {
        return Err("Android native data must contain only the initialized canary".into());
    }
    Ok(())
}

pub(super) fn validate_native(root: &Path, path: &Path, data: &[u8]) -> Result<(), String> {
    validate_data(data)?;
    let symbols = native_application_artifact::listing(root, path)?;
    if symbols.contains("anomalous_linux_file_stage_fault")
        || symbols.contains("anomalous_linux_file_unknown_fault")
    {
        return Err("unexpected Linux file service in the Android boundary vessel".into());
    }
    Ok(())
}

pub(super) fn verify_retained(
    root: &Path,
    output: &Path,
    plan: &process_plan,
) -> Result<(), String> {
    // Re-parse the retained native image without regenerating the build's
    // disassembly or trusting a path-dependent copy of that text.
    let path = output.join("native.elf");
    let native = held_bytes(&path, android_source_limit)?;
    let elf = parse_elf64(&native)?;
    let rx = native_application_artifact::inspect_image_with_canary(&native, &elf, data_canary)?;
    let rw = elf.program_headers[1];
    let data = elf_virtual_bytes(&native, rw, rw.virtual_address, rw.file_size as usize)?;
    validate_native(root, &path, data)?;
    if held_bytes(&output.join("payload.bin"), 32768)? != rx
        || held_bytes(&output.join("data.bin"), 8192)? != data
        || held_bytes(&output.join("report.json"), 8192)? != report(plan, &native)?.as_bytes()
    {
        return Err("retained Android native payload, data or report changed".into());
    }
    Ok(())
}

pub(super) fn report(plan: &process_plan, native: &[u8]) -> Result<String, String> {
    let words = plan
        .words
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let argv = program.argv;
    let program_hash = program.hash;
    let pages = program_profile::android.page_total();
    let source_bytes = plan.source.len();
    let random_hash = sha256(&random)?;
    let native_hash = sha256(native)?;
    Ok(format!(
        "{{\"scope\":\"host-generated-inert-android-linker-plan\",\"executed\":false,\"admitted\":false,\"plan_words\":[{words}],\"program_sha256\":\"{program_hash}\",\"interpreter_sha256\":\"{linker_hash}\",\"source_sha256\":\"{source_hash}\",\"plan_sha256\":\"{plan_hash}\",\"stack_sha256\":\"{stack_hash}\",\"native_sha256\":\"{native_hash}\",\"random_sha256\":\"{random_hash}\",\"random_source\":\"fixed public AT_RANDOM test bytes\",\"stack_used\":256,\"initial_rdx\":0,\"argv\":{argv:?},\"envp\":[],\"user_pages\":{pages},\"fw_cfg_name\":\"{android_source_name}\",\"source_bytes\":{source_bytes},\"source_budget_bytes\":{android_source_limit},\"file_service\":false}}\n"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_stack_matches_the_inspected_core_auxv_fixture() {
        let image = linux_startup::image_facts {
            program_headers: 0x4000_0040,
            program_header_entry_size: 56,
            program_header_count: 11,
            entry: 0x4000_4600,
            interpreter_base: Some(0x6000_0000),
            page_size: 4096,
        };
        let (stack, layout) = launch_stack(program_profile::android, image, &random).unwrap();
        assert_eq!(layout.stack_pointer, 0x7fff_0000_ff00);
        assert_eq!(layout.used_bytes, 256);
        assert_eq!(sha256(&stack).unwrap(), stack_hash);
        let data = &stack[stack.len() - layout.used_bytes..];
        let word = |i: usize| u64::from_le_bytes(data[i * 8..i * 8 + 8].try_into().unwrap());
        assert_eq!([word(0), word(2), word(3)], [1, 0, 0]);
        assert_eq!(&data[176..208], b"/data/local/tmp/anomalous-hello\0");
        assert_eq!(word(1), layout.stack_pointer + 176);
        assert_eq!((word(18), word(19)), (31, layout.stack_pointer + 208));
        assert_eq!(&data[208..240], &data[176..208]);
        assert_eq!((word(16), word(17)), (25, layout.stack_pointer + 240));
        assert_eq!(&data[240..], &random);
        assert_eq!((word(20), word(21)), (0, 0));
    }

    #[test]
    fn android_never_installs_linux_policy_or_file_bindings() {
        let mut data = [0; 168];
        data[128..136].copy_from_slice(&data_canary.to_le_bytes());
        validate_data(&data).unwrap();
        for i in 0..data.len() {
            let mut changed = data;
            changed[i] ^= 1;
            assert!(validate_data(&changed).is_err(), "changed byte {i}");
        }
        assert!(validate_data(&data[..136]).is_err());
        install_policy(&mut data, 0x4000_d000).unwrap();
        assert!(validate_data(&data).is_err());
        let profile = program_profile::android;
        assert!(retained_file_source_for(Path::new("."), profile).is_err());
        assert!(retained_file_faults_for(Path::new("."), profile).is_err());
    }
}
