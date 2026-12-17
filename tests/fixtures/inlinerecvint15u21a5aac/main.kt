// A primitive inline call as an operand of a primitive `+`, `-` or `*` (row 15u21a5aac): its box at the store is
// removed, so the call's value is the `int` local the body returns (`iconst_5; istore_2; iload_2; iconst_1; iadd`).
// The operands of a comparison and a spilled left operand (`1 + both(..)`) are other rows.
inline fun <T, R> both(x: T, block: T.() -> R): T { x.block(); return x }

fun main() {
    val c = both(5) { this - 1 } + 1
    println(c)
    println(both(5) { this - 1 } + 1)
    val d = both(7) { this * 2 } - 3
    println(d)
    val e = both(2) { this + 3 } * 4
    println(e)
}
