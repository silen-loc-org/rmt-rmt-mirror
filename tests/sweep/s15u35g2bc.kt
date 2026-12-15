// sortedBy inside inlined lambdas (mapValues, map) and a compareBy copy: copies named after the enclosing lambda.
data class Item(val group: String, val name: String, val weight: Int)

fun main() {
    val items = listOf(Item("b", "zed", 3), Item("a", "mid", 1), Item("b", "amy", 2), Item("a", "bo", 5))
    val byGroup = items.groupBy { it.group }.mapValues { (_, v) -> v.sortedBy { it.name }.map { it.name } }
    println(byGroup)
    val weights = items.groupBy { it.group }.mapValues { (_, v) -> v.sortedBy { it.weight }.map { it.weight } }
    println(weights)
    val nested = items.map { outer -> items.filter { it.group == outer.group }.sortedBy { it.weight }.size }
    println(nested)
    println(items.sortedWith(compareBy<Item>({ it.group }, { -it.weight })).map { it.name })
}
