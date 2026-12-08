fun List<Pair<String, String?>>.same() =
    groupBy { (name, _) -> name }
        .filter { (_, values) -> values.size > 1 }
        .values
        .toList()

fun main() {
    println(listOf("a" to "1", "a" to "2", "b" to null).same())
}
