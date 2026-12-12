// Casts to primitive and String types from Any? and Any, smart casts of nullable reads, and the null messages.
class Holder(val payload: Any?, val other: Any)

fun asInt(x: Any?): Int = x as Int
fun asLong(x: Any?): Long = x as Long
fun asDouble(x: Any?): Double = x as Double
fun asBool(x: Any?): Boolean = x as Boolean
fun asChar(x: Any?): Char = x as Char
fun asStr(x: Any?): String = x as String
fun asAnyInt(x: Any): Int = x as Int
fun asNullableInt(x: Any?): Int? = x as Int?
fun safeInt(x: Any?): Int? = x as? Int
fun smartInt(p: Any?): Int = if (p is Int && (p as Int) > 3) p as Int else -1

fun payloadBigger(h: Holder): Boolean = h.payload is Int && (h.payload as Int) > 3
fun payloadInt(h: Holder): Int = h.payload as Int
fun payloadStr(h: Holder): String = h.payload as String

fun attempt(label: String, body: () -> Any?) {
    try {
        println("$label=${body()}")
    } catch (e: Exception) {
        println("$label threw ${e::class.simpleName}: ${e.message}")
    }
}

fun main() {
    attempt("asInt") { asInt(3) }
    attempt("asIntNull") { asInt(null) }
    attempt("asIntStr") { asInt("x") }
    attempt("asLong") { asLong(5L) }
    attempt("asLongNull") { asLong(null) }
    attempt("asDouble") { asDouble(1.5) }
    attempt("asDoubleNull") { asDouble(null) }
    attempt("asBool") { asBool(true) }
    attempt("asBoolNull") { asBool(null) }
    attempt("asChar") { asChar('c') }
    attempt("asCharNull") { asChar(null) }
    attempt("asStr") { asStr("t") }
    attempt("asStrNull") { asStr(null) }
    attempt("asStrInt") { asStr(4) }
    attempt("asAnyInt") { asAnyInt(9) }
    attempt("asNullableInt") { asNullableInt(null) }
    attempt("asNullableIntVal") { asNullableInt(8) }
    attempt("safeInt") { safeInt("x") }
    attempt("safeIntVal") { safeInt(7) }
    attempt("smartInt") { smartInt(5) }
    attempt("smartIntLow") { smartInt(1) }
    attempt("smartIntNull") { smartInt(null) }
    attempt("payloadBigger") { payloadBigger(Holder(5, "a")) }
    attempt("payloadBiggerLow") { payloadBigger(Holder(2, "a")) }
    attempt("payloadBiggerNull") { payloadBigger(Holder(null, "a")) }
    attempt("payloadInt") { payloadInt(Holder(6, "a")) }
    attempt("payloadIntNull") { payloadInt(Holder(null, "a")) }
    attempt("payloadStr") { payloadStr(Holder("s", "a")) }
    attempt("payloadStrNull") { payloadStr(Holder(null, "a")) }
}
