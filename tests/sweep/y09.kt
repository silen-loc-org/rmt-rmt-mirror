// Collection pipelines: map, filter, groupBy, associate, fold, zip, windowed, chunked.
data class Sale(val region: String, val item: String, val units: Int, val price: Double)

fun main() {
    val sales = listOf(
        Sale("north", "pen", 10, 1.5),
        Sale("south", "pad", 4, 3.25),
        Sale("north", "ink", 2, 7.0),
        Sale("east", "pen", 7, 1.5),
        Sale("south", "pen", 1, 1.5),
    )
    val byRegion = sales.groupBy { it.region }
    for ((region, list) in byRegion) {
        val revenue = list.sumOf { it.units * it.price }
        println("$region: ${list.size} sales, revenue %.2f".format(revenue))
    }
    val unitsByItem = sales.groupingBy { it.item }.fold(0) { acc, s -> acc + s.units }
    println(unitsByItem)
    println(sales.associate { it.item to it.units }.toSortedMap())
    println(sales.filter { it.price < 5 }.map { it.item }.distinct())
    val running = sales.map { it.units }.runningFold(0) { acc, u -> acc + u }
    println(running)
    println(sales.map { it.units }.windowed(2) { (p, q) -> q - p })
    println(sales.map { it.units }.chunked(3) { it.sum() })
    val names = listOf("a", "b", "c")
    val pairs = names.zip(sales.map { it.units })
    println(pairs)
    println(pairs.unzip().second.maxOrNull())
    println(sales.partition { it.region == "north" }.first.size)
    println(sales.sortedWith(compareByDescending<Sale> { it.units }.thenBy { it.item }).map { it.units })
    println(sales.flatMap { listOf(it.region.first(), it.item.last()) }.joinToString(""))
    println(sales.minByOrNull { it.price }?.item)
    println(sales.all { it.units > 0 } to sales.none { it.region == "west" })
    println(sales.withIndex().filter { it.index % 2 == 0 }.map { it.value.region })
}
