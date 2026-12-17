// A primitive argument of a type parameter that the body passes on only as the receiver of its lambda, in `main` and
// in a lambda (row 15u21a5a): an `Int`, a local `Int`, a `Long`, a `Double`, a `String`, and a nested lambda's `Int`.
inline fun <T, R> withRecv(x: T, block: T.() -> R): R = x.block()

fun main() {
    val y = withRecv(3) { this + 1 }
    println(y)
    val a = 5
    val z = withRecv(a) { this * 2 }
    println(z)
    val l = withRecv(3L) { this + 1L }
    println(l)
    val d = withRecv(2.5) { this * 2.0 }
    println(d)
    val s = withRecv("abc") { length + 1 }
    println(s)
    val run = {
        val w = withRecv(3) { this + 1 }
        println(w)
        val q = withRecv(a) { this - 1 }
        println(q)
        val nested = {
            withRecv(7) { this * 10 }
        }
        println(nested())
    }
    run()
}
