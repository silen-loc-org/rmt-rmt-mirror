data class Item(val name: String, val cents: Int)

fun main() {
    val items = listOf(Item("a", 150), Item("b", 25), Item("c", 900))
    val total = items.filter { it.cents > 100 }.sumOf { it.cents }
    println("total=$total")
    val names = items.map { it.name.uppercase() }.count { it != "B" }
    println("names=$names")
    println(items.map { it.cents * 2 }.sumOf { it })
    println(items.filter { it.cents < 1000 }.first().name)
    println(items.map { it.cents }.filter { it > 30 }.sumOf { it * 3 })
}
