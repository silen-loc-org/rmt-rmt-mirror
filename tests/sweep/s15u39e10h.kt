// Value classes of the module read back from generic code (a generic call, a list element, a map value,
// a pair component) and passed to and returned from function values.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Id(val v: Long)

fun <T> id(t: T): T = t

fun main() {
    val f: (Sku) -> String = { it.code + "!" }
    println(f(Sku("a")))
    val g: (Sku) -> Sku = { it }
    println(g(Sku("b")))
    println(id(Sku("q")).code)
    println(id(Qty(3)).units)
    println(id(Id(4L)).v)
    val q = id(Sku("w"))
    println(q)
    val m = mapOf(1 to Sku("m"))
    println(m[1])
    println(m.getValue(1).code)
    val xs = listOf(Sku("a"), Sku("b"))
    println(xs[1].code)
    val ys = listOf(Qty(1), Qty(2))
    println(ys[1].units + 1)
    val pr = Pair(Sku("p"), 1)
    println(pr.first.code)
    val n: Sku? = Sku("n")
    println(n?.code)
}
