// A primitive argument of a type parameter that the body passes on only as the receiver of its lambda, and returns
// unboxed: `x.block(); return x` (row 15u21a5aa). The call's value is a primitive local, so the box is not needed.
inline fun <T, R> both(x: T, block: T.() -> R): T { x.block(); return x }
inline fun <T, R> twice(x: T, block: T.() -> R): R { x.block(); return x.block() }

fun main() {
    val b = both(6) { this + 1 }
    println(b)
    val t = twice(9) { this + 1 }
    println(t)
    val l = both(6L) { this + 1L }
    println(l)
    val d = both(2.5) { this * 2.0 }
    println(d)
    val s = both("abc") { length + 1 }
    println(s)
    val run = {
        val w = both(3) { this + 1 }
        println(w)
    }
    run()
}
