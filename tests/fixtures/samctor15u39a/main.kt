// Row 15u39a: a SAM constructor (`Listener { .. }`, `Comparator { .. }`) with no written type argument takes its
// type argument from the expected type: a parameter, a `listOf<..>` element, or the parameter of `sortWith`.
fun interface Listener<in E> {
    fun on(e: E)
}

class Click(val x: Int)

class Qty(val qty: Int)

fun take(l: Listener<Click>) {
    l.on(Click(5))
}

fun main() {
    take(Listener { println("h ${it.x}") })
    val handlers = listOf<Listener<Click>>(
        Listener { println("a ${it.x}") },
        Listener { println("b ${it.x}") },
    )
    handlers[1].on(Click(4))
    val byQty = mutableListOf(Qty(2), Qty(7), Qty(1))
    byQty.sortWith(Comparator { a, b -> b.qty - a.qty })
    println(byQty.map { it.qty })
}
