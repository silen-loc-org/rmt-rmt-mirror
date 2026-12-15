@JvmInline
value class Qty(val units: Int)

fun main() {
    val e: (Qty) -> List<Qty> = { listOf(it, it) }
    println(e(Qty(5)))
    val h: (Qty) -> Any = { it }
    println(h(Qty(8)))
    val k: (Qty) -> Unit = { println(it) }
    k(Qty(9))
}
