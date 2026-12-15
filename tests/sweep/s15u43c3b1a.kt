class Word(val s: String)

fun <T, K> countPairs(items: List<Pair<T, K>>): Map<T, Int> = items.groupingBy { it.first }.eachCount()

fun <T> nullablePairs(items: List<Pair<T, String?>>): Map<T, Int> = items.groupingBy { it.first }.eachCount()

fun main() {
    println(listOf(1 to "a", 2 to "b", 1 to "c").groupingBy { it.first }.eachCount())
    println(listOf(Word("a") to 1, Word("bb") to 2).groupingBy { it.first.s.length }.eachCount())
    println(listOf(listOf(1), listOf(1, 2, 3), listOf(2)).sortedBy { it.size })
    println(listOf(mapOf(1 to 2), mapOf(3 to 4, 5 to 6)).groupingBy { it.size }.eachCount())
    println(listOf(listOf(1 to listOf("a")), listOf(2 to listOf("b", "c"))).groupingBy { it.size }.eachCount())
    println(listOf<Pair<Int, String?>>(1 to null, 1 to "x", 2 to null).groupingBy { it.first }.eachCount())
    println(countPairs(listOf("a" to 1, "b" to 2, "a" to 3)))
    println(nullablePairs(listOf("a" to "x", "b" to null, "a" to null)))
}
