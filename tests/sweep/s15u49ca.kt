// Empty vararg calls as the values of inline lambdas: getOrPut and run with sortedSetOf() as the result.
fun group(entries: List<Pair<String, String>>): Map<String, Set<String>> {
    val out = sortedMapOf<String, MutableSet<String>>()
    for ((person, skill) in entries) out.getOrPut(person) { sortedSetOf() }.add(skill)
    return out
}

fun main() {
    println(group(listOf("x" to "1", "y" to "2", "x" to "0")))
    val h = HashMap<Int, Set<String>>()
    h.getOrPut(1) { sortedSetOf() }
    println(h)
    println(run { sortedSetOf<Int>() }.size)
    val lists = mutableMapOf<String, MutableList<Int>>()
    lists.getOrPut("k") { mutableListOf() }.add(7)
    println(lists)
}
