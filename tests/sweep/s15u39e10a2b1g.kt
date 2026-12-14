// Row 15u39e10a2b1: `groupingBy { }.eachCount()` over a value class element and a value class key (the anonymous
// `$groupingBy$1` implements `Grouping<Word, Word>`, `keyOf` takes and returns the value class), and a generic
// `groupingBy` inside a generic function.
@JvmInline
value class Word(val text: String)

@JvmInline
value class Bucket(val id: Int)

fun <K> tally(items: Iterable<K>): Map<K, Int> = items.groupingBy { it }.eachCount()

fun main() {
    val words = listOf(Word("a"), Word("b"), Word("a"))
    println(words.groupingBy { it }.eachCount())
    val buckets = listOf(Bucket(1), Bucket(2), Bucket(1))
    println(buckets.groupingBy { it.id % 2 }.eachCount())
    println(buckets.groupingBy { it }.eachCount())
    println(tally(listOf("x", "y", "x")))
    println(tally(listOf(Word("q"), Word("q"))))
}
