fun allLong(items: List<String>): Boolean = items.all { it.length > 2 }

fun main() {
    println(allLong(emptyList<String>()))
}
