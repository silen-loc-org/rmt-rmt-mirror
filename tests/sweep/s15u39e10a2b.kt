// Library shapes over value classes of the module (row 15u39e10a2b): Pair and Map.Entry of value classes mapped,
// sortedBy over a MutableSet, sortedByDescending, mapValues, maxBy, count and sumOf over value classes.
@JvmInline
value class UserId(val raw: Long)

@JvmInline
value class Cents(val raw: Long)

@JvmInline
value class Rank(val level: Int)

fun main() {
    val counts = HashMap<UserId, Int>()
    counts[UserId(3L)] = 2
    counts[UserId(1L)] = 5
    println(counts.keys.sortedBy { it.raw }.map { it.raw })
    val pairs = counts.entries.map { Pair(it.key, it.value) }
    println(pairs.map { it.first.raw * 10 })
    println(pairs.map { it.second + 1 })

    val fees = mapOf(Pair(UserId(7L), Cents(250L)), Pair(UserId(8L), Cents(-40L)))
    val lines = fees.entries.map { Pair(it.key, it.value) }
    println(lines.map { it.second.raw })
    println(lines.sortedByDescending { it.first.raw }.map { it.first })

    val ranks = listOf(Rank(4), Rank(9), Rank(2))
    println(ranks.maxBy { it.level })
    println(ranks.count { it.level > 2 })
    println(ranks.sumOf { it.level })
    println(ranks.sumOf { it.level.toLong() * 1000L })

    val byBand = ranks.groupBy { it.level % 2 == 0 }.mapValues { it.value.map { r -> r.level } }
    println(byBand)
    val costs = listOf(Cents(5L), Cents(12L))
    println(costs.sumOf { it.raw })
    println(costs.sortedByDescending { it.raw }.map { it.raw })
}
