// A money type: a data class with operator plus, minus and times, compareTo, a rangeTo that builds a
// range of amounts, contains, a companion with constants, and a formatted total with StringBuilder.
data class Money(val cents: Long, val currency: String = "EUR") : Comparable<Money> {
    init {
        require(currency.length == 3) { "bad currency $currency" }
    }

    operator fun plus(other: Money): Money {
        check(currency == other.currency) { "mixed $currency and ${other.currency}" }
        return Money(cents + other.cents, currency)
    }

    operator fun minus(other: Money): Money = Money(cents - other.cents, currency)

    operator fun times(factor: Int): Money = Money(cents * factor, currency)

    operator fun rangeTo(end: Money): MoneyRange = MoneyRange(this, end)

    override fun compareTo(other: Money): Int = cents.compareTo(other.cents)

    override fun toString(): String {
        val sign = if (cents < 0) "-" else ""
        val abs = if (cents < 0) -cents else cents
        val sb = StringBuilder(sign)
        sb.append(abs / 100).append('.')
        sb.append((abs % 100).toString().padStart(2, '0'))
        return "$sb $currency"
    }

    companion object {
        const val SCALE = 100
        val ZERO = Money(0)

        fun parse(text: String): Money {
            val (whole, frac) = text.split('.').let { it[0] to it.getOrElse(1) { "0" } }
            return Money(whole.toLong() * SCALE + frac.padEnd(2, '0').take(2).toLong())
        }
    }
}

class MoneyRange(val start: Money, val end: Money) : Iterable<Money> {
    operator fun contains(m: Money): Boolean = m >= start && m <= end

    override fun iterator(): Iterator<Money> = object : Iterator<Money> {
        var current = start
        override fun hasNext(): Boolean = current <= end
        override fun next(): Money {
            val out = current
            current = current + Money(50)
            return out
        }
    }
}

fun total(items: List<Money>): Money = items.fold(Money.ZERO) { acc, m -> acc + m }

fun main() {
    val a = Money(1250)
    val b = Money.parse("3.5")
    val c = Money(-75)
    println(a)
    println(b)
    println(c)
    println(a + b)
    println(a - b - c)
    println(b * 3)
    println(a > b)
    println(maxOf(a, b, c))
    println(listOf(a, b, c).sorted())
    val range = Money(100)..Money(260)
    println(range.start)
    println(Money(150) in range)
    println(Money(300) in range)
    println(range.map { it.cents })
    println(total(listOf(a, b, c, Money.ZERO)))
    println(Money.SCALE)
    println(a.copy(cents = 1).cents + a.component1())
    try {
        println(a + Money(1, "USD"))
    } catch (e: IllegalStateException) {
        println(e.message)
    }
    try {
        println(Money(1, "US"))
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(Money.parse("7") == Money(700))
}
