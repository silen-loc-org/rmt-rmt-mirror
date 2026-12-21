fun stop(): Nothing = throw IllegalStateException("s")

class Box(val v: Int)

fun a1(c: Boolean): Int = if (c) stop() else 3

fun a2(c: Boolean): Int = if (c) 4 else stop()

fun a3(x: Int): Int = when (x) {
    1 -> 10
    else -> stop()
}

fun a4(c: Boolean): String = if (c) stop() else "x"

fun a5(c: Boolean): Int {
    val v = if (c) stop() else 6
    return v * 2
}

fun a6(c: Boolean): Int = if (c) { stop() } else 7

fun a7(c: Boolean, d: Boolean): Int = if (c) stop() else if (d) 8 else stop()

fun a8(c: Boolean): Box = if (c) stop() else Box(9)

fun a9(c: Boolean): Int {
    if (c) stop() else println("a9")
    return 10
}

fun a10(c: Boolean): Long = if (c) stop() else 11L

fun a11(c: Boolean): Int? = if (c) stop() else null

fun main() {
    println(a1(false))
    println(a2(true))
    println(a3(1))
    println(a4(false))
    println(a5(false))
    println(a6(false))
    println(a7(false, true))
    println(a8(false).v)
    println(a9(false))
    println(a10(false))
    println(a11(false))
}
