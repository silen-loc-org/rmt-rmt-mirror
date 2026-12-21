// Sweep of row 15u20j1a: a parameter of an inner class of a generic class, in a member, a top-level function, an
// interface implemented by a class and a delegating class.
class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }

    fun take(x: In): Int = x.k + x.get()

    fun pair(a: In, b: In): Int = a.k * b.k
}

interface Taker {
    fun pick(x: Outer<String>.In): Int
}

class Impl : Taker {
    override fun pick(x: Outer<String>.In): Int = x.k * 2
}

class Wrap(t: Taker) : Taker by t

fun use(x: Outer<String>.In): Int = x.get() * 10

fun main() {
    val o = Outer("x")
    println(o.take(o.In(4)))
    println(o.pair(o.In(2), o.In(3)))
    println(use(o.In(6)))
    println(Impl().pick(o.In(5)))
    println(Wrap(Impl()).pick(o.In(7)))
}
