// A value class of the module over `String` given to library inline functions over a `List`, and to a few that
// take a value directly (row 15u39e10a): the lowered lambda reads and results, and the shapes still printed
// with the value's `box-impl` order differing (ok-run) are run here as the sweep's run check.
@JvmInline
value class Sku(val code: String)

fun main() {
    val xs = listOf(Sku("a1"), Sku("b2"), Sku("c3"))
    println(xs.fold(Sku("z")) { acc, x -> x })
    println(xs.map { it.code.length })
    println(xs.map { it })
    println(xs.filter { it.code.startsWith("b") })
    println(xs.find { it.code == "c3" })
    println(xs.firstOrNull { it.code.isNotEmpty() })
    println(xs.maxByOrNull { it.code })
    println(xs.sortedBy { it.code.reversed() })
    println(xs.groupBy { it.code.first() }.keys)
    println(xs.associateBy { it.code }.size)
    println(xs.reduce { a, b -> Sku(a.code + b.code) })
    println(xs.mapNotNull { if (it.code.length > 1) it else null })
    xs.forEach { println(it.code) }
    println(Sku("v5").let { it })
    println(Sku("v6").let { it.code })
    println(runCatching { Sku("r") }.getOrElse { Sku("s") })
    println(Sku("t").takeIf { true })
    println(Sku("w").run { this })
    println(xs.ifEmpty { listOf(Sku("e")) }.size)
    println(xs.onEach { it.code }.size)
}
