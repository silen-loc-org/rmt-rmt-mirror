// Value classes of the module over a primitive underlying (`Qty(val units: Int)`, `Cents(val raw: Long)`) given to
// the library inline functions `fold`, `reduce`, `mapNotNull` and `takeIf` over a `List` (row 15u39e10a2).
// Derived from kotlinc output.
@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Cents(val raw: Long)

fun main() {
    val qs = listOf(Qty(1), Qty(2), Qty(3))
    println(qs.fold(Qty(0)) { acc, q -> Qty(acc.units + q.units) })
    println(qs.fold(0) { acc, q -> acc + q.units })
    println(qs.reduce { acc, q -> Qty(acc.units + q.units) })
    println(qs.mapNotNull { if (it.units > 1) it else null })
    println(qs.takeIf { it.size > 2 })
    val cs = listOf(Cents(1L), Cents(2L))
    println(cs.fold(Cents(0L)) { acc, c -> Cents(acc.raw + c.raw) })
    println(cs.fold(0L) { acc, c -> acc + c.raw })
    println(cs.reduce { acc, c -> Cents(acc.raw + c.raw) })
    println(cs.mapNotNull { if (it.raw > 1L) it else null })
    println(cs.takeIf { it.size > 1 })
}
