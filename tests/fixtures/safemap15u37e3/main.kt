fun pick(s: String?): List<String> = s?.map { it.toString() } ?: listOf("a")

fun neigh(adj: Map<Int, List<Int>>, n: Int): List<Int> = adj[n]?.map { it } ?: emptyList()

fun pairs(s: String?): Map<String, Int> = s?.associate { it.toString() to 1 } ?: emptyMap<String, Int>()

fun main() {
    println(pick("xy"))
    println(pick(null))
    println(neigh(mapOf(1 to listOf(2, 3)), 1))
    println(neigh(mapOf(1 to listOf(2, 3)), 9))
    println(pairs("ab"))
    println(pairs(null))
}
