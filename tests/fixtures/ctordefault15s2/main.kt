class Holder(private val names: Set<String> = setOf("a", "b", "c")) {
    fun size(): Int = names.size
}

fun topDefault(names: List<String> = listOf("x", "y")): Int = names.size

fun main() {
    println(Holder().size())
    println(topDefault())
}
