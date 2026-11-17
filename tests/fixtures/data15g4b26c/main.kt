data class Bag(val items: List<String>, val tags: Set<Int>?, val name: CharSequence, val any: Any)

fun main(args: Array<String>) {
    println(Bag(listOf("a"), null, "x", 1).hashCode())
}
