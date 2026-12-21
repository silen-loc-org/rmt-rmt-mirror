// A `try` whose body is `Int` and whose `catch` is `null`, in an `Int?` position: the try's type is `Int?`,
// and the body is boxed (row 15h241a).
fun parse(t: String): Int? {
    return try { t.toInt() } catch (e: NumberFormatException) { null }
}

fun parseExpr(t: String): Int? = try { t.toInt() } catch (e: NumberFormatException) { null }

fun parseVal(t: String): Int? {
    val x: Int? = try { t.toInt() } catch (e: NumberFormatException) { null }
    return x
}

fun trimOrNull(t: String): String? {
    return try { t.trim() } catch (e: IllegalStateException) { null }
}

fun fallback(t: String): Int? {
    return try { t.toInt() } catch (e: NumberFormatException) { -1 }
}

fun plain(t: String): Int {
    return try { t.toInt() } catch (e: NumberFormatException) { -1 }
}

fun main() {
    println(parse("12"))
    println(parse("x"))
    println(parseExpr("12"))
    println(parseExpr("x"))
    println(parseVal("12"))
    println(parseVal("x"))
    println(trimOrNull(" a "))
    println(fallback("x"))
    println(plain("x"))
}
