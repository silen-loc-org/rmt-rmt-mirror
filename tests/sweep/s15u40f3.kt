@JvmInline
value class Port(val n: Int)

@JvmInline
value class Qty(val n: Long)

@JvmInline
value class Name(val s: String)

fun findPort(xs: List<Int>): Port? = if (xs.isEmpty()) null else Port(xs[0])

fun retPort(m: Port?): Port = m ?: Port(-1)

fun retNullable(m: Port?): Port? = m ?: Port(-2)

fun exprBody(m: Port?) = m ?: Port(7)

fun qtyOf(q: Qty?): Qty = q ?: Qty(5L)

fun nameOf(s: Name?): Name = s ?: Name("dflt")

fun showParam(m: Port?) {
    println(m)
}

fun main() {
    val maybe: Port? = findPort(emptyList())
    val a: Port = maybe ?: Port(-1)
    val b: Port? = maybe ?: Port(-1)
    println(a)
    println(b)
    println(maybe ?: Port(-1))
    println(retPort(maybe))
    println(retNullable(maybe))
    println(exprBody(maybe))
    println((maybe ?: Port(-1)).n)
    val q: Qty? = null
    println(qtyOf(q))
    val nm: Name? = null
    println(nameOf(nm))
    println(nm ?: Name("x"))
    showParam(maybe)
    showParam(findPort(listOf(3)))
    val some: Port? = findPort(listOf(9))
    println(some)
    println(some ?: Port(0))
    println(findPort(listOf(4)) ?: Port(0))
}
