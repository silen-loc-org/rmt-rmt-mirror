// `return try { .. } catch .. finally { .. }` as a value: kotlinc writes the return's line again at the `areturn`
// after the join, for a plain `Int` as well as for a boxed `Int?` (row 15h241a1). rmt does not.
fun plainFin(t: String): Int {
    return try { t.toInt() } catch (e: NumberFormatException) { -1 } finally { println("finally $t") }
}

fun boxFin(t: String): Int? {
    return try { t.toInt() } catch (e: NumberFormatException) { null } finally { println("finally $t") }
}

fun boxFinNoCatch(t: String): Int? {
    return try { t.toInt() } finally { println("finally $t") }
}

fun main() {
    println(plainFin("3"))
    println(boxFin("y"))
    println(boxFinNoCatch("4"))
}
