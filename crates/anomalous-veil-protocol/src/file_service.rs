//! Portable, allocation-free read-only file-service state for userspace.
//!
//! Trusted configuration supplies identities, a complete namespace scope and
//! immutable file bytes. Neither their numeric identities nor a copied request
//! authenticate a caller: the embedding must authenticate that caller first.
//! These types are not a wire format, native capability or Linux syscall ABI.
//!
//! Publication is synchronous. A real adapter must atomically publish the
//! result and any read bytes, retain this service until the outcome is known,
//! and contain the caller on veil failure/lost acknowledgement. This portable
//! state machine does not establish those native scheduling/copy guarantees.
//! A rejected publication made no externally visible change and can be retried;
//! an unknown outcome permanently fences this instance and revokes its handles.
//! Callback unwinding also fences the instance. Local validation errors publish
//! nothing; this model does not publish their corresponding Linux errno values.
//! The embedding binds pending retries to its retained authenticated request and
//! accounts separately for invocations completed outside these file operations.
//! File contents here are contiguous borrowed bytes; a future sealed source
//! adapter needs checked chunk delivery and its own failure containment proof.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum file_error {
    invalid_identity,
    invalid_file,
    invalid_prefix,
    invalid_entry,
    duplicate_path,
    conflicting_paths,
    inconsistent_file,
    invalid_descriptor_range,
    wrong_owner,
    stale_invocation,
    fenced,
    out_of_scope,
    unsupported_path,
    not_found,
    table_full,
    generation_exhausted,
    bad_descriptor,
    stale_handle,
    invalid_budget,
    offset_overflow,
    publication_rejected,
    publication_unknown,
}

/// Inert identity supplied by an authenticated route or trusted lifecycle gate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct client_identity {
    task: u64,
    generation: u64,
}

impl client_identity {
    pub fn new(task: u64, generation: u64) -> Result<Self, file_error> {
        if task == 0 || generation == 0 {
            return Err(file_error::invalid_identity);
        }
        Ok(Self { task, generation })
    }

    pub const fn task(self) -> u64 {
        self.task
    }

    pub const fn generation(self) -> u64 {
        self.generation
    }
}

/// A borrowed immutable version, not a claim that matching identifiers or a
/// filename can fetch bytes. The borrow pins the actual bytes for every handle.
/// Object/version identifiers must retain their meaning across namespace views;
/// the trusted provider is responsible for that cross-view identity contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct file_snapshot<'a> {
    object: u64,
    version: u64,
    bytes: &'a [u8],
}

impl<'a> file_snapshot<'a> {
    pub fn new(object: u64, version: u64, bytes: &'a [u8]) -> Result<Self, file_error> {
        if object == 0 || version == 0 {
            return Err(file_error::invalid_file);
        }
        Ok(Self {
            object,
            version,
            bytes,
        })
    }

    pub const fn object(self) -> u64 {
        self.object
    }

    pub const fn version(self) -> u64 {
        self.version
    }

    pub const fn bytes(self) -> &'a [u8] {
        self.bytes
    }

    pub const fn len(self) -> usize {
        self.bytes.len()
    }

    pub const fn is_empty(self) -> bool {
        self.bytes.is_empty()
    }
}

fn canonical_path(path: &[u8]) -> bool {
    if path.first() != Some(&b'/') || path.contains(&0) {
        return false;
    }
    if path == b"/" {
        return true;
    }
    path[1..]
        .split(|byte| *byte == b'/')
        .all(|part| !part.is_empty() && part != b"." && part != b"..")
}

fn descendant(path: &[u8], directory: &[u8]) -> bool {
    if directory == b"/" {
        return path.len() > 1 && path.starts_with(directory);
    }
    path.starts_with(directory) && path.get(directory.len()) == Some(&b'/')
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct namespace_entry<'a> {
    path: &'a [u8],
    file: file_snapshot<'a>,
}

impl<'a> namespace_entry<'a> {
    pub fn new(path: &'a [u8], file: file_snapshot<'a>) -> Result<Self, file_error> {
        if !canonical_path(path) || path == b"/" {
            return Err(file_error::invalid_entry);
        }
        Ok(Self { path, file })
    }

    pub const fn path(self) -> &'a [u8] {
        self.path
    }

    pub const fn file(self) -> file_snapshot<'a> {
        self.file
    }
}

/// An explicitly complete immutable subtree of canonical absolute byte names.
/// The prefix denotes a directory; entries denote regular files. Intermediate
/// directories are implicit. Missing canonical names in this declared subtree
/// are absent. Other scopes and unsupported syntax do not become absence.
///
/// No normalization, symlink or directory-open semantics are supplied. Paths
/// are borrowed slices: this model imposes no fixed name length/depth buffer.
/// An embedding still accounts for its input/traversal work independently.
pub struct namespace<'a> {
    prefix: &'a [u8],
    entries: &'a [namespace_entry<'a>],
}

impl<'a> namespace<'a> {
    pub fn new(prefix: &'a [u8], entries: &'a [namespace_entry<'a>]) -> Result<Self, file_error> {
        if !canonical_path(prefix) {
            return Err(file_error::invalid_prefix);
        }
        for (index, entry) in entries.iter().enumerate() {
            if !descendant(entry.path, prefix) {
                return Err(file_error::invalid_entry);
            }
            for previous in &entries[..index] {
                if previous.path == entry.path {
                    return Err(file_error::duplicate_path);
                }
                if descendant(previous.path, entry.path) || descendant(entry.path, previous.path) {
                    return Err(file_error::conflicting_paths);
                }
                if previous.file.object == entry.file.object
                    && previous.file.version == entry.file.version
                    && previous.file.bytes != entry.file.bytes
                {
                    return Err(file_error::inconsistent_file);
                }
            }
        }
        Ok(Self { prefix, entries })
    }

    pub const fn prefix(&self) -> &'a [u8] {
        self.prefix
    }

    pub fn lookup(&self, path: &[u8]) -> Result<file_snapshot<'a>, file_error> {
        if !canonical_path(path) {
            return Err(file_error::unsupported_path);
        }
        if path == self.prefix {
            return Err(file_error::unsupported_path);
        }
        if !descendant(path, self.prefix) {
            return Err(file_error::out_of_scope);
        }
        for entry in self.entries {
            if entry.path == path {
                return Ok(entry.file);
            }
            // A file cannot be traversed as a directory; a known implicit
            // directory cannot be opened as a regular file by this model.
            if descendant(path, entry.path) || descendant(entry.path, path) {
                return Err(file_error::unsupported_path);
            }
        }
        Err(file_error::not_found)
    }
}

/// Internal handle returned only after open publication commits. Linux integer
/// fd reuse does not reject stale intent: an adapter resolves the current fd to
/// this handle. The generation prevents retained internal operations/handles
/// from accidentally targeting a later opening of that same integer slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct descriptor_handle {
    owner: client_identity,
    service_incarnation: u64,
    descriptor: u32,
    generation: u64,
}

impl descriptor_handle {
    pub const fn fd(self) -> u32 {
        self.descriptor
    }

    pub const fn generation(self) -> u64 {
        self.generation
    }

    pub const fn service_incarnation(self) -> u64 {
        self.service_incarnation
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum publication<'a> {
    opened {
        descriptor: u32,
    },
    read {
        descriptor: u32,
        offset: u64,
        bytes: &'a [u8],
    },
    closed {
        descriptor: u32,
    },
}

/// This is an embedding's synchronous report, not an authority receipt.
/// `committed` means all bytes and the result were atomically published.
/// `rejected` means neither was published. An indeterminate effect is `unknown`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum publication_result {
    committed,
    rejected,
    unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct descriptor<'a> {
    handle: descriptor_handle,
    file: file_snapshot<'a>,
    offset: u64,
    close_on_exec: bool,
}

/// One authenticated caller incarnation and one service lifetime. The trusted
/// embedding allocates a fresh service incarnation on replacement; recreating
/// the same numbers can accidentally admit old handles and is not safe recovery.
/// The constructor cannot establish global identity freshness.
///
/// Slots below `first_descriptor` are explicitly reserved outside this table;
/// this configuration does not itself create usable standard streams. Capacity
/// is a supplied per-instance resource budget, not a global descriptor limit.
pub struct file_service<'a, const capacity: usize> {
    owner: client_identity,
    incarnation: u64,
    first_descriptor: u32,
    descriptors: [Option<descriptor<'a>>; capacity],
    next_generation: u64,
    last_sequence: u64,
    fenced: bool,
}

// Any path out of a publication without a known returned outcome revokes the
// whole service. In particular, host catch_unwind cannot turn a callback panic
// after external publication into permission to retry with stale local state.
struct publication_guard<'service, 'a, const capacity: usize> {
    service: &'service mut file_service<'a, capacity>,
    resolved: bool,
}

impl<const capacity: usize> Drop for publication_guard<'_, '_, capacity> {
    fn drop(&mut self) {
        if !self.resolved {
            self.service.fence();
        }
    }
}

impl<'a, const capacity: usize> file_service<'a, capacity> {
    pub fn new(
        owner: client_identity,
        service_incarnation: u64,
        first_descriptor: u32,
    ) -> Result<Self, file_error> {
        if service_incarnation == 0 {
            return Err(file_error::invalid_identity);
        }
        let last = u64::try_from(capacity.saturating_sub(1))
            .ok()
            .and_then(|index| u64::from(first_descriptor).checked_add(index));
        if first_descriptor > i32::MAX as u32 || last.is_none_or(|number| number > i32::MAX as u64)
        {
            return Err(file_error::invalid_descriptor_range);
        }
        Ok(Self {
            owner,
            incarnation: service_incarnation,
            first_descriptor,
            descriptors: [None; capacity],
            next_generation: 1,
            last_sequence: 0,
            fenced: false,
        })
    }

    fn authenticate(&self, owner: client_identity) -> Result<(), file_error> {
        if owner != self.owner {
            return Err(file_error::wrong_owner);
        }
        if self.fenced {
            return Err(file_error::fenced);
        }
        Ok(())
    }

    fn invocation(&self, owner: client_identity, sequence: u64) -> Result<(), file_error> {
        self.authenticate(owner)?;
        if sequence == 0 || sequence <= self.last_sequence {
            return Err(file_error::stale_invocation);
        }
        Ok(())
    }

    fn index(&self, fd: u32) -> Result<usize, file_error> {
        let index = fd
            .checked_sub(self.first_descriptor)
            .and_then(|value| usize::try_from(value).ok())
            .filter(|index| *index < capacity)
            .ok_or(file_error::bad_descriptor)?;
        Ok(index)
    }

    fn retained(
        &self,
        owner: client_identity,
        handle: descriptor_handle,
    ) -> Result<(usize, descriptor<'a>), file_error> {
        self.authenticate(owner)?;
        if handle.owner != self.owner || handle.service_incarnation != self.incarnation {
            return Err(file_error::stale_handle);
        }
        let index = self.index(handle.descriptor)?;
        let descriptor = self.descriptors[index].ok_or(file_error::stale_handle)?;
        if descriptor.handle != handle {
            return Err(file_error::stale_handle);
        }
        Ok((index, descriptor))
    }

    fn publication(
        &mut self,
        event: publication<'a>,
        publish: impl FnOnce(publication<'a>) -> publication_result,
    ) -> Result<(), file_error> {
        let mut guard = publication_guard {
            service: self,
            resolved: false,
        };
        let outcome = publish(event);
        guard.resolved = outcome != publication_result::unknown;
        match outcome {
            publication_result::committed => Ok(()),
            publication_result::rejected => Err(file_error::publication_rejected),
            publication_result::unknown => Err(file_error::publication_unknown),
        }
    }

    fn fence(&mut self) {
        self.descriptors.fill(None);
        self.fenced = true;
    }

    /// Local validation failures have no publication and consume no sequence.
    /// Rejected publication also leaves committed state unchanged. This watermark
    /// orders committed operations only; it does not bind a rejected request's
    /// identity or prevent the embedding from changing a pending request body.
    /// The embedding must retain/bind exact retries and account for completed
    /// errno returns. All fallible calculations precede the publication callback.
    pub fn open(
        &mut self,
        owner: client_identity,
        sequence: u64,
        namespace: &namespace<'a>,
        path: &[u8],
        close_on_exec: bool,
        publish: impl FnOnce(publication<'a>) -> publication_result,
    ) -> Result<descriptor_handle, file_error> {
        self.invocation(owner, sequence)?;
        let file = namespace.lookup(path)?;
        if self.next_generation == 0 {
            return Err(file_error::generation_exhausted);
        }
        let index = self
            .descriptors
            .iter()
            .position(Option::is_none)
            .ok_or(file_error::table_full)?;
        // Constructor validated the entire table's signed Linux-fd range.
        let fd = self.first_descriptor + index as u32;
        let handle = descriptor_handle {
            owner,
            service_incarnation: self.incarnation,
            descriptor: fd,
            generation: self.next_generation,
        };
        let next_generation = self.next_generation.checked_add(1).unwrap_or(0);
        self.publication(publication::opened { descriptor: fd }, publish)?;
        self.descriptors[index] = Some(descriptor {
            handle,
            file,
            offset: 0,
            close_on_exec,
        });
        self.next_generation = next_generation;
        self.last_sequence = sequence;
        Ok(handle)
    }

    /// Publish min(count, budget, remaining bytes). A short read caused by the
    /// supplied work budget is not EOF. Count zero and actual EOF publish an
    /// empty slice; zero budget with available requested data is an error.
    pub fn read(
        &mut self,
        owner: client_identity,
        sequence: u64,
        handle: descriptor_handle,
        count: u64,
        budget: usize,
        publish: impl FnOnce(publication<'a>) -> publication_result,
    ) -> Result<usize, file_error> {
        self.invocation(owner, sequence)?;
        let (index, mut descriptor) = self.retained(owner, handle)?;
        let offset = usize::try_from(descriptor.offset).map_err(|_| file_error::offset_overflow)?;
        let remaining = descriptor
            .file
            .bytes
            .len()
            .checked_sub(offset)
            .ok_or(file_error::offset_overflow)?;
        if count != 0 && remaining != 0 && budget == 0 {
            return Err(file_error::invalid_budget);
        }
        let length = remaining
            .min(budget)
            .min(usize::try_from(count).unwrap_or(usize::MAX));
        let end = offset
            .checked_add(length)
            .ok_or(file_error::offset_overflow)?;
        let next_offset = descriptor
            .offset
            .checked_add(length as u64)
            .ok_or(file_error::offset_overflow)?;
        let bytes = descriptor
            .file
            .bytes
            .get(offset..end)
            .ok_or(file_error::offset_overflow)?;
        self.publication(
            publication::read {
                descriptor: handle.fd(),
                offset: descriptor.offset,
                bytes,
            },
            publish,
        )?;
        descriptor.offset = next_offset;
        self.descriptors[index] = Some(descriptor);
        self.last_sequence = sequence;
        Ok(length)
    }

    pub fn close(
        &mut self,
        owner: client_identity,
        sequence: u64,
        handle: descriptor_handle,
        publish: impl FnOnce(publication<'a>) -> publication_result,
    ) -> Result<(), file_error> {
        self.invocation(owner, sequence)?;
        let (index, _) = self.retained(owner, handle)?;
        self.publication(
            publication::closed {
                descriptor: handle.fd(),
            },
            publish,
        )?;
        self.descriptors[index] = None;
        self.last_sequence = sequence;
        Ok(())
    }

    pub fn handle_for_fd(
        &self,
        owner: client_identity,
        fd: u32,
    ) -> Result<descriptor_handle, file_error> {
        self.authenticate(owner)?;
        self.descriptors[self.index(fd)?]
            .map(|descriptor| descriptor.handle)
            .ok_or(file_error::bad_descriptor)
    }

    pub fn offset(
        &self,
        owner: client_identity,
        handle: descriptor_handle,
    ) -> Result<u64, file_error> {
        self.retained(owner, handle)
            .map(|(_, descriptor)| descriptor.offset)
    }

    pub fn file(
        &self,
        owner: client_identity,
        handle: descriptor_handle,
    ) -> Result<file_snapshot<'a>, file_error> {
        self.retained(owner, handle)
            .map(|(_, descriptor)| descriptor.file)
    }

    /// Stored descriptor policy only; no exec lifecycle is implemented here.
    pub fn close_on_exec(
        &self,
        owner: client_identity,
        handle: descriptor_handle,
    ) -> Result<bool, file_error> {
        self.retained(owner, handle)
            .map(|(_, descriptor)| descriptor.close_on_exec)
    }

    /// Trusted lifecycle action, never a caller-selected request. Idempotently
    /// revoke this whole instance, including handles from uncertain publication.
    pub fn retire(&mut self, owner: client_identity) -> Result<(), file_error> {
        if owner != self.owner {
            return Err(file_error::wrong_owner);
        }
        self.fence();
        Ok(())
    }

    pub const fn is_fenced(&self) -> bool {
        self.fenced
    }

    pub fn open_count(&self) -> usize {
        self.descriptors
            .iter()
            .filter(|entry| entry.is_some())
            .count()
    }

    /// Last committed file operation; not a ledger of every Linux invocation.
    pub const fn last_sequence(&self) -> u64 {
        self.last_sequence
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::vec;

    fn owner() -> client_identity {
        client_identity::new(71, 1).unwrap()
    }

    fn entries() -> [namespace_entry<'static>; 2] {
        [
            namespace_entry::new(b"/lib/a", file_snapshot::new(5, 1, b"abcdef").unwrap()).unwrap(),
            namespace_entry::new(b"/lib/empty", file_snapshot::new(6, 1, b"").unwrap()).unwrap(),
        ]
    }

    fn commit(_: publication<'_>) -> publication_result {
        publication_result::committed
    }

    fn never(_: publication<'_>) -> publication_result {
        panic!("validation failure must not publish")
    }

    fn state<'a, const capacity: usize>(
        service: &file_service<'a, capacity>,
    ) -> ([Option<descriptor<'a>>; capacity], u64, u64, bool) {
        (
            service.descriptors,
            service.next_generation,
            service.last_sequence,
            service.fenced,
        )
    }

    #[test]
    fn namespace_distinguishes_absence_scope_and_unsupported_syntax() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        assert_eq!(view.prefix(), b"/lib");
        assert_eq!(view.lookup(b"/lib/a").unwrap().bytes(), b"abcdef");
        assert_eq!(view.lookup(b"/lib/missing"), Err(file_error::not_found));
        assert_eq!(
            view.lookup(b"/lib/missing/deep"),
            Err(file_error::not_found)
        );
        for path in [b"/library/a".as_slice(), b"/lib2/a", b"/other/a", b"/"] {
            assert_eq!(view.lookup(path), Err(file_error::out_of_scope));
        }
        for path in [
            b"".as_slice(),
            b"lib/a",
            b"/lib",
            b"/lib/",
            b"/lib//a",
            b"/lib/./a",
            b"/lib/../a",
            b"/lib/a\0",
            b"/lib/a/child",
        ] {
            assert_eq!(view.lookup(path), Err(file_error::unsupported_path));
        }
        let nested = [namespace_entry::new(b"/lib/nested/file", entries[0].file()).unwrap()];
        let nested = namespace::new(b"/lib", &nested).unwrap();
        assert_eq!(
            nested.lookup(b"/lib/nested"),
            Err(file_error::unsupported_path)
        );
        assert_eq!(
            nested.lookup(b"/lib/nested/missing"),
            Err(file_error::not_found)
        );
        let root = namespace::new(b"/", &entries).unwrap();
        assert_eq!(root.lookup(b"/unknown"), Err(file_error::not_found));
        assert_eq!(root.lookup(b"/"), Err(file_error::unsupported_path));
    }

    #[test]
    fn binary_long_and_deep_names_have_no_fixed_path_buffer() {
        let file = file_snapshot::new(9, 1, b"held").unwrap();
        let mut long_path = b"/lib/".to_vec();
        long_path.extend_from_slice(&vec![b'x'; 8192]);
        let mut deep_path = b"/lib".to_vec();
        for _ in 0..5000 {
            deep_path.extend_from_slice(b"/x");
        }
        let binary_path = b"/lib/\xff\x80\xfe";
        let entries = [
            namespace_entry::new(&long_path, file).unwrap(),
            namespace_entry::new(&deep_path, file).unwrap(),
            namespace_entry::new(binary_path, file).unwrap(),
        ];
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut service = file_service::<3>::new(owner(), 90, 3).unwrap();
        for (index, path) in [&long_path[..], &deep_path[..], &binary_path[..]]
            .into_iter()
            .enumerate()
        {
            assert_eq!(view.lookup(path), Ok(file));
            let handle = service
                .open(owner(), index as u64 + 1, &view, path, false, commit)
                .unwrap();
            assert_eq!(handle.fd(), index as u32 + 3);
            assert_eq!(service.file(owner(), handle), Ok(file));
        }
        let binary_entries = [namespace_entry::new(b"/\xff/a", file).unwrap()];
        let binary_view = namespace::new(b"/\xff", &binary_entries).unwrap();
        assert_eq!(binary_view.lookup(b"/\xff/a"), Ok(file));
        assert_eq!(
            binary_view.lookup(b"/\xffx/a"),
            Err(file_error::out_of_scope)
        );
    }

    #[test]
    fn trusted_configuration_rejects_ambiguous_or_invalid_bindings() {
        assert_eq!(
            client_identity::new(0, 1),
            Err(file_error::invalid_identity)
        );
        assert_eq!(
            client_identity::new(1, 0),
            Err(file_error::invalid_identity)
        );
        assert_eq!(file_snapshot::new(0, 1, b""), Err(file_error::invalid_file));
        assert_eq!(file_snapshot::new(1, 0, b""), Err(file_error::invalid_file));
        let file = file_snapshot::new(1, 1, b"a").unwrap();
        assert_eq!(
            namespace_entry::new(b"/", file),
            Err(file_error::invalid_entry)
        );
        assert_eq!(
            namespace_entry::new(b"relative", file),
            Err(file_error::invalid_entry)
        );
        assert_eq!(
            namespace::new(b"/lib/", &[]).err(),
            Some(file_error::invalid_prefix)
        );
        let entry = namespace_entry::new(b"/lib/a", file).unwrap();
        assert_eq!(
            namespace::new(b"/library", &[entry]).err(),
            Some(file_error::invalid_entry)
        );
        assert_eq!(
            namespace::new(b"/lib/a", &[entry]).err(),
            Some(file_error::invalid_entry)
        );
        assert_eq!(
            namespace::new(b"/lib", &[entry, entry]).err(),
            Some(file_error::duplicate_path)
        );
        let child = namespace_entry::new(b"/lib/a/child", file).unwrap();
        for entries in [[entry, child], [child, entry]] {
            assert_eq!(
                namespace::new(b"/lib", &entries).err(),
                Some(file_error::conflicting_paths)
            );
        }
        let conflicting =
            namespace_entry::new(b"/lib/b", file_snapshot::new(1, 1, b"b").unwrap()).unwrap();
        assert_eq!(
            namespace::new(b"/lib", &[entry, conflicting]).err(),
            Some(file_error::inconsistent_file)
        );
        let alias = namespace_entry::new(b"/lib/b", file).unwrap();
        assert!(namespace::new(b"/lib", &[entry, alias]).is_ok());
        let version =
            namespace_entry::new(b"/lib/b", file_snapshot::new(1, 2, b"b").unwrap()).unwrap();
        assert!(namespace::new(b"/lib", &[entry, version]).is_ok());
        assert_eq!(owner().task(), 71);
        assert_eq!(owner().generation(), 1);
        assert_eq!(entry.path(), b"/lib/a");
        assert_eq!(file.object(), 1);
        assert_eq!(file.version(), 1);
        assert_eq!(file.len(), 1);
        assert!(!file.is_empty());
        assert!(file_snapshot::new(2, 1, b"").unwrap().is_empty());
    }

    #[test]
    fn descriptor_range_reservations_and_capacity_are_explicit() {
        assert_eq!(
            file_service::<1>::new(owner(), 0, 3).err(),
            Some(file_error::invalid_identity)
        );
        assert_eq!(
            file_service::<2>::new(owner(), 1, i32::MAX as u32).err(),
            Some(file_error::invalid_descriptor_range)
        );
        assert_eq!(
            file_service::<0>::new(owner(), 1, u32::MAX).err(),
            Some(file_error::invalid_descriptor_range)
        );
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut empty = file_service::<0>::new(owner(), 1, 3).unwrap();
        assert_eq!(
            empty.open(owner(), 1, &view, b"/lib/a", false, never),
            Err(file_error::table_full)
        );
        assert_eq!(empty.last_sequence(), 0);
        for first in [0, 3, i32::MAX as u32] {
            let mut service = file_service::<1>::new(owner(), 2, first).unwrap();
            let handle = service
                .open(owner(), 1, &view, b"/lib/a", true, |event| {
                    assert_eq!(event, publication::opened { descriptor: first });
                    publication_result::committed
                })
                .unwrap();
            assert_eq!(handle.fd(), first);
            assert_eq!(service.close_on_exec(owner(), handle), Ok(true));
            let before = state(&service);
            assert_eq!(
                service.open(owner(), 2, &view, b"/lib/a", false, never),
                Err(file_error::table_full)
            );
            assert_eq!(state(&service), before);
        }
    }

    #[test]
    fn bounded_reads_have_independent_offsets_zero_eof_and_short_semantics() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut service = file_service::<3>::new(owner(), 1, 3).unwrap();
        let a = service
            .open(owner(), 1, &view, b"/lib/a", false, commit)
            .unwrap();
        let b = service
            .open(owner(), 2, &view, b"/lib/a", true, commit)
            .unwrap();
        let empty = service
            .open(owner(), 3, &view, b"/lib/empty", false, commit)
            .unwrap();
        assert_eq!(service.close_on_exec(owner(), a), Ok(false));
        assert_eq!(
            service.read(owner(), 4, a, 0, 0, |event| {
                assert_eq!(
                    event,
                    publication::read {
                        descriptor: 3,
                        offset: 0,
                        bytes: b""
                    }
                );
                publication_result::committed
            }),
            Ok(0)
        );
        let before = state(&service);
        assert_eq!(
            service.read(owner(), 5, a, 1, 0, never),
            Err(file_error::invalid_budget)
        );
        assert_eq!(state(&service), before);
        assert_eq!(
            service.read(owner(), 5, a, u64::MAX, 4, |event| {
                assert_eq!(
                    event,
                    publication::read {
                        descriptor: 3,
                        offset: 0,
                        bytes: b"abcd"
                    }
                );
                publication_result::committed
            }),
            Ok(4)
        );
        assert_eq!(service.offset(owner(), a), Ok(4));
        assert_eq!(service.offset(owner(), b), Ok(0));
        assert_eq!(
            service.read(owner(), 6, b, 2, usize::MAX, |event| {
                assert_eq!(
                    event,
                    publication::read {
                        descriptor: 4,
                        offset: 0,
                        bytes: b"ab"
                    }
                );
                publication_result::committed
            }),
            Ok(2)
        );
        assert_eq!(
            service.read(owner(), 7, a, u64::MAX, usize::MAX, |event| {
                assert_eq!(
                    event,
                    publication::read {
                        descriptor: 3,
                        offset: 4,
                        bytes: b"ef"
                    }
                );
                publication_result::committed
            }),
            Ok(2)
        );
        for (sequence, handle, fd, offset) in [(8, a, 3, 6), (9, empty, 5, 0)] {
            assert_eq!(
                service.read(owner(), sequence, handle, u64::MAX, 0, |event| {
                    assert_eq!(
                        event,
                        publication::read {
                            descriptor: fd,
                            offset,
                            bytes: b""
                        }
                    );
                    publication_result::committed
                }),
                Ok(0)
            );
        }
        assert_eq!(service.last_sequence(), 9);
        assert_eq!(service.offset(owner(), b), Ok(2));
    }

    #[test]
    fn rejected_publication_preserves_every_committed_field_and_can_retry() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut service = file_service::<2>::new(owner(), 1, 3).unwrap();
        let before = state(&service);
        assert_eq!(
            service.open(owner(), 1, &view, b"/lib/a", true, |event| {
                assert_eq!(event, publication::opened { descriptor: 3 });
                publication_result::rejected
            }),
            Err(file_error::publication_rejected)
        );
        assert_eq!(state(&service), before);
        let handle = service
            .open(owner(), 1, &view, b"/lib/a", true, commit)
            .unwrap();
        assert_eq!(handle.generation(), 1);
        let before = state(&service);
        assert_eq!(
            service.read(owner(), 2, handle, 4, 3, |event| {
                assert_eq!(
                    event,
                    publication::read {
                        descriptor: 3,
                        offset: 0,
                        bytes: b"abc"
                    }
                );
                publication_result::rejected
            }),
            Err(file_error::publication_rejected)
        );
        assert_eq!(state(&service), before);
        assert_eq!(service.read(owner(), 2, handle, 4, 3, commit), Ok(3));
        let before = state(&service);
        assert_eq!(
            service.close(owner(), 3, handle, |event| {
                assert_eq!(event, publication::closed { descriptor: 3 });
                publication_result::rejected
            }),
            Err(file_error::publication_rejected)
        );
        assert_eq!(state(&service), before);
        assert_eq!(service.close(owner(), 3, handle, commit), Ok(()));
        assert_eq!(service.open_count(), 0);
        assert_eq!(service.last_sequence(), 3);
    }

    #[test]
    fn local_errors_do_not_publish_or_advance_the_committed_watermark() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut service = file_service::<1>::new(owner(), 1, 3).unwrap();
        let before = state(&service);
        for (path, error) in [
            (b"/else/a".as_slice(), file_error::out_of_scope),
            (b"/lib/no", file_error::not_found),
            (b"/lib/../a", file_error::unsupported_path),
        ] {
            assert_eq!(
                service.open(owner(), 1, &view, path, false, never),
                Err(error)
            );
            assert_eq!(state(&service), before);
        }
        // The core permits a different body at this uncommitted sequence. An
        // adapter, not this watermark, binds its pending authenticated request.
        service
            .open(owner(), 1, &view, b"/lib/a", false, commit)
            .unwrap();
        assert_eq!(service.last_sequence(), 1);
    }

    #[test]
    fn unknown_open_read_and_close_revoke_every_handle() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        for operation in 0..3 {
            let mut service = file_service::<3>::new(owner(), operation + 1, 3).unwrap();
            let a = service
                .open(owner(), 1, &view, b"/lib/a", false, commit)
                .unwrap();
            let b = service
                .open(owner(), 2, &view, b"/lib/empty", false, commit)
                .unwrap();
            let outcome = match operation {
                0 => service
                    .open(owner(), 3, &view, b"/lib/a", false, |_| {
                        publication_result::unknown
                    })
                    .map(|_| ()),
                1 => service
                    .read(owner(), 3, a, 4, 4, |_| publication_result::unknown)
                    .map(|_| ()),
                _ => service.close(owner(), 3, a, |_| publication_result::unknown),
            };
            assert_eq!(outcome, Err(file_error::publication_unknown));
            assert!(service.is_fenced());
            assert_eq!(service.open_count(), 0);
            assert_eq!(service.last_sequence(), 2);
            assert_eq!(service.offset(owner(), a), Err(file_error::fenced));
            assert_eq!(service.file(owner(), b), Err(file_error::fenced));
            assert_eq!(
                service.handle_for_fd(owner(), b.fd()),
                Err(file_error::fenced)
            );
            assert_eq!(
                service.open(owner(), 4, &view, b"/lib/a", false, never),
                Err(file_error::fenced)
            );
            assert_eq!(
                service.read(owner(), 4, a, 4, 4, never),
                Err(file_error::fenced)
            );
            assert_eq!(service.close(owner(), 4, a, never), Err(file_error::fenced));
            assert_eq!(service.retire(owner()), Ok(()));
            assert!(service.is_fenced());
        }
    }

    #[test]
    fn publication_unwinding_fences_open_read_and_close_before_host_reuse() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        for operation in 0..3 {
            let mut service = file_service::<2>::new(owner(), operation + 1, 3).unwrap();
            let handle = service
                .open(owner(), 1, &view, b"/lib/a", false, commit)
                .unwrap();
            let mut entered = false;
            let result = catch_unwind(AssertUnwindSafe(|| {
                let publish = |_: publication<'_>| {
                    entered = true;
                    panic!("external effect may already have happened");
                };
                match operation {
                    0 => service
                        .open(owner(), 2, &view, b"/lib/a", false, publish)
                        .map(|_| ()),
                    1 => service.read(owner(), 2, handle, 4, 4, publish).map(|_| ()),
                    _ => service.close(owner(), 2, handle, publish),
                }
            }));
            assert!(result.is_err());
            assert!(entered);
            assert!(service.is_fenced());
            assert_eq!(service.open_count(), 0);
            assert_eq!(service.last_sequence(), 1);
            assert_eq!(
                service.read(owner(), 2, handle, 4, 4, never),
                Err(file_error::fenced)
            );
        }
    }

    #[test]
    fn owners_service_incarnations_and_internal_generations_are_checked() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let owner_b = client_identity::new(owner().task(), 2).unwrap();
        let stranger = client_identity::new(72, owner().generation()).unwrap();
        let mut service = file_service::<2>::new(owner(), 10, 3).unwrap();
        let a = service
            .open(owner(), 1, &view, b"/lib/a", false, commit)
            .unwrap();
        let before = state(&service);
        for wrong in [owner_b, stranger] {
            assert_eq!(
                service.open(wrong, 2, &view, b"/lib/a", false, never),
                Err(file_error::wrong_owner)
            );
            assert_eq!(
                service.read(wrong, 2, a, 1, 1, never),
                Err(file_error::wrong_owner)
            );
            assert_eq!(
                service.close(wrong, 2, a, never),
                Err(file_error::wrong_owner)
            );
            assert_eq!(service.retire(wrong), Err(file_error::wrong_owner));
            assert_eq!(
                service.handle_for_fd(wrong, 3),
                Err(file_error::wrong_owner)
            );
            assert_eq!(state(&service), before);
        }
        let mut recreated = file_service::<1>::new(owner(), 11, 3).unwrap();
        let b = recreated
            .open(owner(), 1, &view, b"/lib/a", false, commit)
            .unwrap();
        assert_eq!(a.fd(), b.fd());
        assert_eq!(a.generation(), b.generation());
        assert_ne!(a.service_incarnation(), b.service_incarnation());
        assert_eq!(
            recreated.read(owner(), 2, a, 1, 1, never),
            Err(file_error::stale_handle)
        );
        let mut other_owner = file_service::<1>::new(owner_b, 12, 3).unwrap();
        let c = other_owner
            .open(owner_b, 1, &view, b"/lib/a", false, commit)
            .unwrap();
        assert_eq!(c.fd(), a.fd());
        assert_eq!(
            service.read(owner(), 2, c, 1, 1, never),
            Err(file_error::stale_handle)
        );
        let forged_generation = descriptor_handle {
            generation: a.generation() + 1,
            ..a
        };
        assert_eq!(
            service.read(owner(), 2, forged_generation, 1, 1, never),
            Err(file_error::stale_handle)
        );
        assert_eq!(
            service.handle_for_fd(owner(), 2),
            Err(file_error::bad_descriptor)
        );
        assert_eq!(
            service.handle_for_fd(owner(), 4),
            Err(file_error::bad_descriptor)
        );
        assert_eq!(
            service.handle_for_fd(owner(), u32::MAX),
            Err(file_error::bad_descriptor)
        );
        assert_eq!(state(&service), before);
    }

    #[test]
    fn reused_integer_fd_has_a_fresh_internal_handle_but_current_fd_lookup_succeeds() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut service = file_service::<2>::new(owner(), 1, 3).unwrap();
        let a = service
            .open(owner(), 1, &view, b"/lib/a", false, commit)
            .unwrap();
        let b = service
            .open(owner(), 2, &view, b"/lib/a", false, commit)
            .unwrap();
        service.close(owner(), 3, a, commit).unwrap();
        assert_eq!(service.offset(owner(), a), Err(file_error::stale_handle));
        let replacement = service
            .open(owner(), 4, &view, b"/lib/empty", false, commit)
            .unwrap();
        assert_eq!(replacement.fd(), a.fd());
        assert!(replacement.generation() > b.generation());
        assert_eq!(service.handle_for_fd(owner(), a.fd()), Ok(replacement));
        let before = state(&service);
        assert_eq!(
            service.read(owner(), 5, a, 1, 1, never),
            Err(file_error::stale_handle)
        );
        assert_eq!(
            service.close(owner(), 5, a, never),
            Err(file_error::stale_handle)
        );
        assert_eq!(state(&service), before);
    }

    #[test]
    fn replacement_namespace_cannot_rebind_an_already_open_file() {
        let old_file = file_snapshot::new(5, 1, b"old").unwrap();
        let new_file = file_snapshot::new(5, 2, b"replacement").unwrap();
        let old_entries = [namespace_entry::new(b"/lib/a", old_file).unwrap()];
        let new_entries = [namespace_entry::new(b"/lib/a", new_file).unwrap()];
        let old_view = namespace::new(b"/lib", &old_entries).unwrap();
        let new_view = namespace::new(b"/lib", &new_entries).unwrap();
        let mut service = file_service::<2>::new(owner(), 1, 3).unwrap();
        let old = service
            .open(owner(), 1, &old_view, b"/lib/a", false, commit)
            .unwrap();
        let new = service
            .open(owner(), 2, &new_view, b"/lib/a", false, commit)
            .unwrap();
        assert_eq!(service.file(owner(), old), Ok(old_file));
        assert_eq!(service.file(owner(), new), Ok(new_file));
        assert_eq!(
            service.read(owner(), 3, old, 100, 100, |event| {
                assert_eq!(
                    event,
                    publication::read {
                        descriptor: 3,
                        offset: 0,
                        bytes: b"old"
                    }
                );
                publication_result::committed
            }),
            Ok(3)
        );
        assert_eq!(service.offset(owner(), new), Ok(0));
        assert_eq!(
            service.read(owner(), 4, new, 100, 100, |event| {
                assert_eq!(
                    event,
                    publication::read {
                        descriptor: 4,
                        offset: 0,
                        bytes: b"replacement"
                    }
                );
                publication_result::committed
            }),
            Ok(11)
        );
    }

    #[test]
    fn sequence_and_handle_generation_exhaustion_never_wrap() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut service = file_service::<1>::new(owner(), 1, 3).unwrap();
        assert_eq!(
            service.open(owner(), 0, &view, b"/lib/a", false, never),
            Err(file_error::stale_invocation)
        );
        service.next_generation = u64::MAX;
        let before = state(&service);
        assert_eq!(
            service.open(owner(), 1, &view, b"/lib/a", false, |_| {
                publication_result::rejected
            }),
            Err(file_error::publication_rejected)
        );
        assert_eq!(state(&service), before);
        let last = service
            .open(owner(), 1, &view, b"/lib/a", false, commit)
            .unwrap();
        assert_eq!(last.generation(), u64::MAX);
        assert_eq!(service.next_generation, 0);
        service.close(owner(), 2, last, commit).unwrap();
        let before = state(&service);
        assert_eq!(
            service.open(owner(), 3, &view, b"/lib/a", false, never),
            Err(file_error::generation_exhausted)
        );
        assert_eq!(state(&service), before);
        let mut service = file_service::<1>::new(owner(), 2, 3).unwrap();
        let last = service
            .open(owner(), u64::MAX, &view, b"/lib/a", false, commit)
            .unwrap();
        let before = state(&service);
        for sequence in [0, 1, u64::MAX] {
            assert_eq!(
                service.read(owner(), sequence, last, 1, 1, never),
                Err(file_error::stale_invocation)
            );
            assert_eq!(
                service.close(owner(), sequence, last, never),
                Err(file_error::stale_invocation)
            );
        }
        assert_eq!(state(&service), before);
        assert_eq!(service.retire(owner()), Ok(()));
        assert_eq!(service.open_count(), 0);
    }

    #[test]
    fn impossible_offset_is_refused_before_slice_or_publication() {
        let entries = entries();
        let view = namespace::new(b"/lib", &entries).unwrap();
        let mut service = file_service::<1>::new(owner(), 1, 3).unwrap();
        let handle = service
            .open(owner(), 1, &view, b"/lib/a", false, commit)
            .unwrap();
        // Fault injection into otherwise private state tests the checked bound.
        service.descriptors[0].as_mut().unwrap().offset = u64::MAX;
        let before = state(&service);
        assert_eq!(
            service.read(owner(), 2, handle, u64::MAX, usize::MAX, never),
            Err(file_error::offset_overflow)
        );
        assert_eq!(state(&service), before);
    }
}
