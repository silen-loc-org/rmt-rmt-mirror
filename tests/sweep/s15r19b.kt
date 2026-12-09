fun group(pairs: List<Pair<String, String>>): Map<String, List<String>> =
    pairs.groupBy(Pair<String, String>::first, Pair<String, String>::second)

fun firsts(pairs: List<Pair<String, String>>): List<String> =
    pairs.map(Pair<String, String>::first)

fun main() {
    val data = listOf(Pair("a", "b"), Pair("a", "c"), Pair("d", "e"))
    println(group(data))
    println(firsts(data))
    println(data.associateBy(Pair<String, String>::second))
}
