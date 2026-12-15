class Item(val name: String, val rank: Int)

fun <T : Item> loudest(items: Collection<T>): String? =
    items.maxByOrNull { it.name }?.name?.uppercase()

fun <T : Item> first(items: List<T>): Int? =
    items.minByOrNull { it.rank }?.rank

fun main() {
    println(loudest(listOf(Item("zed", 1), Item("amy", 2))))
    println(loudest(emptyList<Item>()))
    println(first(listOf(Item("a", 3), Item("b", 1))))
}
