@JvmInline
value class Qty(val units: Int)

fun show(x: Any): String = "show=$x"

fun main() {
    val a: (Qty) -> String = { show(it) }
    println(a(Qty(1)))
    val b: (Qty) -> List<Any> = { listOf(it) }
    println(b(Qty(2)))
    val c: (Qty) -> Any? = { it }
    println(c(Qty(3)))
    val d: (Qty) -> Unit = { val o: Any = it; println(o) }
    d(Qty(4))
    val e: (Qty) -> Int = { listOf(it, it).size }
    println(e(Qty(5)))
    val f: (Qty) -> String = { it.toString() }
    println(f(Qty(6)))
}
