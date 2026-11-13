use crate::constant_pool::{ConstantPool, modified_utf8};
use crate::method::{Code, Frame, LocalEntry, Method, MethodWriter, VerificationType};

const MAGIC: u32 = 0xCAFE_BABE;
const TAG_INT: u8 = b'I';
const TAG_STRING: u8 = b's';
const TAG_ARRAY: u8 = b'[';

const VERIFICATION_TOP: u8 = 0;
const VERIFICATION_INTEGER: u8 = 1;
const VERIFICATION_OBJECT: u8 = 7;

/// A value of a class-level annotation element.
pub enum AnnotationValue {
    Int(i32),
    Ints(Vec<i32>),
    Strings(Vec<String>),
}

enum Element {
    Int(u16),
    String(u16),
    Array(Vec<Element>),
}

struct Annotation {
    descriptor: u16,
    pairs: Vec<(u16, Element)>,
}

struct MethodNames {
    code: Option<u16>,
    stack_map: Option<(u16, Vec<u8>)>,
    line_numbers: Option<u16>,
    local_variables: Option<u16>,
    annotations: Option<u16>,
    parameter_annotations: Option<u16>,
    signature: Option<u16>,
}

struct Field {
    access: u16,
    name: u16,
    descriptor: u16,
    annotations: Vec<u16>,
}

pub struct ClassWriter {
    pool: ConstantPool,
    major_version: u16,
    access: u16,
    this_class: u16,
    super_class: u16,
    fields: Vec<Field>,
    methods: Vec<Method>,
    annotations: Vec<Annotation>,
    invisible_annotations: Vec<Annotation>,
    source_file: Option<u16>,
    source_debug: Option<String>,
    /// The generic signature of the class, which the `Signature` attribute holds.
    class_signature: Option<u16>,
    /// The nested classes that the `InnerClasses` attribute lists: inner, outer, simple name and flags.
    inner_classes: Vec<(u16, u16, u16, u16)>,
}

impl ClassWriter {
    /// Declares the generic signature of the class, such as `Ljava/lang/Enum<LColor;>;`.
    pub fn visit_signature(&mut self, value: &str) {
        self.class_signature = Some(self.pool.utf8(value));
    }

    /// A class with a generic signature, which ASM numbers before the superclass.
    pub fn with_signature(
        access: u16,
        name: &str,
        super_name: &str,
        major_version: u16,
        signature: &str,
    ) -> Self {
        let mut writer = Self::new(access, name, "java/lang/Object", major_version);
        writer.pool = ConstantPool::default();
        writer.this_class = writer.pool.class(name);
        writer.class_signature = Some(writer.pool.utf8(signature));
        writer.super_class = writer.pool.class(super_name);
        writer
    }

    pub fn new(access: u16, name: &str, super_name: &str, major_version: u16) -> Self {
        let mut pool = ConstantPool::default();
        let this_class = pool.class(name);
        let super_class = pool.class(super_name);
        Self {
            pool,
            major_version,
            access,
            this_class,
            super_class,
            fields: Vec::new(),
            methods: Vec::new(),
            annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            source_file: None,
            source_debug: None,
            class_signature: None,
            inner_classes: Vec::new(),
        }
    }

    pub fn method(&mut self, access: u16, name: &str, descriptor: &str) -> MethodWriter<'_> {
        let name = self.pool.utf8(name);
        let descriptor = self.pool.utf8(descriptor);
        MethodWriter::new(&mut self.pool, access, name, descriptor)
    }

    /// Declares a field with the given type annotations. Only the annotation types are written.
    pub fn add_field(&mut self, access: u16, name: &str, descriptor: &str, annotations: &[&str]) {
        let name = self.pool.utf8(name);
        let descriptor = self.pool.utf8(descriptor);
        let annotations = annotations
            .iter()
            .map(|annotation| self.pool.utf8(annotation))
            .collect();
        self.fields.push(Field {
            access,
            name,
            descriptor,
            annotations,
        });
    }

    pub fn add_method(&mut self, method: Method) {
        self.methods.push(method);
    }

    pub fn visit_annotation(&mut self, descriptor: &str, values: Vec<(&str, AnnotationValue)>) {
        let annotation = self.annotation(descriptor, values);
        self.annotations.push(annotation);
    }

    /// Declares an annotation that is kept in the class file but not visible at run time, which
    /// kotlinc uses for `SourceDebugExtension`.
    pub fn visit_invisible_annotation(
        &mut self,
        descriptor: &str,
        values: Vec<(&str, AnnotationValue)>,
    ) {
        let annotation = self.annotation(descriptor, values);
        self.invisible_annotations.push(annotation);
    }

    fn annotation(&mut self, descriptor: &str, values: Vec<(&str, AnnotationValue)>) -> Annotation {
        let descriptor = self.pool.utf8(descriptor);
        let mut pairs = Vec::with_capacity(values.len());
        for (name, value) in values {
            let name = self.pool.utf8(name);
            let element = self.element(value);
            pairs.push((name, element));
        }
        Annotation { descriptor, pairs }
    }

    /// Declares the `SourceDebugExtension` attribute, which holds the source map of inlined code.
    pub fn visit_source_debug(&mut self, text: &str) {
        self.source_debug = Some(text.to_owned());
    }

    pub fn visit_source(&mut self, file: &str) {
        self.source_file = Some(self.pool.utf8(file));
    }

    /// Lists a nested class in the `InnerClasses` attribute. Its constant pool entries are created
    /// now: the inner class, then the outer class, then the simple name.
    pub fn visit_inner_class(&mut self, inner: &str, outer: &str, name: &str, access: u16) {
        let inner = self.pool.class(inner);
        let outer = self.pool.class(outer);
        let name = self.pool.utf8(name);
        self.inner_classes.push((inner, outer, name, access));
    }

    pub fn to_bytes(mut self) -> Vec<u8> {
        let field_annotations_name = self
            .fields
            .iter()
            .any(|field| !field.annotations.is_empty())
            .then(|| self.pool.utf8("RuntimeInvisibleAnnotations"));
        let mut method_names = Vec::with_capacity(self.methods.len());
        for method in &self.methods {
            let code = &method.code;
            let code_name =
                (method.access & ACC_ABSTRACT_METHOD == 0).then(|| self.pool.utf8("Code"));
            let stack_map = if code.frames.is_empty() {
                None
            } else {
                let name = self.pool.utf8("StackMapTable");
                let body = stack_map_body(&mut self.pool, &code.entry_locals, &code.frames);
                Some((name, body))
            };
            let line_numbers = (!code.lines.is_empty()).then(|| self.pool.utf8("LineNumberTable"));
            let local_variables =
                (!code.locals.is_empty()).then(|| self.pool.utf8("LocalVariableTable"));
            let signature = method.signature.map(|_| self.pool.utf8("Signature"));
            let annotations = (!method.annotations.is_empty())
                .then(|| self.pool.utf8("RuntimeInvisibleAnnotations"));
            let parameter_annotations = method
                .parameter_annotations
                .iter()
                .any(|annotations| !annotations.is_empty())
                .then(|| self.pool.utf8("RuntimeInvisibleParameterAnnotations"));
            method_names.push(MethodNames {
                code: code_name,
                stack_map,
                line_numbers,
                local_variables,
                annotations,
                parameter_annotations,
                signature,
            });
        }
        let class_signature_name = self.class_signature.map(|_| self.pool.utf8("Signature"));
        let inner_classes_name =
            (!self.inner_classes.is_empty()).then(|| self.pool.utf8("InnerClasses"));
        let source_name = self.source_file.map(|_| self.pool.utf8("SourceFile"));
        let debug_name = self
            .source_debug
            .as_ref()
            .map(|_| self.pool.utf8("SourceDebugExtension"));
        let annotations_name =
            (!self.annotations.is_empty()).then(|| self.pool.utf8("RuntimeVisibleAnnotations"));
        let invisible_name = (!self.invisible_annotations.is_empty())
            .then(|| self.pool.utf8("RuntimeInvisibleAnnotations"));
        let bootstrap_name =
            (!self.pool.bootstrap_methods.is_empty()).then(|| self.pool.utf8("BootstrapMethods"));

        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC.to_be_bytes());
        push_u16(&mut out, 0);
        push_u16(&mut out, self.major_version);
        self.pool.write_to(&mut out);
        push_u16(&mut out, self.access);
        push_u16(&mut out, self.this_class);
        push_u16(&mut out, self.super_class);
        push_u16(&mut out, 0);
        push_u16(&mut out, count(self.fields.len()));
        for field in &self.fields {
            write_field(&mut out, field, field_annotations_name);
        }
        push_u16(&mut out, count(self.methods.len()));
        for (method, names) in self.methods.iter().zip(&method_names) {
            write_method(&mut out, method, names);
        }

        let attribute_count = u16::from(class_signature_name.is_some())
            + u16::from(inner_classes_name.is_some())
            + u16::from(source_name.is_some())
            + u16::from(debug_name.is_some())
            + u16::from(annotations_name.is_some())
            + u16::from(invisible_name.is_some())
            + u16::from(bootstrap_name.is_some());
        push_u16(&mut out, attribute_count);
        if let (Some(name), Some(index)) = (class_signature_name, self.class_signature) {
            push_attribute(&mut out, name, &index.to_be_bytes());
        }
        if let Some(name) = inner_classes_name {
            let body = inner_classes_body(&self.inner_classes);
            push_attribute(&mut out, name, &body);
        }
        if let (Some(name), Some(file)) = (source_name, self.source_file) {
            push_attribute(&mut out, name, &file.to_be_bytes());
        }
        if let (Some(name), Some(text)) = (debug_name, &self.source_debug) {
            push_attribute(&mut out, name, &modified_utf8(text));
        }
        if let Some(name) = annotations_name {
            let body = annotations_body(&self.annotations);
            push_attribute(&mut out, name, &body);
        }
        if let Some(name) = invisible_name {
            let body = annotations_body(&self.invisible_annotations);
            push_attribute(&mut out, name, &body);
        }
        if let Some(name) = bootstrap_name {
            let body = bootstrap_methods_body(&self.pool.bootstrap_methods);
            push_attribute(&mut out, name, &body);
        }
        out
    }

    fn element(&mut self, value: AnnotationValue) -> Element {
        match value {
            AnnotationValue::Int(value) => Element::Int(self.pool.integer(value)),
            AnnotationValue::Ints(values) => Element::Array(
                values
                    .into_iter()
                    .map(|value| Element::Int(self.pool.integer(value)))
                    .collect(),
            ),
            AnnotationValue::Strings(values) => Element::Array(
                values
                    .iter()
                    .map(|value| Element::String(self.pool.utf8(value)))
                    .collect(),
            ),
        }
    }
}

fn write_field(out: &mut Vec<u8>, field: &Field, annotations_name: Option<u16>) {
    push_u16(out, field.access);
    push_u16(out, field.name);
    push_u16(out, field.descriptor);
    match annotations_name.filter(|_| !field.annotations.is_empty()) {
        Some(name) => {
            push_u16(out, 1);
            push_attribute(out, name, &annotation_list_body(&field.annotations));
        }
        None => push_u16(out, 0),
    }
}

/// The `ACC_ABSTRACT` flag of a method, which has no code: no `Code` attribute.
const ACC_ABSTRACT_METHOD: u16 = 0x0400;

fn write_method(out: &mut Vec<u8>, method: &Method, names: &MethodNames) {
    push_u16(out, method.access);
    push_u16(out, method.name);
    push_u16(out, method.descriptor);
    let parameter_annotations = names.parameter_annotations.map(|name| (name, method));
    let annotations = names.annotations.map(|name| (name, method));
    let signature = names.signature.zip(method.signature);
    let abstract_method = method.access & ACC_ABSTRACT_METHOD != 0;
    let attribute_count = u16::from(!abstract_method)
        + u16::from(annotations.is_some())
        + u16::from(parameter_annotations.is_some())
        + u16::from(signature.is_some());
    push_u16(out, attribute_count);
    if let (Some(name), false) = (names.code, abstract_method) {
        let body = code_body(&method.code, names);
        push_attribute(out, name, &body);
    }
    if let Some((name, index)) = signature {
        push_attribute(out, name, &index.to_be_bytes());
    }
    if let Some((name, method)) = annotations {
        let body = annotation_list_body(&method.annotations);
        push_attribute(out, name, &body);
    }
    if let Some((name, method)) = parameter_annotations {
        let body = parameter_annotations_body(&method.parameter_annotations);
        push_attribute(out, name, &body);
    }
}

fn code_body(code: &Code, names: &MethodNames) -> Vec<u8> {
    let mut body = Vec::new();
    push_u16(&mut body, code.max_stack);
    push_u16(&mut body, code.max_locals);
    let code_length = u32::try_from(code.bytes.len()).expect("method code exceeds u32");
    body.extend_from_slice(&code_length.to_be_bytes());
    body.extend_from_slice(&code.bytes);
    push_u16(&mut body, 0);

    let mut attributes = Vec::new();
    let mut attribute_count = 0;
    if let Some((name, stack_map)) = &names.stack_map {
        push_attribute(&mut attributes, *name, stack_map);
        attribute_count += 1;
    }
    if let Some(name) = names.line_numbers {
        let mut table = Vec::new();
        push_u16(&mut table, count(code.lines.len()));
        for &(pc, line) in &code.lines {
            push_u16(&mut table, pc);
            push_u16(&mut table, line);
        }
        push_attribute(&mut attributes, name, &table);
        attribute_count += 1;
    }
    if let Some(name) = names.local_variables {
        let mut table = Vec::new();
        push_u16(&mut table, count(code.locals.len()));
        for local in &code.locals {
            write_local(&mut table, local);
        }
        push_attribute(&mut attributes, name, &table);
        attribute_count += 1;
    }
    push_u16(&mut body, attribute_count);
    body.extend_from_slice(&attributes);
    body
}

fn write_local(out: &mut Vec<u8>, local: &LocalEntry) {
    push_u16(out, local.start);
    push_u16(out, local.end - local.start);
    push_u16(out, local.name);
    push_u16(out, local.descriptor);
    push_u16(out, local.slot);
}

/// The locals of a frame without the `Top`s at its end, which the verifier does not need.
fn trimmed(locals: &[VerificationType]) -> &[VerificationType] {
    let length = locals
        .iter()
        .rposition(|ty| *ty != VerificationType::Top)
        .map_or(0, |last| last + 1);
    &locals[..length]
}

/// Encodes the frames the way ASM does: each frame is compared with the one before it, and written
/// as `same`, `append`, `chop` or `full`. The first one is compared with the method's entry locals.
pub(crate) fn stack_map_body(
    pool: &mut ConstantPool,
    entry: &[VerificationType],
    frames: &[Frame],
) -> Vec<u8> {
    let mut body = Vec::new();
    push_u16(&mut body, count(frames.len()));
    let mut previous: Vec<VerificationType> = trimmed(entry).to_vec();
    let mut previous_pc: Option<u16> = None;
    for frame in frames {
        let locals = trimmed(&frame.locals).to_vec();
        let delta = match previous_pc {
            None => frame.pc,
            Some(pc) => frame.pc - pc - 1,
        };
        let added = locals.len().wrapping_sub(previous.len());
        if !frame.stack.is_empty() {
            if frame.stack.len() == 1 && locals == previous {
                if delta < 64 {
                    body.push(64 + delta as u8);
                } else {
                    body.push(247);
                    push_u16(&mut body, delta);
                }
                write_verification_type(pool, &mut body, &frame.stack[0]);
            } else {
                body.push(255);
                push_u16(&mut body, delta);
                push_u16(&mut body, count(locals.len()));
                for ty in &locals {
                    write_verification_type(pool, &mut body, ty);
                }
                push_u16(&mut body, count(frame.stack.len()));
                for ty in &frame.stack {
                    write_verification_type(pool, &mut body, ty);
                }
            }
        } else if locals == previous {
            if delta < 64 {
                body.push(delta as u8);
            } else {
                body.push(251);
                push_u16(&mut body, delta);
            }
        } else if locals.len() > previous.len()
            && added <= 3
            && locals.starts_with(&previous)
            && locals[previous.len()..]
                .iter()
                .all(|ty| *ty != VerificationType::Top)
        {
            body.push(251 + added as u8);
            push_u16(&mut body, delta);
            for ty in &locals[previous.len()..] {
                write_verification_type(pool, &mut body, ty);
            }
        } else if locals.len() < previous.len()
            && previous.len() - locals.len() <= 3
            && previous.starts_with(&locals)
        {
            body.push(251 - (previous.len() - locals.len()) as u8);
            push_u16(&mut body, delta);
        } else {
            body.push(255);
            push_u16(&mut body, delta);
            push_u16(&mut body, count(locals.len()));
            for ty in &locals {
                write_verification_type(pool, &mut body, ty);
            }
            push_u16(&mut body, 0);
        }
        previous = locals;
        previous_pc = Some(frame.pc);
    }
    body
}

fn write_verification_type(pool: &mut ConstantPool, out: &mut Vec<u8>, ty: &VerificationType) {
    match ty {
        VerificationType::Top => out.push(VERIFICATION_TOP),
        VerificationType::Integer => out.push(VERIFICATION_INTEGER),
        VerificationType::Object(class) => {
            out.push(VERIFICATION_OBJECT);
            let index = pool.class(class);
            push_u16(out, index);
        }
    }
}

/// The body of a `RuntimeInvisibleAnnotations` attribute: annotations without element values.
fn annotation_list_body(descriptors: &[u16]) -> Vec<u8> {
    let mut body = Vec::new();
    push_u16(&mut body, count(descriptors.len()));
    for &descriptor in descriptors {
        push_u16(&mut body, descriptor);
        push_u16(&mut body, 0);
    }
    body
}

fn parameter_annotations_body(parameters: &[Vec<u16>]) -> Vec<u8> {
    let mut body = vec![u8::try_from(parameters.len()).expect("too many parameters")];
    for annotations in parameters {
        push_u16(&mut body, count(annotations.len()));
        for &descriptor in annotations {
            push_u16(&mut body, descriptor);
            push_u16(&mut body, 0);
        }
    }
    body
}

fn annotations_body(annotations: &[Annotation]) -> Vec<u8> {
    let mut body = Vec::new();
    push_u16(&mut body, count(annotations.len()));
    for annotation in annotations {
        push_u16(&mut body, annotation.descriptor);
        push_u16(&mut body, count(annotation.pairs.len()));
        for (name, element) in &annotation.pairs {
            push_u16(&mut body, *name);
            write_element(&mut body, element);
        }
    }
    body
}

fn inner_classes_body(classes: &[(u16, u16, u16, u16)]) -> Vec<u8> {
    let mut body = Vec::new();
    push_u16(&mut body, count(classes.len()));
    for &(inner, outer, name, access) in classes {
        push_u16(&mut body, inner);
        push_u16(&mut body, outer);
        push_u16(&mut body, name);
        push_u16(&mut body, access);
    }
    body
}

fn bootstrap_methods_body(methods: &[(u16, Vec<u16>)]) -> Vec<u8> {
    let mut body = Vec::new();
    push_u16(&mut body, count(methods.len()));
    for (handle, arguments) in methods {
        push_u16(&mut body, *handle);
        push_u16(&mut body, count(arguments.len()));
        for argument in arguments {
            push_u16(&mut body, *argument);
        }
    }
    body
}

fn write_element(out: &mut Vec<u8>, element: &Element) {
    match element {
        Element::Int(index) => {
            out.push(TAG_INT);
            push_u16(out, *index);
        }
        Element::String(index) => {
            out.push(TAG_STRING);
            push_u16(out, *index);
        }
        Element::Array(items) => {
            out.push(TAG_ARRAY);
            push_u16(out, count(items.len()));
            for item in items {
                write_element(out, item);
            }
        }
    }
}

fn push_attribute(out: &mut Vec<u8>, name: u16, body: &[u8]) {
    push_u16(out, name);
    let length = u32::try_from(body.len()).expect("attribute exceeds u32");
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(body);
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn count(length: usize) -> u16 {
    u16::try_from(length).expect("class file table exceeds 65535 entries")
}
