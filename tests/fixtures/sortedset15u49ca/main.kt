fun groupSkills(entries: List<Pair<String, String>>): Map<String, Set<String>> {
    val out = sortedMapOf<String, MutableSet<String>>()
    for ((person, skill) in entries) out.getOrPut(person) { sortedSetOf() }.add(skill)
    return out
}

fun main() {
    println(groupSkills(listOf("ann" to "kotlin", "bob" to "rust", "ann" to "java")))
}
