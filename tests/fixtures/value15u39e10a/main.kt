// A value class of the module over a reference underlying (`String`) given to a library inline function over a
// `List<Sku>`: the lambda's element is read with `checkcast Sku; unbox-impl`, and the lambda's result that leaves as
// an `Object` is boxed with `box-impl` (row 15u39e10a). Derived from kotlinc output (grid `target/e10a/grid`).
@JvmInline
value class Sku(val code: String)

fun main() {
    val xs = listOf(Sku("v1"), Sku("v2"), Sku("v3"))
    println(xs.map { it })
    println(xs.filter { it.toString().length > 2 })
    xs.forEach { println(it.toString()) }
    println(xs.groupBy { it.toString().length }.size)
    println(xs.sortedBy { it.toString() })
    println(xs.associateBy { it.toString() }.size)
    println(xs.onEach { it.toString() }.size)
    println(xs.ifEmpty { listOf(Sku("v9")) }.size)
    println(xs.reduce { a, b -> b })
}
