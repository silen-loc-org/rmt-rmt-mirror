fun group(pairs: List<Pair<String, String>>): Map<String, List<String>> =
    pairs.groupBy(Pair<String, String>::first, Pair<String, String>::second)

fun main() {
    println(group(listOf(Pair("a", "b"))))
}
