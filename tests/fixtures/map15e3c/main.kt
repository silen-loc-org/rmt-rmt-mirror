fun lengths(items: List<String>): List<Int> = items.map { it.length }

fun main() {
    println(lengths(emptyList<String>()))
}
