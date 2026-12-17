// The shapes of row 15u21a5aa that are not byte-identical yet (children 15u21a5aaa to 15u21a5aac): a primitive
// `both` printed directly, a `both` stored in an `Any` local, and a `both` in a binary operation. They must run the same.
inline fun <T, R> both(x: T, block: T.() -> R): T { x.block(); return x }

fun main() {
    println(both(4) { this * 2 })
    val o: Any = both(7) { this + 1 }
    println(o)
    val c = both(5) { this - 1 } + 1
    println(c)
}
