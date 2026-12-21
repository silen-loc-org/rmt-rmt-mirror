// Sweep of row 15u20j1e: an extension receiver of an inner class of a generic class's type (`Outer<String>.In`):
// a plain extension, a generic extension over `Outer<T>.In`, a nullable receiver, and a receiver with a
// default-argument parameter.
class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }
}

fun Outer<String>.In.twice(): Int = get() * 2

fun <T> Outer<T>.In.first(x: T): T = x

fun Outer<String>.In?.orZero(): Int = this?.k ?: 0

fun Outer<String>.In.scaled(by: Int = 3): Int = k * by

fun main() {
    val o = Outer("a")
    println(o.In(3).twice())
    println(o.In(4).first("hello"))
    println(o.In(5).scaled())
    println(o.In(6).scaled(2))
    val n: Outer<String>.In? = null
    println(n.orZero())
    println(o.In(7).orZero())
}
