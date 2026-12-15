use super::{
    edition_syntax, enum_layout, error, function, identifier, kind, maximum_functions,
    maximum_parameters, maximum_record_layouts, parse_profile, record_identifier, record_layout,
    signature_type_code, unsigned, value_kind,
};

pub(super) const maximum_methods: usize = maximum_functions;
const maximum_direct_bases: usize = 2;
const maximum_inheritance_edges: usize = if cfg!(target_os = "none") { 2 } else { 3 };

/// A validated method body and its required receiver view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct method_target {
    pub function: usize,
    pub receiver_layout: u8,
}

#[derive(Clone, Copy)]
struct class_layout {
    bases: [Option<u8>; maximum_direct_bases],
    abstract_class: bool,
}

/// The static slot contract remains available even when it has no body.
#[derive(Clone, Copy)]
pub(super) struct method_signature {
    parameter_count: usize,
    parameters: [kind; maximum_parameters - 1],
    pub(super) return_kind: Option<kind>,
    // Exact nonreceiver types use the same codes as function signatures.
    types: [u8; maximum_parameters],
}

impl method_signature {
    const fn empty() -> Self {
        Self {
            parameter_count: 0,
            parameters: [kind::integer; maximum_parameters - 1],
            return_kind: None,
            types: [0; maximum_parameters],
        }
    }

    pub(super) const fn arguments(self) -> usize {
        self.parameter_count + 1
    }

    pub(super) fn parameters(&self) -> &[kind] {
        &self.parameters[..self.parameter_count]
    }

    fn bind(
        declaration: &method_declaration<'_>,
        profile: parse_profile,
        records: &[record_layout<'_>],
        enumerations: &[enum_layout<'_>],
    ) -> Result<Self, error> {
        let syntax = edition_syntax::text;
        let mut signature = Self::empty();
        signature.parameter_count = declaration.parameter_count;
        if declaration.result != "void" {
            signature.return_kind = Some(value_kind(
                declaration.result,
                profile,
                syntax,
                records,
                enumerations,
            )?);
        }
        signature.types[maximum_parameters - 1] =
            signature_type_code(declaration.result, profile, syntax, records, enumerations)?;
        for (index, spelling) in declaration.parameters[..declaration.parameter_count]
            .iter()
            .enumerate()
        {
            signature.parameters[index] =
                value_kind(spelling, profile, syntax, records, enumerations)?;
            signature.types[index] =
                signature_type_code(spelling, profile, syntax, records, enumerations)?;
        }
        Ok(signature)
    }
}

#[derive(Clone, Copy)]
struct method_slot<'a> {
    owner: u8,
    name: &'a str,
    virtual_method: bool,
    function: Option<usize>,
    signature: method_signature,
}

/// Source signature used only while binding metadata to function bodies.
#[derive(Clone, Copy)]
pub(super) struct method_declaration<'a> {
    implementation: Option<&'a str>,
    result: &'a str,
    parameters: [&'a str; maximum_parameters - 1],
    parameter_count: usize,
}

impl method_declaration<'_> {
    #[cfg(not(target_os = "none"))]
    pub(super) const fn implementation(&self) -> Option<&str> {
        self.implementation
    }

    pub(super) const fn empty() -> Self {
        Self {
            implementation: None,
            result: "",
            parameters: [""; maximum_parameters - 1],
            parameter_count: 0,
        }
    }
}

pub(super) struct class_plan<'a> {
    layouts: [Option<class_layout>; maximum_record_layouts],
    methods: [method_slot<'a>; maximum_methods],
    method_count: usize,
}

impl<'a> class_plan<'a> {
    pub(super) const fn new() -> Self {
        Self {
            layouts: [None; maximum_record_layouts],
            methods: [method_slot {
                owner: 0,
                name: "",
                virtual_method: false,
                function: None,
                signature: method_signature::empty(),
            }; maximum_methods],
            method_count: 0,
        }
    }

    pub(super) fn reset(&mut self) {
        self.layouts.fill(None);
        self.method_count = 0;
    }

    pub(super) fn register(&mut self, layout: u8, abstract_class: bool) -> Result<(), error> {
        let entry = &mut self.layouts[usize::from(layout)];
        if entry.is_some() {
            return Err(error::syntax);
        }
        *entry = Some(class_layout {
            bases: [None; maximum_direct_bases],
            abstract_class,
        });
        Ok(())
    }

    pub(super) fn is_class(&self, layout: u8) -> bool {
        self.layout(layout).is_some()
    }

    pub(super) fn is_abstract(&self, layout: u8) -> bool {
        self.layout(layout)
            .is_some_and(|class| class.abstract_class)
    }

    fn layout(&self, layout: u8) -> Option<class_layout> {
        self.layouts.get(usize::from(layout)).copied().flatten()
    }

    pub(super) fn parse_row(
        &mut self,
        owner: u8,
        line: &'a str,
        profile: parse_profile,
        records: &[record_layout<'a>],
        declarations: &mut [method_declaration<'a>; maximum_methods],
    ) -> Result<(), error> {
        if let Some(base) = line.strip_prefix("base ") {
            record_identifier(base)?;
            let base = records
                .iter()
                .position(|layout| layout.name == base)
                .ok_or(error::unsupported)? as u8;
            let class = self.layouts[usize::from(owner)]
                .as_mut()
                .ok_or(error::syntax)?;
            if class.bases.contains(&Some(base)) {
                return Err(error::unsupported);
            }
            let base_limit = if profile.disjoint_class_forms() {
                maximum_direct_bases
            } else {
                1
            };
            let entry = class.bases[..base_limit]
                .iter_mut()
                .find(|entry| entry.is_none())
                .ok_or(error::unsupported)?;
            *entry = Some(base);
            return Ok(());
        }
        let body = line.strip_prefix("method ").ok_or(error::unsupported)?;
        let owner_name = records[usize::from(owner)].name;
        let mut fields = body.split_ascii_whitespace();
        let name = fields.next().ok_or(error::syntax)?;
        identifier(name)?;
        let implementation = fields.next().ok_or(error::syntax)?;
        if quoted_type(fields.next())? != owner_name {
            return Err(error::syntax);
        }
        let result = quoted_type(fields.next())?;
        let (virtual_method, abstract_method) = match (fields.next(), fields.next()) {
            (Some("1"), Some("0")) => (true, false),
            (Some("0"), Some("0")) if profile.abstract_class_forms() => (false, false),
            (Some("1"), Some("1")) if profile.abstract_class_forms() => (true, true),
            _ => return Err(error::unsupported),
        };
        let implementation = if abstract_method {
            if implementation != "-" {
                return Err(error::syntax);
            }
            None
        } else {
            record_identifier(implementation)?;
            if implementation
                .strip_prefix(owner_name)
                .and_then(|remainder| remainder.strip_prefix("::"))
                != Some(name)
            {
                return Err(error::syntax);
            }
            Some(implementation)
        };
        let parameter_count = unsigned(fields.next().ok_or(error::syntax)?)?;
        if parameter_count >= maximum_parameters || self.method_count == maximum_methods {
            return Err(error::limit);
        }
        if self.own_slot(owner, name).is_some() {
            return Err(error::syntax);
        }
        let mut parameters = [""; maximum_parameters - 1];
        for parameter in &mut parameters[..parameter_count] {
            *parameter = quoted_type(fields.next())?;
        }
        if fields.next().is_some() {
            return Err(error::syntax);
        }
        declarations[self.method_count] = method_declaration {
            implementation,
            result,
            parameters,
            parameter_count,
        };
        self.methods[self.method_count] = method_slot {
            owner,
            name,
            virtual_method,
            function: None,
            signature: method_signature::empty(),
        };
        self.method_count += 1;
        Ok(())
    }

    pub(super) fn validate_inheritance(
        &self,
        profile: parse_profile,
        syntax: edition_syntax,
        records: &[record_layout<'a>],
        declared_types: &[&str],
    ) -> Result<(), error> {
        let edge_limit = if profile.abstract_class_forms() { 2 } else { 1 };
        #[cfg(not(target_os = "none"))]
        let edge_limit = if syntax.telemetry_relay() {
            maximum_inheritance_edges
        } else {
            edge_limit
        };
        #[cfg(target_os = "none")]
        let _ = (syntax, declared_types);

        #[cfg(not(target_os = "none"))]
        let declaration_starts = {
            let mut starts = [0; maximum_record_layouts];
            let mut next = 0;
            for (start, record) in starts.iter_mut().zip(records) {
                *start = next;
                next += record.field_ids().len();
            }
            starts
        };
        for (layout, class) in self.layouts.iter().enumerate() {
            let Some(class) = class else {
                continue;
            };
            for base in class.bases.into_iter().flatten() {
                let mut next = Some(base);
                for _ in 0..edge_limit {
                    let Some(ancestor) = next else { break };
                    let parent = self.layout(ancestor).ok_or(error::unsupported)?;
                    if parent.bases[1].is_some() {
                        return Err(error::unsupported);
                    }
                    next = parent.bases[0];
                }
                // Every branch must reach a single-parent root in bounds.
                // A cycle also leaves an outgoing edge after the final step.
                if next.is_some() {
                    return Err(error::unsupported);
                }
                let base = usize::from(base);
                let derived = &records[layout];
                for (index, field) in records[base].field_ids().iter().enumerate() {
                    let inherited = derived
                        .field_ids()
                        .iter()
                        .position(|candidate| candidate == field)
                        .ok_or(error::syntax)?;
                    if derived.field_kinds()[inherited] != records[base].field_kinds()[index] {
                        return Err(error::syntax);
                    }
                    #[cfg(not(target_os = "none"))]
                    if syntax.telemetry_relay()
                        && declared_types[declaration_starts[layout] + inherited]
                            != declared_types[declaration_starts[base] + index]
                    {
                        return Err(error::syntax);
                    }
                }
            }
            if let [Some(left), Some(right)] = class.bases {
                let right_branch = self.branch(right);
                if self
                    .branch(left)
                    .into_iter()
                    .flatten()
                    .any(|ancestor| right_branch.contains(&Some(ancestor)))
                {
                    return Err(error::unsupported);
                }
                let right_layout = &records[usize::from(right)];
                if records[usize::from(left)]
                    .field_ids()
                    .iter()
                    .any(|field| right_layout.field_kind(*field).is_some())
                {
                    return Err(error::unsupported);
                }
                // A name declared anywhere in a single-parent branch is
                // visible, even if a nearer declaration shadows its slot.
                if self.methods[..self.method_count].iter().any(|slot| {
                    self.assignable(slot.owner, left) && self.slot(right, slot.name).is_some()
                }) {
                    return Err(error::unsupported);
                }
            }
        }
        Ok(())
    }

    pub(super) fn bind(
        &mut self,
        profile: parse_profile,
        records: &[record_layout<'a>],
        enumerations: &[enum_layout<'a>],
        functions: &[function<'a>],
        declarations: &[method_declaration<'a>; maximum_methods],
    ) -> Result<(), error> {
        let mut bound_functions = [false; maximum_functions];
        for (slot, declaration) in self.methods[..self.method_count]
            .iter_mut()
            .zip(declarations)
        {
            slot.signature = method_signature::bind(declaration, profile, records, enumerations)?;
            let Some(implementation) = declaration.implementation else {
                continue;
            };
            let index = functions
                .iter()
                .position(|function| function.name == implementation)
                .ok_or(error::unsupported)?;
            let target = &functions[index];
            if target.parameter_count != slot.signature.arguments()
                || target.parameter_kinds().first() != Some(&kind::record(slot.owner))
                || target.signature_types[1..] != slot.signature.types
            {
                return Err(error::syntax);
            }
            slot.function = Some(index);
            bound_functions[index] = true;
        }
        for (function, bound) in functions.iter().zip(bound_functions) {
            if function.name.contains("::") && !bound {
                return Err(error::unsupported);
            }
        }
        for slot in &self.methods[..self.method_count] {
            // Inheritance validation guarantees a name can be found in at
            // most one parent branch.
            let Some(inherited) = self
                .layout(slot.owner)
                .into_iter()
                .flat_map(|class| class.bases.into_iter().flatten())
                .find_map(|base| self.slot(base, slot.name))
            else {
                continue;
            };
            let inherited = self.methods[usize::from(inherited)];
            if slot.signature.arguments() != inherited.signature.arguments()
                || slot.signature.types != inherited.signature.types
                || (inherited.virtual_method && !slot.virtual_method)
            {
                return Err(error::syntax);
            }
        }
        for (layout, class) in self.layouts.iter().enumerate() {
            if !class.is_some_and(|class| !class.abstract_class) {
                continue;
            }
            let layout = layout as u8;
            for slot in &self.methods[..self.method_count] {
                if slot.function.is_none() && self.assignable(slot.owner, layout) {
                    let selected = self.slot(layout, slot.name).ok_or(error::syntax)?;
                    if self.methods[usize::from(selected)].function.is_none() {
                        return Err(error::unsupported);
                    }
                }
            }
        }
        Ok(())
    }

    fn own_slot(&self, layout: u8, name: &str) -> Option<u8> {
        self.methods[..self.method_count]
            .iter()
            .position(|slot| slot.owner == layout && slot.name == name)
            .map(|index| index as u8)
    }

    fn branch(&self, parent: u8) -> [Option<u8>; maximum_inheritance_edges] {
        let mut branch = [None; maximum_inheritance_edges];
        let mut next = Some(parent);
        for entry in &mut branch {
            let Some(ancestor) = next else { break };
            let Some(class) = self.layout(ancestor) else {
                break;
            };
            *entry = next;
            next = class.bases[0];
        }
        branch
    }

    fn ancestry(&self, layout: u8) -> impl Iterator<Item = u8> + '_ {
        self.layout(layout).into_iter().flat_map(move |class| {
            core::iter::once(layout).chain(
                class
                    .bases
                    .into_iter()
                    .flatten()
                    .flat_map(|base| self.branch(base))
                    .flatten(),
            )
        })
    }

    pub(super) fn slot(&self, layout: u8, name: &str) -> Option<u8> {
        self.ancestry(layout)
            .find_map(|ancestor| self.own_slot(ancestor, name))
    }

    pub(super) fn assignable(&self, static_layout: u8, dynamic_layout: u8) -> bool {
        self.ancestry(dynamic_layout)
            .any(|ancestor| ancestor == static_layout)
    }

    fn call_slot(&self, layout: u8, slot: u8) -> Option<&method_slot<'a>> {
        let method = self.methods[..self.method_count].get(usize::from(slot))?;
        (self.slot(layout, method.name) == Some(slot)).then_some(method)
    }

    pub(super) fn signature(&self, layout: u8, slot: u8) -> Option<method_signature> {
        self.call_slot(layout, slot).map(|method| method.signature)
    }

    pub(super) fn target(
        &self,
        static_layout: u8,
        slot: u8,
        dynamic_layout: u8,
    ) -> Option<method_target> {
        if self.is_abstract(dynamic_layout) || !self.assignable(static_layout, dynamic_layout) {
            return None;
        }
        let static_slot = self.call_slot(static_layout, slot)?;
        let method = if static_slot.virtual_method {
            let selected = self.slot(dynamic_layout, static_slot.name)?;
            &self.methods[usize::from(selected)]
        } else {
            static_slot
        };
        Some(method_target {
            function: method.function?,
            receiver_layout: method.owner,
        })
    }
}

fn quoted_type(value: Option<&str>) -> Result<&str, error> {
    let value = value
        .and_then(|value| value.strip_prefix('"'))
        .and_then(|value| value.strip_suffix('"'))
        .ok_or(error::syntax)?;
    if value.is_empty() || value.contains(['"', '\\']) {
        return Err(error::syntax);
    }
    Ok(value)
}
