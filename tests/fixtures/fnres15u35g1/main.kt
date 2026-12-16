fun g(m: Map<String, (Double, Double) -> Double>): Double = m["add"]!!(1.0, 2.0)

fun h(list: List<(Int) -> Int>): Int {
    return list[0](3)
}

fun k(m: Map<String, (Double, Double) -> Double>): Double {
    val r = m["add"]!!(1.0, 2.0)
    return r
}

fun v(m: MutableMap<String, (Int) -> Int>): Int = m.getValue("dbl")(4)

fun main() {
    val m: Map<String, (Double, Double) -> Double> = mapOf("add" to { a: Double, b: Double -> a + b })
    println(m["add"]!!(1.0, 2.0))
    val list: List<(Int) -> Int> = listOf({ x: Int -> x * 2 })
    println(list[0](3))
    val f = m["add"]
    println(f!!(1.0, 2.0))
    println(g(m))
    println(k(m))
    println(h(listOf({ x: Int -> x * 2 })))
    println(v(mutableMapOf("dbl" to { x: Int -> x * 2 })))
}
