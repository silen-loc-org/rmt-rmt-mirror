// Value classes of the module over a primitive underlying (`Qty(val units: Int)`, `Cents(val raw: Long)`) given to
// library inline functions over a `List`: the element is read with `checkcast Qty; unbox-impl()I`, and the result
// that leaves as an `Object` is boxed with `box-impl` (row 15u39e10a). Derived from kotlinc output (grid
// `target/e10a/grid`). `fold`, `reduce`, `mapNotNull` and `takeIf` over these are not in this fixture (row 15u39e10a).
@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Cents(val raw: Long)

fun main() {
    val qs = listOf(Qty(1), Qty(2), Qty(3))
    println(qs.map { it })
    println(qs.filter { it.toString().length > 6 })
    qs.forEach { println(it.toString()) }
    println(qs.groupBy { it.toString().length }.size)
    println(qs.sortedBy { it.toString() })
    println(qs.associateBy { it.toString() }.size)
    println(qs.onEach { it.toString() }.size)
    println(qs.ifEmpty { listOf(Qty(9)) }.size)
    val cs = listOf(Cents(1L), Cents(2L), Cents(3L))
    println(cs.map { it })
    println(cs.filter { it.toString().length > 6 })
    cs.forEach { println(it.toString()) }
    println(cs.sortedBy { it.toString() })
    println(cs.associateBy { it.toString() }.size)
    println(cs.onEach { it.toString() }.size)
    println(cs.ifEmpty { listOf(Cents(9L)) }.size)
    println(cs.groupBy { it.toString().length }.size)
}
