data class Item(val group: String, val name: String)

fun main() {
    val items = listOf(Item("b", "zed"), Item("a", "mid"), Item("b", "amy"))
    val byGroup = items.groupBy { it.group }.mapValues { (_, v) -> v.sortedBy { it.name }.map { it.name } }
    println(byGroup)
}
