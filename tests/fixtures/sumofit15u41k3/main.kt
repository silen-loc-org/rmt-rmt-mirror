data class Item(val sku: String, val cents: Long)

class Bundle(val parts: List<Item>) {
    val cents: Long get() = parts.sumOf { it.cents }
}

fun total(parts: List<Item>): Long {
    return parts.sumOf { it.cents }
}

fun totalInt(parts: List<Item>): Int {
    return parts.sumOf { it.cents.toInt() }
}

fun main() {
    val items = listOf(Item("a", 1L), Item("b", 2L))
    println(Bundle(items).cents)
    println(total(items))
    println(totalInt(items))
}
