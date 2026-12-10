// Money as a value class with checked arithmetic, Int overflow and Long math.
@JvmInline
value class Cents(val raw: Long) {
    operator fun plus(o: Cents): Cents = Cents(raw + o.raw)
    operator fun minus(o: Cents): Cents = Cents(raw - o.raw)
    operator fun times(k: Int): Cents = Cents(raw * k)
    fun isNegative(): Boolean = raw < 0
    override fun toString(): String {
        val sign = if (raw < 0) "-" else ""
        val abs = if (raw < 0) -raw else raw
        return "$sign${abs / 100}.${(abs % 100).toString().padStart(2, '0')}"
    }
}

fun parseCents(text: String): Cents? {
    val parts = text.split('.')
    if (parts.isEmpty() || parts.size > 2) return null
    val whole = parts[0].toLongOrNull() ?: return null
    val frac = if (parts.size == 2) parts[1].padEnd(2, '0').take(2).toLongOrNull() ?: return null else 0L
    return Cents(whole * 100 + if (whole < 0) -frac else frac)
}

class Account(val holder: String, opening: Cents) {
    var balance: Cents = opening
        private set

    init {
        check(!opening.isNegative()) { "opening balance below zero for $holder" }
    }

    fun deposit(amount: Cents) {
        balance += amount
    }

    fun withdraw(amount: Cents): Boolean {
        if (amount > balance) return false
        balance -= amount
        return true
    }
}

operator fun Cents.compareTo(o: Cents): Int = raw.compareTo(o.raw)

fun checksum(values: IntArray): Int {
    var h = 17
    for (v in values) h = h * 31 + v
    return h
}

fun factorial(n: Int): Long = if (n <= 1) 1L else n * factorial(n - 1)

fun main() {
    val inputs = listOf("12.5", "3", "-4.07", "x.1", "1.2.3", "0.5")
    val parsed = inputs.map { parseCents(it) }
    println(parsed)
    val good = parsed.filterNotNull()
    val sum = good.fold(Cents(0)) { acc, c -> acc + c }
    println("sum=$sum")
    println("doubled=${good[0] * 2} minus=${good[1] - good[2]}")

    val acct = Account("ada", Cents(1000))
    acct.deposit(Cents(250))
    println(acct.withdraw(Cents(5000)))
    println(acct.withdraw(Cents(999)))
    println("balance=${acct.balance} negative=${acct.balance.isNegative()}")

    val big = Int.MAX_VALUE
    println(big + 1)
    println(big * 2)
    println(Int.MIN_VALUE - 1)
    println((big.toLong() + 1) shl 4)
    println(factorial(20))
    println(factorial(21))
    println(Long.MAX_VALUE / 3 + Long.MIN_VALUE % 7)
    println(-17 % 5)
    println(-17L / 5L)
    println(0xFF and 0x3C or 0x40)
    println(1L shl 40 ushr 3)
    println(-1 ushr 28)
    println(checksum(intArrayOf(1, 2, 3, 500)))
    println(checksum(IntArray(0)))
    val cents = Cents(-705)
    println(cents)
    println(cents.raw.toString().length)
    println(Cents(99) > Cents(100))
    println(maxOf(Cents(3).raw, Cents(-8).raw))
    println(listOf(Cents(5), Cents(-2), Cents(9)).sortedBy { it.raw })
}
