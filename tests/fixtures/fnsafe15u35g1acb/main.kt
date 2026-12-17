class G(val x: Any) {
    val r: Any get() = x
}

open class O(val s: Any)

class H(val q: Any) {
    fun g(o: H, k: G, w: O) {
        val f = o.q as (Double, Double) -> Double
        println(f(1.0, 2.0))
        val y = o.q as? (Double, Double) -> Double
        println(y == null)
        val a = k.r as (Double, Double) -> Double
        println(a(1.0, 2.0))
        val b = k.r as? (Double, Double) -> Double
        println(b == null)
        val c = w.s as (Double, Double) -> Double
        println(c(1.0, 2.0))
        val d = w.s as? (Double, Double) -> Double
        println(d == null)
    }
}

fun main() {
    val lam: Any = { a: Double, b: Double -> a + b }
    H(lam).g(H(lam), G(lam), O(lam))
}
