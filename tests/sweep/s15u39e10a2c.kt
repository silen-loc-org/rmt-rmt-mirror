// Row 15u39e10a2: value classes of the module over a primitive underlying given to `fold`, `reduce`, `mapNotNull`
// and `takeIf` over a `List`, with the accumulator and results as the value class and as the primitive.
@JvmInline
value class Qty(val units: Int) {
    operator fun plus(other: Qty): Qty = Qty(units + other.units)
}

@JvmInline
value class Cents(val raw: Long)

fun main() {
    val qs = listOf(Qty(1), Qty(2), Qty(3))
    println(qs.fold(Qty(0)) { acc, q -> acc + q })
    println(qs.fold(0) { acc, q -> acc + q.units })
    println(qs.reduce { acc, q -> acc + q })
    println(qs.mapNotNull { if (it.units > 1) it else null })
    println(qs.takeIf { it.size > 2 }?.size)
    val cs = listOf(Cents(1L), Cents(2L), Cents(40L))
    println(cs.fold(Cents(0L)) { acc, c -> Cents(acc.raw + c.raw) })
    println(cs.fold(0L) { acc, c -> acc + c.raw })
    println(cs.reduce { acc, c -> Cents(acc.raw * 2 + c.raw) })
    println(cs.mapNotNull { if (it.raw > 1L) it else null })
    println(cs.takeIf { it.size > 1 }?.size)
}
