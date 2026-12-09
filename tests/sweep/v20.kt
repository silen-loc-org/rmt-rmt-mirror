data class Item(val name: String, val price: Double, val qty: Int)
fun main() { val items = listOf(Item("a", 1.5, 2), Item("b", 2.0, 3)); println(items.sumOf { it.price * it.qty }); println(items.maxBy { it.qty }.name) }
