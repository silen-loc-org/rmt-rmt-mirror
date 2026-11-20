fun count(vararg items: String): Int = items.size

fun total(list: List<String>): Int = count(*list.map { it + "!" }.toTypedArray())

fun main() {
    println(total(listOf("a", "b")))
}
