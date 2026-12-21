import java.util.Collections
import java.util.TreeMap

data class Score(val name: String, val points: Int)

fun wordFreq(text: String): TreeMap<String, Int> {
    val freq = TreeMap<String, Int>()
    for (raw in text.split(Regex("[^A-Za-z]+"))) {
        if (raw.isEmpty()) continue
        val w = raw.lowercase()
        freq[w] = (freq[w] ?: 0) + 1
    }
    return freq
}

fun rankScores(scores: MutableList<Score>): List<Score> {
    Collections.sort(scores) { a, b ->
        if (a.points != b.points) b.points - a.points else a.name.compareTo(b.name)
    }
    return scores
}

fun bucketOf(word: String): String = when {
    word.length <= 2 -> "short"
    word.length <= 4 -> "medium"
    else -> "long"
}

fun main() {
    val text = "The quick brown fox. The lazy dog! A fox, a dog, and THE end."
    val freq = wordFreq(text)
    println("distinct: ${freq.size}")
    println("first: ${freq.firstKey()} last: ${freq.lastKey()}")
    println("the=${freq["the"]} fox=${freq["fox"]} cat=${freq["cat"]}")
    println("head: ${freq.headMap("dog")}")
    println("tail: ${freq.tailMap("quick", true).keys}")
    val top = freq.entries
        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .take(3)
    for (e in top) println("${e.key} x${e.value}")

    val buckets = freq.keys.groupBy { bucketOf(it) }
    for ((k, words) in buckets.toSortedMap()) println("$k -> $words")

    val seen = HashSet<Int>()
    for (i in listOf(5, 3, 9, 3, 1, 5)) seen.add(i)
    println("set size ${seen.size} contains 9: ${9 in seen}")
    println("set: $seen")

    val scores = mutableListOf(
        Score("ana", 40),
        Score("bo", 55),
        Score("cy", 40),
        Score("dee", 61)
    )
    val ranked = rankScores(scores)
    println(ranked.joinToString { "${it.name}:${it.points}" })
    println("min=${Collections.min(scores, compareBy { it.points }).name} max=${Collections.max(scores, compareBy { it.points }).name}")
    println("frequency of 40: ${Collections.frequency(scores.map { it.points }, 40)}")
    Collections.reverse(scores)
    println(scores.map { it.name })
}
