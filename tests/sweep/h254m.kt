fun index(words: List<String>): Map<Char, MutableList<String>> = buildMap<Char, MutableList<String>> {
    for (w in words) {
        if (w.isEmpty()) continue
        getOrPut(w.first()) { mutableListOf() }.add(w)
    }
}

fun pairsList(n: Int): List<Pair<Int, String>> = buildList {
    for (i in 1..n) {
        if (i % 2 == 1) add(i to "odd$i") else add(i to "even$i")
    }
    add(0 to "end")
}

fun render(rows: Map<String, Int>): String = buildString {
    for ((k, v) in rows) {
        append(k.padEnd(5, '-')).append(v.toString().padStart(4)).append('\n')
    }
    rows.entries.filter { (_, v) -> v > 2 }.forEach { (k, v) -> append("big:$k=$v;") }
}

data class Score(val player: String, val points: Int)

fun leaderboard(scores: List<Score>): Map<String, Int> {
    val totals = LinkedHashMap<String, Int>()
    for (s in scores) totals[s.player] = (totals[s.player] ?: 0) + s.points
    return totals.entries
        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .associate { (k, v) -> k to v }
}

fun main() {
    val idx = index(listOf("apple", "avocado", "", "banana", "blueberry", "cherry", "apricot"))
    for ((letter, ws) in idx) println("$letter: ${ws.joinToString()}")
    println(idx.keys.map { it.uppercaseChar() })

    println(pairsList(5))
    val (firstN, firstS) = pairsList(3).first()
    println("$firstN/$firstS")

    val rows = linkedMapOf("ax" to 1, "bee" to 4, "cy" to 3, "dd" to 2)
    print(render(rows))

    val doubled = rows.mapValues { (_, v) -> v * 2 }
    println(doubled)
    val keyed = rows.map { (k, v) -> "$k$v" }
    println(keyed)
    val filtered = rows.filter { (k, v) -> k.length == 2 && v > 1 }
    println(filtered.keys)

    val sumPairs = rows.entries.fold(0) { acc, (k, v) -> acc + k.length * v }
    println(sumPairs)
    val reduced = listOf(1 to "a", 2 to "b", 3 to "c").reduce { acc, (n, s) -> (acc.first + n) to (acc.second + s) }
    println(reduced)

    for ((i, word) in listOf("x", "yy", "zzz").withIndex()) {
        print("$i:${word.length} ")
    }
    println()

    val scores = listOf(
        Score("kim", 30), Score("lee", 45), Score("kim", 20),
        Score("ann", 45), Score("lee", 5),
    )
    val board = leaderboard(scores)
    for ((player, total) in board) println("${player.padEnd(4)}${total.toString().padStart(4)}")

    val nested = mapOf("outer" to mapOf("a" to 1, "b" to 2), "solo" to mapOf("c" to 3))
    var grand = 0
    for ((name, inner) in nested) {
        for ((key, value) in inner) {
            grand += value
            print("$name.$key=$value ")
        }
    }
    println()
    println("grand=$grand")

    val (evens, odds) = (1..9).partition { it % 2 == 0 }
    println("$evens | $odds")
    val zipped = evens.zip(odds) { e, o -> e * o }
    println(zipped)
    val built = buildString {
        zipped.forEachIndexed { i, z ->
            if (i > 0) append(",")
            append(z.toString().padStart(3, '0'))
        }
    }
    println(built)
    println(buildMap { put("k", 1); put("k", 2); putIfAbsent("j", 9) })
}
