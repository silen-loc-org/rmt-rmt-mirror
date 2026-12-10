// Word frequency with maps: getOrDefault, merge, toSortedMap, mapValues, filterKeys, getOrPut.
val STOP = setOf("the", "a", "of", "and", "to")

fun normalize(raw: String): List<String> =
    raw.lowercase()
        .split(Regex("[^a-z]+"))
        .filter { it.isNotEmpty() && it !in STOP }

fun countWords(words: List<String>): MutableMap<String, Int> {
    val counts = HashMap<String, Int>()
    for (w in words) {
        counts.merge(w, 1, Int::plus)
    }
    return counts
}

fun byLength(words: Iterable<String>): Map<Int, List<String>> {
    val groups = HashMap<Int, MutableList<String>>()
    for (w in words) {
        groups.getOrPut(w.length) { mutableListOf() }.add(w)
    }
    return groups.toSortedMap()
}

fun main() {
    val corpus = listOf(
        "The quick brown fox jumps over the lazy dog.",
        "A dog and a fox of the forest, the fox runs to the river.",
        "Quick, quick: the river is cold and the dog is lazy!"
    )
    val words = corpus.flatMap { normalize(it) }
    println("words=${words.size}")
    val counts = countWords(words)
    println("distinct=${counts.size}")
    println("fox=${counts.getOrDefault("fox", 0)} cat=${counts.getOrDefault("cat", 0)}")

    val sorted = counts.toSortedMap()
    println(sorted.firstKey() + " .. " + sorted.lastKey())

    val frequent = counts.filterValues { it >= 2 }
    println("frequent=${frequent.toSortedMap()}")

    val doubled = counts.mapValues { (_, v) -> v * 2 }
    println("doubled fox=${doubled["fox"]} quick=${doubled["quick"]}")

    val shortOnly = counts.filterKeys { it.length <= 3 }.toSortedMap()
    println("short=$shortOnly")

    val groups = byLength(counts.keys)
    for ((len, list) in groups) {
        println("$len -> ${list.sorted()}")
    }

    val top = counts.entries
        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .take(3)
        .map { "${it.key}:${it.value}" }
    println("top=$top")

    val total = counts.values.sum()
    println("total=$total equals words=${total == words.size}")

    val initials = counts.keys.groupingBy { it.first() }.eachCount().toSortedMap()
    println(initials.entries.take(4).joinToString { "${it.key}=${it.value}" })

    val missing = listOf("lazy", "zebra", "river").filter { counts[it] == null }
    println("missing=$missing")

    counts.remove("the")
    println("after remove: ${counts.containsKey("the")} size=${counts.size}")
    counts.compute("fox") { _, old -> (old ?: 0) + 10 }
    counts.computeIfAbsent("zebra") { it.length }
    println("fox=${counts["fox"]} zebra=${counts["zebra"]}")
    val inverted = counts.entries.groupBy({ it.value }, { it.key })
    println(inverted.keys.sorted())
}
