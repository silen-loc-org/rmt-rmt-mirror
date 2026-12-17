// A primitive argument of a type parameter that the body passes on as the receiver of its lambda and returns unboxed
// (`x.block(); return x`, row 15u21a5aa), in `main` and in a lambda: an `Int`, a `Long`, a `Double`, a `String`, and a
// body that calls the lambda twice.
inline fun <T, R> both(x: T, block: T.() -> R): T { x.block(); return x }
inline fun <T, R> twice(x: T, block: T.() -> R): R { x.block(); return x.block() }

fun main() {
    val b = both(6) { this + 1 }
    println(b)
    val a = 5
    val c = both(a) { this * 2 }
    println(c)
    val l = both(6L) { this + 1L }
    println(l)
    val d = both(2.5) { this * 2.0 }
    println(d)
    val s = both("abc") { length + 1 }
    println(s)
    val t = twice(9) { this + 1 }
    println(t)
    val run = {
        val w = both(3) { this + 1 }
        println(w)
        val q = twice(a) { this - 1 }
        println(q)
    }
    run()
}
