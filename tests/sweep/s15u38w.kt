// A conversion of an erased Int read from a Map.Entry (`e.value.toDouble()`), in a lambda and in a plain val.
fun main() {
    val stock = mapOf("bolt" to 40, "nut" to 25, "gear" to 3)
    println(stock.mapValues { it.value.toDouble() / 4 }.toSortedMap())
    val first = stock.entries.first()
    val d = first.value.toDouble()
    println(d * 1.5)
    println(stock.mapValues { it.value.toLong() * 3 }.values.sorted())
}
