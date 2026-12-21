// A `Long` or `Double` argument of `with` (row 15u22c6d): the receiver copy takes two slots, and its
// block is freed after the call. Each shape is its own function, so no two wide `with`s share a method.
fun stmtDouble() {
    with(2.5) { println(this) }
}

fun valDouble(): Unit {
    val w = with(2.5) { }
    println(w)
}

fun stmtLong() {
    with(5L) { println(this) }
}

fun valLong(): Long {
    val r = with(5L) { this + 1L }
    return r
}

fun paramDouble(x: Double) {
    with(x) { println(this) }
}

fun paramLong(x: Long): Long {
    val r = with(x) { this * 3L }
    return r
}

fun main() {
    stmtDouble()
    valDouble()
    stmtLong()
    println(valLong())
    paramDouble(1.5)
    println(paramLong(4L))
}
