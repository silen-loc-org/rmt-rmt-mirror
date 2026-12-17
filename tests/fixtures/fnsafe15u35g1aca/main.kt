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

val gp: Any = { a: Double, b: Double -> a + b }

fun mk(): Any = { a: Double, b: Double -> a + b }

fun gtop() {
    val f = gp as (Double, Double) -> Double
    println(f(1.0, 2.0))
    val y = gp as? (Double, Double) -> Double
    println(y == null)
}

fun h() {
    mk() as (Double, Double) -> Double
    val z = mk() as? (Double, Double) -> Double
    println(z == null)
}

fun main() {
    C({ a: Double, b: Double -> a + b }).g()
    D({ a: Double, b: Double -> a + b }).g()
    E({ a: Double, b: Double -> a + b }).g()
    gtop()
    h()
}
