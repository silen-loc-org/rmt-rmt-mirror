class C(private val p: Any) {
    fun g() {
        val f = p as (Double, Double) -> Double
        println(f(1.0, 2.0))
        val y = p as? (Double, Double) -> Double
        println(y == null)
        println(y!!(3.0, 4.0))
    }
}

class D(val q: Any) {
    fun g() {
        val f = q as (Double, Double) -> Double
        println(f(1.0, 2.0))
        val y = q as? (Double, Double) -> Double
        println(y == null)
    }
}

class E(private val p: Any) {
    fun g() {
        val f = p as (Double, Double) -> Double
        println(f(1.0, 2.0))
        val y = this.p as? (Double, Double) -> Double
        println(y == null)
    }
}

class H(val q: Any) {
    fun g(o: H) {
        val f = o.q as (Double, Double) -> Double
        println(f(1.0, 2.0))
        val y = o.q as? (Double, Double) -> Double
        println(y == null)
    }
}

fun main() {
    val lam: Any = { a: Double, b: Double -> a + b }
    C(lam).g()
    D(lam).g()
    E(lam).g()
    H(lam).g(H(lam))
}
