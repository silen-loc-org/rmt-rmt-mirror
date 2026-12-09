//! The `kotlin.Metadata` data of the class of a suspend lambda (`sequence { yield(..) }`): `d1` is the
//! string table followed by the lambda's `Function` message (`<anonymous>`, returning `Unit`, with the
//! receiver `SequenceScope<T>`), `d2` the strings of the table. Derived from kotlinc 2.4.21 output
//! (fixture `seqyield15u35f2`): the message has `flags = 10` (`LOCAL` visibility, `FINAL`), name index
//! 0, return type `kotlin/Unit`, and the receiver `kotlin/sequences/SequenceScope<T>`; the strings are
//! numbered in the order `<anonymous>`, `kotlin/Unit`, `SequenceScope`, `T`.

use crate::bit_encoding::encode_bytes;
use crate::proto::Message;
use crate::string_table::StringTable;

const FIELD_FUNCTION_NAME: u32 = 2;
const FIELD_FUNCTION_RETURN_TYPE: u32 = 3;
const FIELD_FUNCTION_RECEIVER_TYPE: u32 = 5;
const FIELD_FUNCTION_FLAGS: u32 = 9;
const FIELD_TYPE_ARGUMENT: u32 = 2;
const FIELD_ARGUMENT_TYPE: u32 = 2;
const FIELD_TYPE_CLASS_NAME: u32 = 6;
/// The flags of the lambda's `invoke`: `LOCAL` visibility (5, shifted by one) and `FINAL` modality.
const LAMBDA_FUNCTION_FLAGS: i32 = 10;

/// The `(d1, d2)` of a suspend lambda's class whose receiver is `SequenceScope<argument>`, where
/// `argument` is the internal name of the type argument (`kotlin/Int`).
pub fn encode_suspend_lambda(argument: &str) -> (Vec<String>, Vec<String>) {
    let mut strings = StringTable::default();
    let mut function = Message::new();
    function.int32(FIELD_FUNCTION_NAME, strings.string_index("<anonymous>"));
    let mut returns = Message::new();
    returns.int32(
        FIELD_TYPE_CLASS_NAME,
        strings.class_name_index("kotlin/Unit"),
    );
    function.message(FIELD_FUNCTION_RETURN_TYPE, returns);
    let scope = strings.class_name_index("kotlin/sequences/SequenceScope");
    let mut type_argument = Message::new();
    type_argument.int32(FIELD_TYPE_CLASS_NAME, strings.class_name_index(argument));
    let mut argument_message = Message::new();
    argument_message.message(FIELD_ARGUMENT_TYPE, type_argument);
    let mut receiver = Message::new();
    receiver.message(FIELD_TYPE_ARGUMENT, argument_message);
    receiver.int32(FIELD_TYPE_CLASS_NAME, scope);
    function.message(FIELD_FUNCTION_RECEIVER_TYPE, receiver);
    function.int32(FIELD_FUNCTION_FLAGS, LAMBDA_FUNCTION_FLAGS);
    let mut data = strings.serialize_records();
    data.extend(function.into_bytes());
    (encode_bytes(&data), strings.into_strings())
}

#[cfg(test)]
mod tests {
    use super::encode_suspend_lambda;

    #[test]
    fn int_argument_has_the_kotlinc_strings() {
        let (d1, d2) = encode_suspend_lambda("kotlin/Int");
        assert_eq!(
            d2,
            vec!["<anonymous>", "", "Lkotlin/sequences/SequenceScope;", ""]
        );
        assert_eq!(d1.len(), 1);
    }
}
