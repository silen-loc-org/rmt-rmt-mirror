typealias Tag = String

class Bag(val items: List<String>) {
    fun sizes(): List<Int> = items.map { it.length }
}

interface Helper {
    fun count(x: String): Int = listOf(x, x).map { it.length }.size
}

fun main() {
    val bag = Bag(listOf("a", "bc"))
    println(bag.sizes().size)
}
