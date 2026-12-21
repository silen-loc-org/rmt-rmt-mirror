// A `try` whose body is `Int` (or `Long`) and whose `catch` is `null`, in an `Int?` (or `Long?`) position, used as an
// expression body, a `val`, a return and a value passed on (row 15h241a).
fun parse(t: String): Int? {
    return try { t.toInt() } catch (e: NumberFormatException) { null }
}

fun parseExpr(t: String): Int? = try { t.toInt() } catch (e: NumberFormatException) { null }

fun parseVal(t: String): Int? {
    val x: Int? = try { t.toInt() } catch (e: NumberFormatException) { null }
    return x
}

fun parseLong(t: String): Long? {
    return try { t.toLong() } catch (e: NumberFormatException) { null }
}

fun sumOrNull(a: String, b: String): Int? {
    val x = parse(a) ?: return null
    val y = parse(b) ?: return null
    return x + y
}

fun main() {
    println(parse("12"))
    println(parse("x"))
    println(parseExpr("12"))
    println(parseExpr("x"))
    println(parseVal("12"))
    println(parseVal("x"))
    println(parseLong("9000000000"))
    println(parseLong("x"))
    println(sumOrNull("1", "2"))
    println(sumOrNull("1", "z"))
    val values = listOf("3", "q", "5").map { parse(it) }
    println(values)
}
