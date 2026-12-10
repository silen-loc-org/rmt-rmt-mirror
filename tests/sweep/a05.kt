// Collection pipelines: groupBy, associate, fold, zip, windowed, chunked, flatMap, sortedWith, partition.
data class Sale(val region: String, val item: String, val units: Int, val price: Int)

fun main() {
    val sales = listOf(
        Sale("north", "pen", 4, 2),
        Sale("south", "ink", 1, 9),
        Sale("north", "pad", 2, 5),
        Sale("east", "pen", 7, 2),
        Sale("south", "pad", 3, 5),
        Sale("west", "ink", 0, 9),
    )
    val byRegion = sales.groupBy { it.region }
    for ((region, list) in byRegion) println("$region -> ${list.size}")
    val revenue = sales.associate { it.item + "/" + it.region to it.units * it.price }
    println(revenue.entries.sortedBy { it.key }.first())
    println(sales.fold(0) { acc, s -> acc + s.units * s.price })
    println(sales.map { it.units }.zip(sales.map { it.price }) { u, p -> u - p })
    val running = sales.map { it.units }.windowed(3) { w -> w.sum() }
    println(running)
    println(sales.map { it.units }.chunked(4) { it.joinToString("+") })
    println(byRegion.values.flatMap { list -> list.map { it.item } }.distinct())
    val sorted = sales.sortedWith(compareBy<Sale> { it.item }.thenByDescending { it.units })
    println(sorted.map { "${it.item}:${it.units}" })
    val (big, small) = sales.partition { it.units >= 3 }
    println(big.map { it.region })
    println(small.map { it.region })
    val totals = byRegion.mapValues { (_, list) -> list.sumOf { it.units } }
    println(totals)
    val maxSale = sales.maxByOrNull { it.units * it.price }
    println(maxSale?.region ?: "-")
    println(sales.all { it.price > 0 })
    println(sales.any { it.units == 0 })
    println(sales.none { it.region == "mars" })
    val idx = sales.withIndex().filter { it.index % 2 == 0 }.map { it.value.item }
    println(idx)
    println(sales.take(2).map { it.region }.reversed())
    println(sales.drop(4).sumOf { it.units })
}
