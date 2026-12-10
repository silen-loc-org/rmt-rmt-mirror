// A value class over a Long: its member, its operator, boxing into Any, equality with a fresh value and toString.
@JvmInline
value class Cents(val raw: Long) {
    operator fun plus(o: Cents): Cents = Cents(raw + o.raw)
    fun isNegative(): Boolean = raw < 0
}

fun show(c: Cents) {
    println("show ${c.raw} ${c.isNegative()}")
}

fun main() {
    val a = Cents(250L)
    val b = a + Cents(-5L)
    println(b.raw)
    println(b.isNegative())
    val boxed: Any = b
    println(boxed)
    println(boxed.hashCode() == b.hashCode())
    println(boxed == Cents(245L))
    println(boxed == Cents(1L))
    println(b.toString())
    show(b + a)
    println(listOf(b, a).map { it.raw })
}
