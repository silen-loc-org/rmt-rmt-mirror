@JvmInline
value class Word(val text: String)

@JvmInline
value class Bucket(val id: Int)

fun main() {
    val words = listOf(Word("a"), Word("b"), Word("a"))
    println(words.groupingBy { it }.eachCount())
    val buckets = listOf(Bucket(1), Bucket(2), Bucket(1))
    println(buckets.groupingBy { it.id % 2 }.eachCount())
    println(buckets.groupingBy { it }.eachCount())
}
