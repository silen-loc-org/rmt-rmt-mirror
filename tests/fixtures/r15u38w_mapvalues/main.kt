fun main() {
    val stock = mapOf("a" to 1, "b" to 2, "c" to 3)
    println(stock.mapValues { it.value.toDouble() / 2 })
    val m = stock.mapValues { it.value.toDouble() }
    println(m)
    val e = stock.entries.first()
    val d = e.value.toDouble()
    println(d)
}
