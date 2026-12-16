fun g(m: Map<String, (Double, Double) -> Double>): Double = m["add"]!!(1.0, 2.0)

fun h(list: List<(Int) -> Int>): Int {
    return list[0](3)
}

fun v(m: MutableMap<String, (Int) -> Int>): Int = m.getValue("dbl")(4)

fun main() {
    val m: Map<String, (Double, Double) -> Double> = mapOf("add" to { a: Double, b: Double -> a + b })
    println(g(m))
    println(h(listOf({ x: Int -> x * 2 })))
    println(v(mutableMapOf("dbl" to { x: Int -> x * 2 })))
    val f = m["add"]
    println(f!!(1.0, 2.0))
    val n: Map<String, (Int) -> Int> = mapOf("d" to { x: Int -> x * 2 })
    println(n["d"]!!(m["add"]!!(1.0, 2.0).toInt()))
}
