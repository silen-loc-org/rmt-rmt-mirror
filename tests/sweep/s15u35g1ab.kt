fun main() {
    val m: Map<String, (Double, Double) -> Double> = mapOf("add" to { a: Double, b: Double -> a + b }, "mul" to { a: Double, b: Double -> a * b })
    val x: Any = m["add"]!!
    val y: Any = m["mul"]!!
    val z: (Double, Double) -> Double = m["add"]!!
    val list: List<(Int) -> Int> = listOf({ n: Int -> n + 1 }, { n: Int -> n * 3 })
    val w: Any = list[1]!!
    println(z(1.0, 2.0))
    println((x as (Double, Double) -> Double)(3.0, 4.0))
    println((y as (Double, Double) -> Double)(3.0, 4.0))
    println((w as (Int) -> Int)(5))
}
