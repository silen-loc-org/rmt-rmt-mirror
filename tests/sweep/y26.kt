// Enum with a constructor and a when over it, plus enum entries with bodies used as map keys.
enum class Suit(val symbol: Char, val red: Boolean) {
    HEARTS('h', true),
    SPADES('s', false),
    DIAMONDS('d', true) {
        override fun label() = "diamond!"
    },
    CLUBS('c', false);

    open fun label(): String = name.lowercase().replaceFirstChar { it.uppercase() }
}

fun color(s: Suit): String = when (s) {
    Suit.HEARTS, Suit.DIAMONDS -> "red"
    Suit.SPADES, Suit.CLUBS -> "black"
}

fun parseSuit(c: Char): Suit? = Suit.entries.find { it.symbol == c }

fun main() {
    for (s in Suit.values()) {
        println("${s.label()} ${s.symbol} ${color(s)} ${s.red}")
    }
    println(parseSuit('d'))
    println(parseSuit('x'))
    val counts = mutableMapOf<Suit, Int>()
    for (c in "hhsdcdd") {
        val s = parseSuit(c) ?: continue
        counts[s] = counts.getOrDefault(s, 0) + 1
    }
    println(counts)
    println(counts.maxByOrNull { it.value }?.key?.label())
    val javaMap = java.util.EnumMap<Suit, String>(Suit::class.java)
    javaMap[Suit.CLUBS] = "clubs"
    javaMap[Suit.HEARTS] = "hearts"
    println(javaMap)
    println(Suit.DIAMONDS.compareTo(Suit.SPADES))
    println(Suit.valueOf("CLUBS").ordinal)
    println(Suit.entries.count { it.red })
    println(Suit.DIAMONDS.javaClass.isEnum)
    println(Suit.HEARTS.name + Suit.CLUBS.symbol)
    println(Suit.entries.joinToString { it.symbol.toString() })
}
