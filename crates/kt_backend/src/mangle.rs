//! The mangled names of functions that take or return a value class: the suffix that kotlinc adds
//! to the name (`getBR-IiDvf-w`). Derived from kotlinc's `InlineClassManglingUtilsKt`
//! (`collectFunctionSignatureForManglingSuffix`, `md5base64`): the signature is the concatenation of
//! `L<name>;` for each value class (`?` after the name when nullable) and `_` for any other
//! parameter, then `:` and the element of a value-class return type; the suffix is the first five
//! bytes of its MD5, in URL-safe Base64 without padding.

use kt_front::types::Type;

/// The MD5 digest of a message (RFC 1321).
fn md5(message: &[u8]) -> [u8; 16] {
    const SHIFTS: [u32; 16] = [7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22];
    const SHIFTS2: [u32; 16] = [5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20];
    const SHIFTS3: [u32; 16] = [4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23];
    const SHIFTS4: [u32; 16] = [6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21];
    let constants: Vec<u32> = (0..64)
        .map(|index| ((index as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&((message.len() as u64).wrapping_mul(8)).to_le_bytes());
    for block in padded.chunks(64) {
        let words: Vec<u32> = block
            .chunks(4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            .collect();
        let [mut a, mut b, mut c, mut d] = state;
        for index in 0..64 {
            let (f, g) = match index / 16 {
                0 => ((b & c) | (!b & d), index % 16),
                1 => ((d & b) | (!d & c), (5 * index + 1) % 16),
                2 => (b ^ c ^ d, (3 * index + 5) % 16),
                _ => (c ^ (b | !d), (7 * index) % 16),
            };
            let shift = match index / 16 {
                0 => SHIFTS[index % 16],
                1 => SHIFTS2[index % 16],
                2 => SHIFTS3[index % 16],
                _ => SHIFTS4[index % 16],
            };
            let rotated = a
                .wrapping_add(f)
                .wrapping_add(constants[index])
                .wrapping_add(words[g])
                .rotate_left(shift);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(rotated);
        }
        state = [
            state[0].wrapping_add(a),
            state[1].wrapping_add(b),
            state[2].wrapping_add(c),
            state[3].wrapping_add(d),
        ];
    }
    let mut digest = [0u8; 16];
    for (index, word) in state.iter().enumerate() {
        digest[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    digest
}

/// The first five bytes of the MD5 of a signature, in URL-safe Base64 without padding.
pub fn md5base64(signature: &str) -> String {
    let digest = md5(signature.as_bytes());
    base64_url(&digest[..5])
}

fn base64_url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let value = chunk.iter().enumerate().fold(0u32, |acc, (index, byte)| {
            acc | (u32::from(*byte) << (16 - 8 * index))
        });
        for index in 0..=chunk.len() {
            let shift = 18 - 6 * index;
            text.push(char::from(ALPHABET[((value >> shift) & 63) as usize]));
        }
    }
    text
}

/// Whether a property name starts with `is` followed by a non-lowercase character (`isOn`, `is_x`,
/// `is1`; not `island`, `is`). Derived from `JvmAbi.startsWithIsPrefix` (upstream
/// `core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/JvmAbi.kt`, commit 9180ce6a).
pub fn starts_with_is_prefix(property: &str) -> bool {
    match property.strip_prefix("is") {
        Some(rest) => rest.chars().next().is_some_and(|c| !c.is_ascii_lowercase()),
        None => false,
    }
}

/// The JVM name of a property's getter: `get` and the name, with the mangling suffix when the
/// property's type is a value class (`getBR-IiDvf-w`). A name with the `is` prefix is its own getter
/// name (`isZero`). Upstream: `JvmAbi.getterName` (`JvmAbi.kt`, commit 9180ce6a).
pub fn getter_name(property: &str, ty: &Type) -> String {
    let mut chars = property.chars();
    let base = match chars.next() {
        _ if starts_with_is_prefix(property) => property.to_owned(),
        Some(first) => format!("get{}{}", first.to_uppercase(), chars.as_str()),
        None => "get".to_owned(),
    };
    match suffix(std::iter::empty(), ty) {
        Some(suffix) => format!("{base}-{suffix}"),
        None => base,
    }
}

/// The element of a type in a mangling signature: `L<name>;` for a value class, with `?` after the
/// name when it is nullable, and `_` for any other type.
fn element(ty: &Type) -> String {
    match ty {
        Type::Class { id, nullable, .. } if crate::code::value_class_underlying(id).is_some() => {
            format!("L{}{};", fq_name(id), if *nullable { "?" } else { "" })
        }
        _ => "_".to_owned(),
    }
}

/// The fully qualified name of a class, with dots and its nested classes after dots (`a.b.C.D`).
fn fq_name(id: &kt_front::names::ClassId) -> String {
    if id.package.is_empty() {
        id.relative.clone()
    } else {
        format!("{}.{}", id.package, id.relative)
    }
}

/// Whether a type is a value class (whose values are mangled into a name).
pub fn is_value(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if crate::code::value_class_underlying(id).is_some())
}

/// Whether a value of the type mangles the name of a function that takes or returns it. `kotlin.Result` is a
/// value class that kotlinc does not mangle, in either nullability (`getRequiresMangling`; derived from kotlinc
/// output, probe `h2`: `fun n(x: Result<Int>?)` is `n`, `fun r(): Result<Int>` is `r`, while `fun w(x: W)` with
/// `value class W(val x: Any?)` is `w-Wa-kRSU`).
pub fn is_mangled(ty: &Type) -> bool {
    is_value(ty) && !matches!(ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Result")
}

/// Whether a primary constructor is marked by a value class parameter. kotlinc makes such a constructor
/// private and adds a synthetic public constructor that takes a `DefaultConstructorMarker` after the
/// parameters (`Directives(Duration, DefaultConstructorMarker)`), which the other classes call with `null`.
/// `kotlin.Result` is excluded, as kotlinc does (`getRequiresMangling`).
/// Derived from kotlinc output (`Directives.class` of the fixture `elvis15r35g`).
pub fn constructor_marked<'a>(parameters: impl IntoIterator<Item = &'a Type>) -> bool {
    parameters.into_iter().any(|ty| match ty {
        Type::Class { id, .. } => is_value(ty) && id.internal_name() != "kotlin/Result",
        _ => false,
    })
}

/// The mangling suffix of a function taking the parameters and returning the type, or `None` when
/// neither a parameter nor the return type is a value class.
pub fn suffix<'a>(
    parameters: impl IntoIterator<Item = &'a Type>,
    returns: &Type,
) -> Option<String> {
    suffix_with(parameters, returns, is_mangled(returns))
}

/// The mangling suffix of a member of a class (a source function of a class), whose `kotlin.Result` return type is
/// mangled too: `fun r(): Result<Int>` in a class is `r-d1pmJ48`, while a top-level function is `r` (derived from
/// kotlinc output, probes `p10r` and `p9`).
pub fn member_suffix<'a>(
    parameters: impl IntoIterator<Item = &'a Type>,
    returns: &Type,
) -> Option<String> {
    suffix_with(parameters, returns, is_value(returns))
}

fn suffix_with<'a>(
    parameters: impl IntoIterator<Item = &'a Type>,
    returns: &Type,
    returned_mangled: bool,
) -> Option<String> {
    let parameters: Vec<&Type> = parameters.into_iter().collect();
    let mangled_parameters = parameters.iter().any(|ty| is_mangled(ty));
    let returned = returned_mangled.then_some(returns);
    if !mangled_parameters && returned.is_none() {
        return None;
    }
    let mut signature: String = parameters.iter().map(|ty| element(ty)).collect();
    if let Some(ty) = returned {
        signature.push(':');
        signature.push_str(&element(ty));
    }
    Some(md5base64(&signature))
}

#[cfg(test)]
mod tests {
    use super::md5base64;

    #[test]
    fn md5_suffix_matches_kotlinc() {
        assert_eq!(md5base64(":LName;"), "IiDvf-w");
        assert_eq!(md5base64("LName;"), "75PUH38");
    }
}
