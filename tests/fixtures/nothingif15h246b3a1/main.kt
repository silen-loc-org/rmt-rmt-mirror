fun stop(): Nothing = throw IllegalStateException("s")

fun q5(): Int = if (true) stop() else 3

fun r1(c: Boolean): Int = if (c) stop() else 3

fun r1b(c: Boolean): Int = if (c) 3 else stop()

fun r2(x: Int): Int = when (x) {
    1 -> 10
    else -> stop()
}

fun r3(c: Boolean): Int {
    val y = if (c) 1 else error("e")
    return y
}

fun r5(c: Boolean): String = if (c) stop() else "x"

fun r6(c: Boolean): Int {
    val a = if (c) stop() else 3
    return a
}

fun r7(x: Int?): Int = x ?: stop()

fun r8(c: Boolean): Int {
    if (c) stop() else println("n")
    return 1
}

fun t1(c: Boolean): Int = if (c) { stop() } else 3

fun t2(c: Boolean): Int = if (c) 3 else { stop() }

fun t3(c: Boolean, d: Boolean): Int = if (c) stop() else if (d) 4 else stop()

fun t4(c: Boolean): Long = if (c) stop() else 5L

fun t5(c: Boolean): Int? = if (c) stop() else null

fun main() {
    println(r1(false))
    println(r1b(true))
    println(r2(1))
    println(r3(true))
    println(r5(false))
    println(r6(false))
    println(r7(4))
    println(r8(false))
    println(t1(false))
    println(t2(true))
    println(t3(false, true))
    println(t4(false))
    println(t5(false))
}
