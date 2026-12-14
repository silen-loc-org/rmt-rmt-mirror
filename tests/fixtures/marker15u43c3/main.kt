data class P(val name: String, val score: Int?, val rank: Int)

val byScore = compareBy<P> { it.score ?: -1 }
val byRankOr = compareBy<P> { it.rank.toLong() }

fun main() {
    val ps = listOf(P("a", 1, 2), P("b", null, 1))
    println(ps.sortedWith(byScore).map { it.name })
    println(ps.sortedWith(byRankOr).map { it.name })
}
