// Row 15u21a5aac: a primitive inline call as an operand of a primitive `+`, `-`, `*` or a comparison, and as the
// right operand of `1 + ..`. The comparison and `1 + both(..)` shapes are not byte-identical yet (children
// 15u21a5aaca, 15u21a5aacb), but they must run the same.
inline fun <T, R> both(x: T, block: T.() -> R): T { x.block(); return x }

fun main() {
    val c = both(5) { this - 1 } + 1
    println(c)
    println(both(5) { this - 1 } + 1)
    val d = both(7) { this * 2 } - 3
    println(d)
    val e = both(2) { this + 3 } * 4
    println(e)
    val f = 1 + both(5) { this - 1 }
    println(f)
    val g = both(5) { this - 1 } > 2
    println(g)
    println(both(5) { this - 1 } > 2)
    val h = both(9) { this + 1 } * both(3) { this + 1 }
    println(h)
    val k: Any = both(7) { this + 1 }
    println(k)
    val l = both(6L) { this + 1L }
    println(l + 1L)
}
