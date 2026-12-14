// Comparator selectors: an elvis of a nullable `Int` under a `Comparable` selector result is cast on each branch.
data class Player(val name: String, val score: Int?, val rank: Int)

val byScore: Comparator<Player> = compareBy<Player> { it.score ?: -1 }

fun main() {
    val ps = listOf(Player("a", 3, 1), Player("b", null, 2))
    println(ps.sortedWith(byScore).map { it.name })
}
