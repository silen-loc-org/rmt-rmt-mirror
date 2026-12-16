// A later inline `map` over the same list: kotlinc keeps the boxes of the generic `maxOf` / `minOf` above it.
data class Customer(val id: Int, val arrival: Int, val service: Int)

fun main() {
    val customers = listOf(
        Customer(1, 0, 5),
        Customer(2, 1, 3),
        Customer(3, 2, 8),
    )
    println(customers.maxOf { it.service } - customers.minOf { it.arrival })
    println(customers.map { it.id })
    println(customers.map { it.id.toLong() })
}
