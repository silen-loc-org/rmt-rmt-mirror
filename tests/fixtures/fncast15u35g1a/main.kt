fun f1(f: (Double, Double) -> Double): Double = (f as ((Double, Double) -> Double))(1.0, 2.0)

fun f2(a: Any): Int = (a as (Int) -> Int)(3)

fun f3(n: Any?): Double? = (n as? ((Double, Double) -> Double))?.invoke(1.0, 2.0)

fun f4(a: Any): Boolean = a as? (Int) -> Int != null

fun f5(n: Any?): Double = (n as ((Double, Double) -> Double)?)?.invoke(1.0, 2.0) ?: 0.0

fun g1(a: Any): Double {
    val r = a as ((Double, Double) -> Double)
    return r.invoke(1.0, 2.0)
}

fun main() {
    val m: Map<String, (Double, Double) -> Double> = mapOf("add" to { a: Double, b: Double -> a + b })
    println((m["add"] as ((Double, Double) -> Double))(1.0, 2.0))
    val x: Any = anyOf(m)
    println((x as (Double, Double) -> Double)(3.0, 4.0))
    val y: Any = anyOf(m)
    val z = y as? (Double, Double) -> Double
    println(z != null)
    println(f1({ a: Double, b: Double -> a + b }))
    println(f2({ v: Int -> v + 1 }))
    println(f3(null))
    println(f4("x"))
    println(f5(null))
    println(g1({ a: Double, b: Double -> a * b }))
}
fun anyOf(m: Map<String, Any>): Any = m["add"]!!
