//! The class writer: the class file of one class, from its fields, methods and attributes.
//!
//! ASM: org/objectweb/asm/ClassWriter.java and FieldWriter.java (ASM 9.6). `toByteArray` first
//! adds the names of all attributes (the size phase), then writes; that is the order in which
//! kotlinc's constant pool gets them.

use crate::annotation::{self, AnnotationValue};
use crate::bytes::ByteVector;
use crate::method::MethodWriter;
use crate::opcodes as op;
use crate::symbols::{Constant, SymbolTable};

/// A field, with its constant value and annotations.
struct FieldWriter {
    access: i32,
    name_index: i32,
    descriptor_index: i32,
    signature_index: i32,
    constant_index: i32,
    visible_annotations: Vec<ByteVector>,
    invisible_annotations: Vec<ByteVector>,
}

pub struct ClassWriter {
    pub symbols: SymbolTable,
    version: i32,
    access: i32,
    this_class: i32,
    super_class: i32,
    interfaces: Vec<i32>,
    fields: Vec<FieldWriter>,
    methods: Vec<MethodWriter>,
    inner_classes: ByteVector,
    inner_class_count: i32,
    signature_index: i32,
    source_file_index: i32,
    source_debug: Option<String>,
    enclosing_class_index: i32,
    enclosing_method_index: i32,
    visible_annotations: Vec<ByteVector>,
    invisible_annotations: Vec<ByteVector>,
}

impl Default for ClassWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl ClassWriter {
    pub fn new() -> Self {
        ClassWriter {
            symbols: SymbolTable::new(),
            version: 0,
            access: 0,
            this_class: 0,
            super_class: 0,
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: Vec::new(),
            inner_classes: ByteVector::new(),
            inner_class_count: 0,
            signature_index: 0,
            source_file_index: 0,
            source_debug: None,
            enclosing_class_index: 0,
            enclosing_method_index: 0,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        }
    }

    /// `visitOuterClass`: the class that encloses a local or anonymous class, and the method it is
    /// declared in, if any.
    pub fn visit_outer_class(&mut self, owner: &str, method: Option<(&str, &str)>) {
        self.enclosing_class_index = self.symbols.add_constant_class(owner).index;
        self.enclosing_method_index = match method {
            Some((name, descriptor)) => self.symbols.add_constant_name_and_type(name, descriptor),
            None => 0,
        };
    }

    /// `visit`: the class's version, access flags, name, signature, superclass and interfaces.
    pub fn visit(
        &mut self,
        version: i32,
        access: i32,
        name: &str,
        signature: Option<&str>,
        super_name: Option<&str>,
        interfaces: &[&str],
    ) {
        self.version = version;
        self.access = access;
        self.this_class = self
            .symbols
            .set_major_version_and_class_name(version & 0xFFFF, name);
        if let Some(signature) = signature {
            self.signature_index = self.symbols.add_constant_utf8(signature);
        }
        self.super_class = match super_name {
            Some(super_name) => self.symbols.add_constant_class(super_name).index,
            None => 0,
        };
        for interface in interfaces {
            let index = self.symbols.add_constant_class(interface).index;
            self.interfaces.push(index);
        }
    }

    pub fn visit_source(&mut self, file: &str) {
        self.source_file_index = self.symbols.add_constant_utf8(file);
    }

    /// `visitSource(file, debug)`: the `SourceDebugExtension`, which kotlinc uses for inline
    /// functions' line mappings (SMAP).
    pub fn visit_source_debug(&mut self, text: &str) {
        self.source_debug = Some(text.to_owned());
    }

    /// `visitInnerClass`: a nested class and where it is declared.
    pub fn visit_inner_class(
        &mut self,
        name: &str,
        outer: Option<&str>,
        inner: Option<&str>,
        access: i32,
    ) {
        let name_index = self.symbols.add_constant_class(name).index;
        if self.symbols.class_info(name_index) == 0 {
            self.inner_class_count += 1;
            self.inner_classes.put_short(name_index);
            let outer_index = match outer {
                Some(outer) => self.symbols.add_constant_class(outer).index,
                None => 0,
            };
            self.inner_classes.put_short(outer_index);
            let inner_index = match inner {
                Some(inner) => self.symbols.add_constant_utf8(inner),
                None => 0,
            };
            self.inner_classes.put_short(inner_index);
            self.inner_classes.put_short(access);
            self.symbols
                .set_class_info(name_index, self.inner_class_count);
        }
    }

    pub fn add_annotation(
        &mut self,
        descriptor: &str,
        visible: bool,
        values: &[(&str, AnnotationValue)],
    ) {
        let encoded = annotation::encode_annotation(&mut self.symbols, descriptor, values);
        if visible {
            self.visible_annotations.push(encoded);
        } else {
            self.invisible_annotations.push(encoded);
        }
    }

    /// `visitField`: a field, with its constant value if it has one.
    pub fn add_field(
        &mut self,
        access: i32,
        name: &str,
        descriptor: &str,
        signature: Option<&str>,
        constant: Option<&Constant>,
    ) -> usize {
        let name_index = self.symbols.add_constant_utf8(name);
        let descriptor_index = self.symbols.add_constant_utf8(descriptor);
        let signature_index = match signature {
            Some(signature) => self.symbols.add_constant_utf8(signature),
            None => 0,
        };
        let constant_index = match constant {
            Some(constant) => self.symbols.add_constant(constant).index,
            None => 0,
        };
        self.fields.push(FieldWriter {
            access,
            name_index,
            descriptor_index,
            signature_index,
            constant_index,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
        self.fields.len() - 1
    }

    pub fn add_field_annotation(
        &mut self,
        field: usize,
        descriptor: &str,
        visible: bool,
        values: &[(&str, AnnotationValue)],
    ) {
        let encoded = annotation::encode_annotation(&mut self.symbols, descriptor, values);
        if visible {
            self.fields[field].visible_annotations.push(encoded);
        } else {
            self.fields[field].invisible_annotations.push(encoded);
        }
    }

    /// Adds a method, which was started with `MethodWriter::new` on this class's symbol table.
    pub fn add_method(&mut self, method: MethodWriter) {
        self.methods.push(method);
    }

    /// `toByteArray`: the class file. Fails when a count or a size does not fit the class file's
    /// fields, or the constant pool has more than 65535 entries (row 15r44c7d): the error names the
    /// class and the limit.
    pub fn to_bytes(&mut self) -> Result<Vec<u8>, String> {
        // The size phase: the names of the attributes, in kotlinc's order.
        for field in &self.fields {
            if field.constant_index != 0 {
                self.symbols.add_constant_utf8("ConstantValue");
            }
            if field.signature_index != 0 {
                self.symbols.add_constant_utf8("Signature");
            }
            if field.access & op::ACC_DEPRECATED != 0 {
                self.symbols.add_constant_utf8("Deprecated");
            }
            if !field.visible_annotations.is_empty() {
                self.symbols.add_constant_utf8("RuntimeVisibleAnnotations");
            }
            if !field.invisible_annotations.is_empty() {
                self.symbols
                    .add_constant_utf8("RuntimeInvisibleAnnotations");
            }
        }
        for method in &self.methods {
            method.touch_names(&mut self.symbols);
        }
        if self.inner_class_count > 0 {
            self.symbols.add_constant_utf8("InnerClasses");
        }
        if self.enclosing_class_index != 0 {
            self.symbols.add_constant_utf8("EnclosingMethod");
        }
        if self.signature_index != 0 {
            self.symbols.add_constant_utf8("Signature");
        }
        if self.source_file_index != 0 {
            self.symbols.add_constant_utf8("SourceFile");
        }
        if self.source_debug.is_some() {
            self.symbols.add_constant_utf8("SourceDebugExtension");
        }
        if self.access & op::ACC_DEPRECATED != 0 {
            self.symbols.add_constant_utf8("Deprecated");
        }
        if !self.visible_annotations.is_empty() {
            self.symbols.add_constant_utf8("RuntimeVisibleAnnotations");
        }
        if !self.invisible_annotations.is_empty() {
            self.symbols
                .add_constant_utf8("RuntimeInvisibleAnnotations");
        }
        self.symbols.compute_bootstrap_methods_size();

        let mut out = ByteVector::new();
        out.put_int(0xCAFE_BABEu32 as i32).put_int(self.version);
        self.symbols.put_constant_pool(&mut out);
        let interface_count = self
            .symbols
            .short_value(self.interfaces.len(), "interfaces");
        let field_count = self.symbols.short_value(self.fields.len(), "fields");
        let method_count = self.symbols.short_value(self.methods.len(), "methods");
        let mask = if (self.version & 0xFFFF) < 49 {
            op::ACC_SYNTHETIC
        } else {
            0
        };
        out.put_short(self.access & !mask)
            .put_short(self.this_class)
            .put_short(self.super_class);
        out.put_short(interface_count);
        for &interface in &self.interfaces {
            out.put_short(interface);
        }
        out.put_short(field_count);
        for field in &self.fields {
            put_field(&mut self.symbols, field, &mut out);
        }
        out.put_short(method_count);
        for method in &self.methods {
            method.put_method_info(&mut self.symbols, &mut out);
        }

        let mut attributes = 0;
        if self.inner_class_count > 0 {
            attributes += 1;
        }
        if self.enclosing_class_index != 0 {
            attributes += 1;
        }
        if self.signature_index != 0 {
            attributes += 1;
        }
        if self.source_file_index != 0 {
            attributes += 1;
        }
        if self.source_debug.is_some() {
            attributes += 1;
        }
        if self.access & op::ACC_DEPRECATED != 0 {
            attributes += 1;
        }
        if !self.visible_annotations.is_empty() {
            attributes += 1;
        }
        if !self.invisible_annotations.is_empty() {
            attributes += 1;
        }
        if self.symbols.has_bootstrap_methods() {
            attributes += 1;
        }
        out.put_short(attributes);
        if self.inner_class_count > 0 {
            let name = self.symbols.add_constant_utf8("InnerClasses");
            let length = self
                .symbols
                .int_value(self.inner_classes.len() + 2, "InnerClasses attribute");
            let count = self
                .symbols
                .short_value(self.inner_class_count as usize, "InnerClasses entries");
            out.put_short(name)
                .put_int(length)
                .put_short(count)
                .put_bytes(&self.inner_classes.data);
        }
        if self.enclosing_class_index != 0 {
            let name = self.symbols.add_constant_utf8("EnclosingMethod");
            out.put_short(name)
                .put_int(4)
                .put_short(self.enclosing_class_index)
                .put_short(self.enclosing_method_index);
        }
        if self.signature_index != 0 {
            let name = self.symbols.add_constant_utf8("Signature");
            out.put_short(name)
                .put_int(2)
                .put_short(self.signature_index);
        }
        if self.source_file_index != 0 {
            let name = self.symbols.add_constant_utf8("SourceFile");
            out.put_short(name)
                .put_int(2)
                .put_short(self.source_file_index);
        }
        if let Some(debug) = &self.source_debug {
            let name = self.symbols.add_constant_utf8("SourceDebugExtension");
            let bytes = crate::bytes::modified_utf8(debug);
            let length = self
                .symbols
                .int_value(bytes.len(), "SourceDebugExtension attribute");
            out.put_short(name).put_int(length).put_bytes(&bytes);
        }
        if self.access & op::ACC_DEPRECATED != 0 {
            let name = self.symbols.add_constant_utf8("Deprecated");
            out.put_short(name).put_int(0);
        }
        if !self.visible_annotations.is_empty() {
            annotation::put_annotations(
                &mut self.symbols,
                "RuntimeVisibleAnnotations",
                &self.visible_annotations,
                &mut out,
            );
        }
        if !self.invisible_annotations.is_empty() {
            annotation::put_annotations(
                &mut self.symbols,
                "RuntimeInvisibleAnnotations",
                &self.invisible_annotations,
                &mut out,
            );
        }
        self.symbols.put_bootstrap_methods(&mut out);
        // A constant added while the attributes were written is past the pool that was written.
        let pool_count = self.symbols.constant_pool_count();
        if pool_count > 65535 {
            self.symbols.fail(format!(
                "constant pool has {} entries, the limit is 65535",
                pool_count - 1
            ));
        }
        match self.symbols.take_error() {
            Some(reason) => Err(format!(
                "cannot write class {}: {reason}",
                self.symbols.class_name()
            )),
            None => Ok(out.data),
        }
    }
}

fn put_field(symbols: &mut SymbolTable, field: &FieldWriter, out: &mut ByteVector) {
    let use_synthetic = symbols.major_version() < 49;
    let mask = if use_synthetic { op::ACC_SYNTHETIC } else { 0 };
    out.put_short(field.access & !mask)
        .put_short(field.name_index)
        .put_short(field.descriptor_index);
    let mut attributes = 0;
    if field.constant_index != 0 {
        attributes += 1;
    }
    if field.signature_index != 0 {
        attributes += 1;
    }
    if field.access & op::ACC_DEPRECATED != 0 {
        attributes += 1;
    }
    if !field.visible_annotations.is_empty() {
        attributes += 1;
    }
    if !field.invisible_annotations.is_empty() {
        attributes += 1;
    }
    out.put_short(attributes);
    if field.constant_index != 0 {
        let name = symbols.add_constant_utf8("ConstantValue");
        out.put_short(name)
            .put_int(2)
            .put_short(field.constant_index);
    }
    if field.signature_index != 0 {
        let name = symbols.add_constant_utf8("Signature");
        out.put_short(name)
            .put_int(2)
            .put_short(field.signature_index);
    }
    if field.access & op::ACC_DEPRECATED != 0 {
        let name = symbols.add_constant_utf8("Deprecated");
        out.put_short(name).put_int(0);
    }
    if !field.visible_annotations.is_empty() {
        annotation::put_annotations(
            symbols,
            "RuntimeVisibleAnnotations",
            &field.visible_annotations,
            out,
        );
    }
    if !field.invisible_annotations.is_empty() {
        annotation::put_annotations(
            symbols,
            "RuntimeInvisibleAnnotations",
            &field.invisible_annotations,
            out,
        );
    }
}
