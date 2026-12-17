fun g(x: Any) {
    val f = x as (Double, Double) -> Double
    println(f(1.0, 2.0))
    val y = x as? (Double, Double) -> Double
    println(y == null)
    println(y!!(3.0, 4.0))
}

fun main() {
    g({ a: Double, b: Double -> a + b })
}
