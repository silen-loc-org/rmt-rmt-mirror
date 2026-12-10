// Row 15u39a: SAM constructors whose type argument comes from the expected type: a parameter, a vararg element, sortWith.
fun interface Listener<in E> {
    fun on(e: E)
}

class Click(val x: Int, val label: String)

class Item(val qty: Int, val name: String)

fun take(l: Listener<Click>, c: Click) {
    l.on(c)
}

fun total(items: List<Item>, cmp: Comparator<Item>): Int = items.sortedWith(cmp).first().qty

fun main() {
    take(Listener { println("one ${it.x} ${it.label}") }, Click(1, "a"))
    val handlers = listOf<Listener<Click>>(
        Listener { println("two ${it.x}") },
        Listener { c -> println("three ${c.label}") },
    )
    for (h in handlers) h.on(Click(7, "b"))
    val items = mutableListOf(Item(4, "x"), Item(9, "y"), Item(2, "z"))
    items.sortWith(Comparator { a, b -> b.qty - a.qty })
    println(items.map { it.name })
    println(total(items, Comparator { a, b -> a.qty.compareTo(b.qty) }))
}
