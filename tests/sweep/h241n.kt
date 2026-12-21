data class Money(val cents: Long, val currency: String = "EUR") : Comparable<Money> {
    operator fun plus(other: Money): Money {
        require(currency == other.currency) { "currency mismatch" }
        return Money(cents + other.cents, currency)
    }

    operator fun minus(other: Money): Money = Money(cents - other.cents, currency)

    operator fun times(factor: Int): Money = Money(cents * factor, currency)

    operator fun unaryMinus(): Money = Money(-cents, currency)

    override operator fun compareTo(other: Money): Int = cents.compareTo(other.cents)

    override fun toString(): String = "%d.%02d %s".format(cents / 100, cents % 100, currency)
}

class Vec(val x: Int, val y: Int) {
    operator fun plus(o: Vec) = Vec(x + o.x, y + o.y)
    operator fun get(axis: Int): Int = if (axis == 0) x else y
    operator fun invoke(scale: Int): Vec = Vec(x * scale, y * scale)
    operator fun contains(v: Int): Boolean = v == x || v == y
    override fun toString(): String = "($x, $y)"
}

class Counter {
    var value = 0
        private set

    operator fun inc(): Counter {
        value++
        return this
    }

    operator fun plusAssign(by: Int) {
        value += by
    }
}

class Ledger {
    private val entries = mutableMapOf<String, Money>()

    operator fun get(account: String): Money = entries[account] ?: Money(0)

    operator fun set(account: String, amount: Money) {
        entries[account] = amount
    }
}

fun main() {
    val a = Money(1250)
    val b = Money(399)
    println(a + b)
    println(a - b)
    println(b * 3)
    println(-a)
    println(a > b)
    println(listOf(a, b, Money(5)).sorted())
    println(maxOf(a, b))

    val v = Vec(2, 3) + Vec(1, 1)
    println(v)
    println(v[0] + v[1])
    println(v(10))
    println(3 in v)
    println(7 in v)

    var c = Counter()
    c = c.inc()
    c.plusAssign(5)
    println(c.value)
    c++
    println(c.value)

    val ledger = Ledger()
    ledger["rent"] = Money(90000)
    ledger["food"] = ledger["food"] + Money(4550)
    println(ledger["rent"])
    println(ledger["food"])
    println(ledger["travel"])
    try {
        a + Money(1, "USD")
    } catch (e: IllegalArgumentException) {
        println("error: ${e.message}")
    }
}
