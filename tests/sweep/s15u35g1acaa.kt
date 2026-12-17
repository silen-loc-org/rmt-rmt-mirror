class H(val q: Any)

fun f(o: H?) {
    o?.q as (Double, Double) -> Double
    val y = o?.q as? (Double, Double) -> Double
    println(y == null)
}

fun g(o: H?): Any? {
    val z = o?.q as? (Double, Double) -> Double
    return z
}

fun k(o: H?): Double? {
    o?.q as (Double, Double) -> Double
    val y = o?.q as? (Double, Double) -> Double
    return y?.invoke(2.0, 3.0)
}

fun main() {
    val lam: Any = { a: Double, b: Double -> a + b }
    f(H(lam))
    f(null)
    println(g(H(lam)) != null)
    println(g(null) == null)
    println(k(H(lam)))
    println(k(null))
}
