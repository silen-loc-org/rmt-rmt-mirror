// Callable references to extensions on primitive receivers and to functions returning function types.
fun makeAdder(k: Int): (Int) -> Int = { it + k }

fun Int.times3(): Int = this * 3

fun Long.half(): Long = this / 2

fun applyTwice(f: (Int) -> Int, x: Int): Int = f(f(x))

fun main() {
    val r = ::makeAdder
    println(r(2)(3))
    val ref: (Int) -> Int = Int::times3
    println(ref(7))
    println(applyTwice(Int::times3, 2))
    val h: (Long) -> Long = Long::half
    println(h(9L))
    println(listOf(1, 2, 3).map(Int::times3))
}
