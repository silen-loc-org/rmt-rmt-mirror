fun main() {
    val m: Map<String, (Double, Double) -> Double> = mapOf("add" to { a: Double, b: Double -> a + b })
    val x: Any = m["add"]!!
    val list: List<(Int) -> Int> = listOf({ n: Int -> n + 1 })
    val y: Any = list[0]!!
    val z: (Double, Double) -> Double = m["add"]!!
    println(x)
    println(y)
    println(z(1.0, 2.0))
}
