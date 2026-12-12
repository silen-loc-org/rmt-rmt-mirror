// Elvis of a nullable value class of the module with a value class constructor on the right: locals, map gets,
// nullable values from a call, and the results passed on or printed.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Pct(val value: Int)

@JvmInline
value class Stamp(val t: Long)

class Catalog {
    private val discounts: Map<String, Pct> = mapOf("kiwi" to Pct(15))
    private val stamps: Map<String, Stamp> = mapOf("a" to Stamp(3L))
    private val skus: Map<String, Sku> = mapOf("k" to Sku("q"))

    fun disc(k: String): Pct = discounts[k] ?: Pct(5)
    fun stamp(k: String): Stamp = stamps[k] ?: Stamp(7L)
    fun sku(k: String): Sku = skus[k] ?: Sku("none")
    fun discText(k: String): String = "" + (discounts[k] ?: Pct(0)).value
}

fun takeSku(s: Sku): String = s.code

fun show(p: Pct): Int = p.value

fun takeStamp(s: Stamp): Long = s.t

fun maybePct(b: Boolean): Pct? = if (b) Pct(2) else null

fun main() {
    val z = listOf(1, 2).size - 2
    val s: Sku? = if (z == 0) null else Sku("s")
    println(s ?: Sku("x"))
    println(takeSku(s ?: Sku("y")))
    val p: Pct? = if (z == 0) null else Pct(9)
    println(p ?: Pct(3))
    println(show(p ?: Pct(4)))
    val q = p ?: Pct(1)
    println(q.value + 1)
    val st: Stamp? = if (z == 0) null else Stamp(8L)
    println(st ?: Stamp(11L))
    println(takeStamp(st ?: Stamp(12L)))
    println(show(maybePct(false) ?: Pct(6)))
    val c = Catalog()
    println(c.disc("kiwi"))
    println(c.disc("none"))
    println(c.stamp("a"))
    println(c.stamp("b"))
    println(c.sku("k"))
    println(c.sku("z"))
    println(c.discText("kiwi"))
    println(c.discText("zz"))
}
