fun show(label: String, v: Any?) {
    println(label + " " + (v == null))
}

fun main() {
    val a: Any = emptyList<Int>()
    val b: Any = listOf(1, 2)
    val d: Any = emptyMap<String, Int>()
    val e: Any = mapOf("a" to 1, "b" to 2)
    val g: Any = setOf(1, 2)
    val h: Any = emptySet<Int>()
    show("empty-list-safe", a as? MutableList<Int>)
    show("listof2-safe", b as? MutableList<Int>)
    show("emptymap-safe", d as? MutableMap<String, Int>)
    show("mapof2-safe", e as? MutableMap<String, Int>)
    show("setof2-safe", g as? MutableSet<Int>)
    show("emptyset-safe", h as? MutableSet<Int>)
    println(a is MutableList<*>)
    println(b is MutableList<*>)
    println(d is MutableMap<*, *>)
    println(e is MutableMap<*, *>)
    println(g is MutableSet<*>)
    println(h is MutableSet<*>)
    println(e is Map<*, *>)
    val x: Any? = b
    val y = x as MutableList<Int>?
    println(y)
    println(runCatching { (a as MutableList<Int>?)!!.size }.isFailure)
}
