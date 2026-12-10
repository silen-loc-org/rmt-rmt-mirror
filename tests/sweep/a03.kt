// Top-level properties, const vals, companion factories, and extension functions and properties.
const val GREETING = "hi"
const val LIMIT = 40
var calls = 0
val squares: List<Int> = (1..5).map { it * it }

class Money private constructor(val cents: Long) {
    operator fun plus(other: Money): Money = Money(cents + other.cents)

    fun times(k: Int): Money = Money(cents * k)

    override fun toString(): String = "$${cents / 100}.${(cents % 100).toString().padStart(2, '0')}"

    companion object {
        const val CURRENCY = "EUR"
        val ZERO = Money(0)

        fun of(units: Long, cents: Long = 0): Money {
            calls++
            return Money(units * 100 + cents)
        }

        fun parse(text: String): Money? {
            val parts = text.split('.')
            if (parts.size != 2) return null
            val u = parts[0].toLongOrNull() ?: return null
            val c = parts[1].toLongOrNull() ?: return null
            return of(u, c)
        }
    }
}

val Money.isZero: Boolean get() = cents == 0L
val String.shout: String get() = uppercase() + "!"
fun String.repeatTwice(): String = this + this
fun List<Int>.average2(): Double = if (isEmpty()) 0.0 else sum().toDouble() / size
fun Int.clampTo(lo: Int, hi: Int): Int = if (this < lo) lo else if (this > hi) hi else this

fun main() {
    println(GREETING.shout)
    println(GREETING.repeatTwice())
    println(squares.average2())
    println(emptyList<Int>().average2())
    println(LIMIT.clampTo(0, 30))
    println((-7).clampTo(0, 30))
    val a = Money.of(3, 50)
    val b = Money.parse("1.25")
    println(a)
    println(b)
    println(b?.let { a + it })
    println(Money.ZERO.isZero)
    println(a.isZero)
    println(a.times(3))
    println(Money.CURRENCY)
    println("calls=$calls")
    println(Money.parse("x.5"))
    println(Money.parse("7"))
    println("calls=$calls")
    val labels = squares.filter { it % 2 == 1 }.map { "odd$it" }
    println(labels)
    println(squares.sum().clampTo(0, LIMIT))
}
