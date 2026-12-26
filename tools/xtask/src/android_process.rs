//! Explicit x86-64 Android profile. Read only the supplied files. Never chase
//! PT_INTERP, SONAMEs or host search paths, or run any of the inspected bytes.
use super::linux_process::{
    image_report, inspection_limits, interpreter_bias, program_bias, publish, quoted, read_bounded,
    review_stack,
};
use anomalous_elf_adapter::{
    android_image::{self, facts, role},
    linux_image::{image, image_role, load_plan},
};
use std::{ffi::OsString, path::Path};

pub(super) const guest_path: &str = "/data/local/tmp/anomalous-hello";

pub(super) fn inspect(bytes: &[u8], kind: role) -> Result<(load_plan<'_>, facts<'_>), String> {
    let (bias, usage) = match kind {
        role::program => (program_bias, image_role::executable),
        role::linker => (interpreter_bias, image_role::executable),
        role::libc => (0x8000_0000, image_role::shared_object),
        role::libdl => (0xa000_0000, image_role::shared_object),
    };
    let plan = image::parse(bytes, inspection_limits)
        .and_then(|image| image.plan(bias, usage))
        .map_err(|e| format!("Android {kind:?} layout rejected: {e:?}"))?;
    let tags = android_image::inspect(plan, kind)
        .map_err(|e| format!("Android {kind:?} metadata rejected: {e:?}"))?;
    Ok((plan, tags))
}

fn dependencies(tags: facts<'_>) -> String {
    let names = tags
        .needed()
        .iter()
        .map(|s| quoted(s))
        .collect::<Vec<_>>()
        .join(",");
    format!("[{names}]")
}

fn program_fields(tags: facts<'_>) -> Result<String, String> {
    let ident = tags.ident.ok_or("missing NDK identity")?;
    Ok(format!(
        r#""executed":false,"admitted":false,"api_level":{},"ndk":{},"ndk_build":{},"needed":{}"#,
        android_image::api_level,
        quoted(ident.ndk),
        quoted(ident.build),
        dependencies(tags),
    ))
}

pub(super) fn inspect_image(args: Vec<OsString>) -> Result<(), String> {
    let [program] = args.as_slice() else {
        return Err("android-image-inspect requires PROGRAM".into());
    };
    let path = Path::new(program);
    let bytes = read_bounded(path, inspection_limits.image_bytes)?;
    let (plan, tags) = inspect(&bytes, role::program)?;
    println!(
        r#"{{"scope":"host-only-inert-android-image-plan",{},"interpreter":{},"image":{}}}"#,
        program_fields(tags)?,
        quoted(android_image::interpreter),
        image_report(path, plan)?,
    );
    Ok(())
}

pub(super) fn inspect_process(args: Vec<OsString>) -> Result<(), String> {
    let [program, linker, libc, libdl, random, output] = args.as_slice() else {
        return Err("android-process-inspect requires PROGRAM LINKER64 LIBC LIBDL RANDOM_16_BYTES NEW_OUTPUT_DIRECTORY".into());
    };
    let random: [u8; 16] = read_bounded(Path::new(random), 16)?
        .try_into()
        .map_err(|_| "random input must contain exactly 16 bytes")?;
    // These four borrows stay live through validation and publication. Charge
    // bytes actually read to one budget, even if a file grew after stat.
    let mut remaining = inspection_limits.image_bytes;
    let mut read = |path: &OsString| -> Result<Vec<u8>, String> {
        let bytes = read_bounded(Path::new(path), remaining)?;
        remaining -= bytes.len() as u64;
        Ok(bytes)
    };
    let main_bytes = read(program)?;
    let (main, tags) = inspect(&main_bytes, role::program)?;
    let loader_bytes = read(linker)?;
    let (loader, ld_tags) = inspect(&loader_bytes, role::linker)?;
    let c_bytes = read(libc)?;
    let (c, c_tags) = inspect(&c_bytes, role::libc)?;
    let dl_bytes = read(libdl)?;
    let (dl, dl_tags) = inspect(&dl_bytes, role::libdl)?;
    let (stack, startup) = review_stack(main, loader, &[c, dl], &random, guest_path.as_bytes())?;
    let runtime = [ld_tags, c_tags, dl_tags]
        .map(|node| {
            format!(
                r#"{{"soname":{},"needed":{}}}"#,
                node.soname.map(quoted).unwrap_or_else(|| "null".into()),
                dependencies(node),
            )
        })
        .join(",");
    let report = format!(
        concat!(
            r#"{{"scope":"host-only-inert-android-process-plan",{},"runtime":[{}],"program":{},"interpreter":{},"libc":{},"libdl":{},{},"#,
            r#""random_source":"caller-supplied, entropy quality unverified","#,
            r#""requirements":["runtime provenance and namespace policy","mapping authority and CPU checks","Bionic relocation and TLS","additional auxv facts and Android services"]}}"#,
            "\n"
        ),
        program_fields(tags)?,
        runtime,
        image_report(Path::new(program), main)?,
        image_report(Path::new(linker), loader)?,
        image_report(Path::new(libc), c)?,
        image_report(Path::new(libdl), dl)?,
        startup,
    );
    publish(Path::new(output), report.as_bytes(), &stack)?;
    println!(
        "Android process plan and initial stack written to {} (inert)",
        Path::new(output).display()
    );
    Ok(())
}
