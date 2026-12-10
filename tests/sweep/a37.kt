// Comparators: compareBy chains, nullsFirst, reversed, compareValuesBy, and sorting a record list with nullable keys.
data class Player(val name: String, val score: Int?, val team: String, val rank: Int)

val byScore: Comparator<Player> = compareBy<Player> { it.score ?: -1 }.reversed()

val byTeamThenName: Comparator<Player> = compareBy<Player> { it.team }.thenBy { it.name }

val byNullableScore: Comparator<Player> = Comparator { a, b -> compareValues(a.score, b.score) }

fun topN(players: List<Player>, n: Int): List<String> =
    players.sortedWith(byScore).take(n).map { it.name }

fun main() {
    val ps = listOf(
        Player("ann", 90, "red", 2),
        Player("bob", null, "blue", 4),
        Player("cy", 75, "red", 3),
        Player("dee", 90, "blue", 1),
        Player("eve", 60, "green", 5),
    )
    println(ps.sortedWith(byTeamThenName).map { it.name })
    println(ps.sortedWith(byScore).map { it.name })
    println(ps.sortedWith(byNullableScore).map { it.name })
    println(ps.sortedWith(compareBy<Player, Int?>(nullsFirst<Int>()) { it.score }).map { it.name })
    println(ps.sortedWith(compareByDescending<Player> { it.rank }).first().name)
    println(topN(ps, 3))
    println(ps.minWithOrNull(byTeamThenName)?.name)
    println(ps.maxWithOrNull(compareBy<Player> { it.rank }.reversed())?.name)
    println(compareValuesBy(ps[0], ps[1]) { it.rank })
    val sortedRanks = ps.sortedBy { it.rank }.map { it.rank }
    println(sortedRanks)
    println(ps.map { it.score }.sortedWith(nullsLast(reverseOrder<Int>())))
    println(listOf("b", "A", "c").sortedWith(String.CASE_INSENSITIVE_ORDER))
    println(listOf("b", "A", "c").sortedWith(compareBy<String> { it.lowercase() }))
    println(listOf(3, 1, 2).sortedWith(reverseOrder<Int>()))
}
