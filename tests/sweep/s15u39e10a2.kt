// Value classes of the module over a primitive underlying (`Qty(val units: Int)`, `Cents(val raw: Long)`) given to
// library inline functions over a `List` (row 15u39e10a): the lowered shapes, run.
@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Cents(val raw: Long)

fun main() {
    val qs = listOf(Qty(4), Qty(7), Qty(9))
    println(qs.map { it.units * 2 })
    println(qs.map { it })
    println(qs.filter { it.units > 5 })
    println(qs.sortedBy { -it.units })
    println(qs.groupBy { it.units % 2 }.keys)
    println(qs.associateBy { it.units }.size)
    println(qs.ifEmpty { listOf(Qty(0)) }.size)
    qs.forEach { println(it.units) }
    println(qs.onEach { it.units }.size)
    val cs = listOf(Cents(10L), Cents(25L))
    println(cs.map { it.raw + 1 })
    println(cs.sortedBy { -it.raw })
    println(cs.filter { it.raw > 15L })
    cs.forEach { println(it.raw) }
}
