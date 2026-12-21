enum class Coin(val cents: Int, val label: String) {
    PENNY(1, "1c"),
    NICKEL(5, "5c"),
    DIME(10, "10c"),
    QUARTER(25, "25c"),
    DOLLAR(100, "$1");

    fun isSmall(): Boolean = cents < 10

    fun next(): Coin? = when (this) {
        PENNY -> NICKEL
        NICKEL -> DIME
        DIME -> QUARTER
        QUARTER -> DOLLAR
        DOLLAR -> null
    }

    companion object {
        fun byCents(c: Int): Coin? = values().firstOrNull { it.cents == c }

        fun largestFitting(amount: Int): Coin? =
            values().filter { it.cents <= amount }.maxByOrNull { it.cents }
    }
}

enum class Level { LOW, MEDIUM, HIGH }

class Change(private val amount: Int) {
    fun coins(): List<Coin> {
        val result = mutableListOf<Coin>()
        var rest = amount
        while (rest > 0) {
            val coin = Coin.largestFitting(rest) ?: break
            result.add(coin)
            rest -= coin.cents
        }
        return result
    }

    fun summary(): String {
        val counts = linkedMapOf<Coin, Int>()
        for (c in coins()) {
            counts[c] = (counts[c] ?: 0) + 1
        }
        return counts.entries.joinToString(", ") { (coin, n) -> "${n}x${coin.label}" }
    }
}

fun priority(level: Level): Int = when (level) {
    Level.LOW -> 1
    Level.MEDIUM -> 5
    Level.HIGH -> 10
}

fun main() {
    for (c in Coin.values()) {
        println("${c.name} ${c.cents} small=${c.isSmall()} next=${c.next()?.name ?: "none"}")
    }
    println(Coin.byCents(25))
    println(Coin.byCents(3))
    println(Coin.valueOf("DIME").ordinal)
    println(Change(68).summary())
    println(Change(123).coins().map { it.cents })
    println(Change(0).coins().isEmpty())
    val levels = Level.values().map { priority(it) }
    println(levels)
    println(Level.HIGH.compareTo(Level.LOW))
    println(Level.valueOf("MEDIUM").name.lowercase())
    val sum = Coin.values().sumOf { it.cents }
    println("sum=$sum max=${Coin.values().maxByOrNull { it.cents }}")
    val map = EnumMap2.build()
    println(map)
}

object EnumMap2 {
    fun build(): Map<Level, Int> {
        val m = LinkedHashMap<Level, Int>()
        for (l in Level.values()) m[l] = priority(l) * 2
        return m
    }
}
