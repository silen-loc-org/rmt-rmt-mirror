@JvmInline
value class Rank(val level: Int)

fun main() {
    val ranks = listOf(Rank(5), Rank(-1), Rank(0))
    println(ranks.minByOrNull { it.level })
    println(ranks.maxByOrNull { it.level })
}
