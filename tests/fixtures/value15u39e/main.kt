@JvmInline
value class Cents(val raw: Long) {
    operator fun plus(o: Cents): Cents = Cents(raw + o.raw)
    fun isNegative(): Boolean = raw < 0
}

fun main() {
    val a = Cents(250L)
    val b = a + Cents(-5L)
    println(b.raw)
    println(b.isNegative())
    val boxed: Any = b
    println(boxed)
    println(boxed.hashCode())
    println(boxed == Cents(245L))
    println(b.toString())
}
