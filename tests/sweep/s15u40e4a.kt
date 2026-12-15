@JvmInline
value class Qty(val units: Int)

fun main() {
    val l2: (Qty, Qty) -> Boolean = { p, q -> p == q }
    val l3: (Qty) -> Boolean = { it == it }
    val l4: (Qty) -> Boolean = { Qty(3) == it }
    val l7: (Qty) -> String = { "a$it b${it}" }
    val l8: (Qty) -> String = { "$it" }
    val l9: (Qty) -> Boolean = { val q = Qty(3); it == q }
    println(l2(Qty(1), Qty(2)).toString() + l3(Qty(1)).toString() + l4(Qty(3)).toString() + l7(Qty(5)) + l8(Qty(6)) + l9(Qty(3)))
}
