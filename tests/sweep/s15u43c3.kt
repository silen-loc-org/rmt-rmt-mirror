// Row 15u43c3: inline lambda markers of property initializers (numbered per property) and of calls after a
// lambda in a local's initializer or in a statement (the local's lambda is not counted with the method's markers).
data class P(val name: String, val score: Int?, val rank: Int)

val byScore = compareBy<P> { it.score ?: -1 }
val byRankOr = compareBy<P> { it.rank.toLong() }

fun countBy(items: List<String>, key: (String) -> Int): Map<Int, Int> = items.groupingBy(key).eachCount()

fun takes(f: (String) -> Int): Int = f("x")

fun main() {
    val ps = listOf(P("a", 1, 2), P("b", null, 1))
    println(ps.sortedWith(byScore).map { it.name })
    println(ps.sortedWith(byRankOr).map { it.name })
    val raw = listOf("a", "bb")
    println(raw.sortedByDescending { it.length }.take(2))
    val lengths = countBy(raw) { it.length }
    println(lengths)
    println(takes { it.length })
    println(raw.map { it }.sortedBy { it })
}
