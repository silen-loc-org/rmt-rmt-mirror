@JvmInline
value class Sku(val code: String)

@JvmInline
value class Pct(val value: Int)

@JvmInline
value class Stamp(val t: Long)

fun takeSku(s: Sku): String = s.code

fun show(p: Pct): Int = p.value

fun takeStamp(s: Stamp): Long = s.t

fun maybeSku(b: Boolean): Sku? = if (b) Sku("m") else null

fun main() {
    val z = listOf(1, 2).size - 2
    val s: Sku? = if (z == 0) null else Sku("s")
    println(s ?: Sku("x"))
    println((s ?: Sku("x")).code)
    println(takeSku(s ?: Sku("f")))
    val p: Pct? = if (z == 0) null else Pct(9)
    println(p ?: Pct(3))
    println(show(p ?: Pct(4)))
    val q = p ?: Pct(1)
    println(q)
    println(p?.value ?: 7)
    val st: Stamp? = if (z == 0) null else Stamp(8L)
    println(st ?: Stamp(11L))
    println(takeStamp(st ?: Stamp(12L)))
    println(maybeSku(false) ?: Sku("n"))
    println(takeSku(maybeSku(false) ?: Sku("o")))
    val m: Map<String, Pct> = mapOf("k" to Pct(15))
    println(m["k"] ?: Pct(5))
    println(show(m["z"] ?: Pct(6)))
    val ms: Map<String, Sku> = mapOf("k" to Sku("q"))
    println(ms["z"] ?: Sku("f"))
    println(takeSku(ms["z"] ?: Sku("g")))
    val ls: Map<String, Stamp> = mapOf("a" to Stamp(3L))
    println(ls["b"] ?: Stamp(1L))
    println(takeStamp(ls["b"] ?: Stamp(2L)))
}
