// Row 15u49bb: a `maxOf`/`minOf` result is followed by a `map` that boxes an Int. Stable output only.
data class Customer(val id: Int, val arrival: Int, val service: Int)

fun main() {
    val customers = listOf(
        Customer(1, 0, 5),
        Customer(2, 1, 3),
        Customer(3, 2, 8),
    )
    println(customers.maxOf { it.service } - customers.minOf { it.arrival })
    println(customers.partition { it.service > 3 }.first.map { it.id })
}
