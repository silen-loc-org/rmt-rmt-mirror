fun byFirst(pairs: List<Pair<String, Int>>): Map<String, List<Int>> =
    pairs.groupBy(Pair<String, Int>::first, Pair<String, Int>::second)

fun byNumber(pairs: List<Pair<Int, String>>): Map<Int, List<String>> =
    pairs.groupBy(Pair<Int, String>::first, Pair<Int, String>::second)

fun main() {
    println(byFirst(listOf(Pair("a", 1), Pair("b", 2), Pair("a", 3))))
    println(byNumber(listOf(Pair(1, "x"), Pair(2, "y"), Pair(1, "z"))))
}
