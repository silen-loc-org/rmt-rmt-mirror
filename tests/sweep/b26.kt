// Extensions on Iterable and Map: custom aggregates, a windowed chunker, and a sorted-merge helper.
fun <T> Iterable<T>.second(): T? {
    var seen = 0
    for (x in this) {
        seen++
        if (seen == 2) return x
    }
    return null
}

fun <K, V> Map<K, V>.invert(): Map<V, List<K>> {
    val out = LinkedHashMap<V, MutableList<K>>()
    for ((k, v) in this) out.getOrPut(v) { mutableListOf() }.add(k)
    return out
}

fun <T : Comparable<T>> Iterable<T>.isSorted(): Boolean {
    var prev: T? = null
    for (x in this) {
        if (prev != null && prev > x) return false
        prev = x
    }
    return true
}

fun <T> List<T>.chunkedBy(size: Int, pad: T): List<List<T>> {
    val out = ArrayList<List<T>>()
    for (chunk in this.chunked(size)) {
        out.add(if (chunk.size == size) chunk else chunk + List(size - chunk.size) { pad })
    }
    return out
}

fun mergeSorted(a: List<Int>, b: List<Int>): List<Int> {
    val out = ArrayList<Int>(a.size + b.size)
    var i = 0
    var j = 0
    while (i < a.size && j < b.size) {
        if (a[i] <= b[j]) out.add(a[i++]) else out.add(b[j++])
    }
    while (i < a.size) out.add(a[i++])
    while (j < b.size) out.add(b[j++])
    return out
}

val Iterable<Int>.spread: Int
    get() = (maxOrNull() ?: 0) - (minOrNull() ?: 0)

fun main() {
    val letters = listOf("a", "b", "c")
    println(letters.second())
    println(emptyList<String>().second())
    println(sequenceOf(9).toList().second())

    val grades = mapOf("ann" to "B", "ben" to "A", "cy" to "B", "dee" to "C")
    val inverted = grades.invert()
    println(inverted)
    println(inverted["B"]?.sorted())

    println(listOf(1, 2, 2, 5).isSorted())
    println(listOf("b", "a").isSorted())
    println(emptyList<Int>().isSorted())

    println((1..7).toList().chunkedBy(3, 0))
    println(listOf('x', 'y').chunkedBy(2, '_'))

    println(mergeSorted(listOf(1, 4, 9), listOf(2, 3, 10, 11)))
    println(mergeSorted(emptyList(), listOf(5)))

    println(listOf(4, 11, -2).spread)
    println(emptyList<Int>().spread)

    val ranges = mapOf("low" to 1..3, "high" to 7..9)
    println(ranges.mapValues { (_, r) -> r.sum() }.toSortedMap())
    println(ranges.invert().keys.map { it.first })

    val nested = listOf(listOf(3, 1), listOf(2, 2), listOf(9))
    println(nested.map { it.isSorted() })
    println(nested.sumOf { it.spread })
    println(nested.flatten().sorted().chunkedBy(2, -1))
}
