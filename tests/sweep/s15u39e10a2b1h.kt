// Row 15u39e10a2b1h: groupingBy over a CharSequence ("mississippi".groupingBy { it }) and a value class over
// a reference (Word), without the nullable lines (row 15u39e10a2b1k). Copy of sweep d17 minus its Word? lines.
// groupingBy with eachCount, fold and aggregate over value classes and generic keys.
@JvmInline
value class Word(val text: String)

@JvmInline
value class Bucket(val id: Int)

fun <K> tally(items: Iterable<K>): Map<K, Int> = items.groupingBy { it }.eachCount()

fun <T, K> countBy(items: List<T>, key: (T) -> K): Map<K, Int> = items.groupingBy(key).eachCount()

fun <T> topCount(counts: Map<T, Int>): Pair<T, Int>? = counts.entries.maxByOrNull { it.value }?.let { Pair(it.key, it.value) }

fun main() {
    val text = "the quick the lazy dog the end dog"
    val words = text.split(' ').map { Word(it) }
    val counts = tally(words)
    println(counts.values.sum())
    println(counts.entries.sortedBy { it.key.text }.map { "${it.key.text}=${it.value}" })
    println(topCount(counts)?.first)
    println(topCount(counts))
    println(topCount(emptyMap<Word, Int>()))

    val raw = tally(text.split(' '))
    println(raw.toList().sortedByDescending { it.second }.take(2))
    val lengths = countBy(text.split(' ')) { it.length }
    println(lengths)
    val buckets = listOf(Bucket(1), Bucket(2), Bucket(1), Bucket(3), Bucket(1))
    println(tally(buckets))
    println(tally(buckets).getValue(Bucket(1)))
    println(countBy(buckets) { it.id % 2 == 0 })

    val grouping = text.split(' ').groupingBy { it.first() }
    val firstLetters = grouping.eachCount()
    println(firstLetters.toSortedMap())
    val totalLen = grouping.fold(0) { acc, w -> acc + w.length }
    println(totalLen.toSortedMap())
    val reduced = text.split(' ').groupingBy { it.length }.reduce { _, acc, next -> acc + next.take(1) }
    println(reduced.toSortedMap())
    val aggregated = text.split(' ').groupingBy { it.length % 3 }.aggregate { key, acc: String?, el, first ->
        if (first) "$key:$el" else "$acc,$el"
    }
    println(aggregated.toSortedMap())

    val charCounts = "mississippi".groupingBy { it }.eachCount()
    println(charCounts.toList().sortedBy { it.first })
    println(charCounts.filterValues { it > 1 }.keys.sorted())
    val boolCounts = listOf(true, false, true).groupingBy { it }.eachCount()
    println(boolCounts)
    val longCounts = listOf(1L, 1L, 2L).groupingBy { it }.eachCount()
    println(longCounts.toSortedMap())
    val pairCounts = listOf(Word("x") to 1, Word("x") to 1, Word("y") to 2).groupingBy { it }.eachCount()
    println(pairCounts.values.toList())
    println(pairCounts.keys.map { it.first.text })
    println(tally(listOf(1.5, 1.5, 2.0)))
    println(tally(listOf('k', 'k')))
}
