fun pick(m: Map<String, Any>): Any = m["add"]!!

fun twice(a: Any): Int = (a as (Int) -> Int)(3)

fun maybe(n: Any?): Double? = (n as? ((Double, Double) -> Double))?.invoke(1.0, 2.0)

fun main() {
    val m: Map<String, (Double, Double) -> Double> = mapOf("add" to { a: Double, b: Double -> a + b })
    println((m["add"] as ((Double, Double) -> Double))(1.0, 2.0))
    val x: Any = pick(m)
    println((x as (Double, Double) -> Double)(3.0, 4.0))
    val y: Any = pick(m)
    val z = y as? (Double, Double) -> Double
    println(z != null)
    println(twice({ v: Int -> v + 1 }))
    println(maybe(null))
    println(maybe({ a: Double, b: Double -> a * b }))
    println(maybe("text"))
}
