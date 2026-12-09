fun span(xs: List<String>): IntRange = xs.indices

fun pairs(words: List<String>): Map<String, Int> = words.zip(words.indices).toMap()

fun main() {
    println(span(listOf("a", "b")))
    println(pairs(listOf("x", "y")))
}
