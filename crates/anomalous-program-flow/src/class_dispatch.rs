use super::{
    enum_layout, error, function, identifier, kind, maximum_functions, maximum_parameters,
    maximum_record_layouts, record_identifier, record_layout, signature_type_code, unsigned,
};

pub(super) const maximum_methods: usize = maximum_functions;

/// A validated method body and its required receiver view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct method_target {
    pub function: usize,
    pub receiver_layout: u8,
}

#[derive(Clone, Copy)]
struct class_layout {
    base: Option<u8>,
}

#[derive(Clone, Copy)]
struct method_slot<'a> {
    owner: u8,
    name: &'a str,
    function: usize,
}

/// Source signature used only while binding metadata to function bodies.
#[derive(Clone, Copy)]
pub(super) struct method_declaration<'a> {
    implementation: &'a str,
    result: &'a str,
    parameters: [&'a str; maximum_parameters - 1],
    parameter_count: usize,
}

impl method_declaration<'_> {
    pub(super) const fn empty() -> Self {
        Self {
            implementation: "",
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
                function: 0,
            }; maximum_methods],
            method_count: 0,
        }
    }

    pub(super) fn reset(&mut self) {
        self.layouts.fill(None);
        self.method_count = 0;
    }

    pub(super) fn register(&mut self, layout: u8) -> Result<(), error> {
        let entry = &mut self.layouts[usize::from(layout)];
        if entry.is_some() {
            return Err(error::syntax);
        }
        *entry = Some(class_layout { base: None });
        Ok(())
    }

    pub(super) fn is_class(&self, layout: u8) -> bool {
        self.layout(layout).is_some()
    }

    fn layout(&self, layout: u8) -> Option<class_layout> {
        self.layouts.get(usize::from(layout)).copied().flatten()
    }

    pub(super) fn parse_row(
        &mut self,
        owner: u8,
        line: &'a str,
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
            if class.base.replace(base).is_some() {
                return Err(error::unsupported);
            }
            return Ok(());
        }
        let body = line.strip_prefix("method ").ok_or(error::unsupported)?;
        let owner_name = records[usize::from(owner)].name;
        let mut fields = body.split_ascii_whitespace();
        let name = fields.next().ok_or(error::syntax)?;
        identifier(name)?;
        let implementation = fields.next().ok_or(error::syntax)?;
        record_identifier(implementation)?;
        if implementation
            .strip_prefix(owner_name)
            .and_then(|remainder| remainder.strip_prefix("::"))
            != Some(name)
            || quoted_type(fields.next())? != owner_name
        {
            return Err(error::syntax);
        }
        let result = quoted_type(fields.next())?;
        if fields.next() != Some("1") || fields.next() != Some("0") {
            return Err(error::unsupported);
        }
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
            function: 0,
        };
        self.method_count += 1;
        Ok(())
    }

    pub(super) fn bind(
        &mut self,
        records: &[record_layout<'a>],
        enumerations: &[enum_layout<'a>],
        functions: &[function<'a>],
        declarations: &[method_declaration<'a>; maximum_methods],
    ) -> Result<(), error> {
        for (layout, class) in self.layouts.iter().enumerate() {
            let Some(base) = class.and_then(|class| class.base) else {
                continue;
            };
            // The base must be a root class. This also excludes self edges
            // and cycles without a separate graph traversal.
            if self.layout(base).ok_or(error::unsupported)?.base.is_some() {
                return Err(error::unsupported);
            }
            let base = &records[usize::from(base)];
            for (&field, &kind) in base.field_ids().iter().zip(base.field_kinds()) {
                if records[layout].field_kind(field) != Some(kind) {
                    return Err(error::syntax);
                }
            }
        }

        let mut bound_functions = [false; maximum_functions];
        for (slot, declaration) in self.methods[..self.method_count]
            .iter_mut()
            .zip(declarations)
        {
            let index = functions
                .iter()
                .position(|function| function.name == declaration.implementation)
                .ok_or(error::unsupported)?;
            let target = &functions[index];
            if target.parameter_count != declaration.parameter_count + 1
                || target.parameter_kinds().first() != Some(&kind::record(slot.owner))
                || target.signature_types[maximum_parameters]
                    != signature_type_code(declaration.result, records, enumerations)?
            {
                return Err(error::syntax);
            }
            for (parameter, spelling) in declaration.parameters[..declaration.parameter_count]
                .iter()
                .enumerate()
            {
                if target.signature_types[parameter + 1]
                    != signature_type_code(spelling, records, enumerations)?
                {
                    return Err(error::syntax);
                }
            }
            slot.function = index;
            bound_functions[index] = true;
        }
        for (function, bound) in functions.iter().zip(bound_functions) {
            if function.name.contains("::") && !bound {
                return Err(error::unsupported);
            }
        }
        for slot in &self.methods[..self.method_count] {
            let Some(base) = self.layout(slot.owner).and_then(|class| class.base) else {
                continue;
            };
            let Some(inherited) = self.own_slot(base, slot.name) else {
                continue;
            };
            let target = &functions[slot.function];
            let inherited = &functions[self.methods[usize::from(inherited)].function];
            if target.parameter_count != inherited.parameter_count
                || target.signature_types[1..] != inherited.signature_types[1..]
            {
                return Err(error::syntax);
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

    pub(super) fn slot(&self, layout: u8, name: &str) -> Option<u8> {
        let class = self.layout(layout)?;
        self.own_slot(layout, name)
            .or_else(|| self.own_slot(class.base?, name))
    }

    pub(super) fn assignable(&self, static_layout: u8, dynamic_layout: u8) -> bool {
        self.layout(dynamic_layout).is_some_and(|class| {
            static_layout == dynamic_layout || class.base == Some(static_layout)
        })
    }

    pub(super) fn target(
        &self,
        static_layout: u8,
        slot: u8,
        dynamic_layout: u8,
    ) -> Option<method_target> {
        let static_slot = self.methods[..self.method_count].get(usize::from(slot))?;
        if !self.assignable(static_layout, dynamic_layout)
            || self.slot(static_layout, static_slot.name) != Some(slot)
        {
            return None;
        }
        let selected = self.slot(dynamic_layout, static_slot.name)?;
        let method = self.methods[usize::from(selected)];
        Some(method_target {
            function: method.function,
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
