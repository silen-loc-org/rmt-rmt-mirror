fun k(x: Int): CharSequence = if (x > 0) {
    val y = x + 1
    when {
        y > 5 -> "a"
        else -> "b$y"
    }
} else "c"

fun m(x: Int): CharSequence = if (x > 0) "a$x" else if (x < -5) "b$x" else "c$x"

fun n(x: Int): CharSequence = when {
    x > 0 -> if (x > 3) "a$x" else "b$x"
    else -> "c$x"
}

fun p(x: Int): CharSequence {
    return if (x > 0) {
        if (x > 3) "a$x" else "b$x"
    } else "c"
}

fun f(xs: IntArray): String = xs.joinToString("") { x ->
    if (x > 0) {
        val y = x + 1
        when {
            y > 5 -> "a"
            else -> "b$y"
        }
    } else {
        "c$x"
    }
}

fun g(xs: IntArray): String = xs.joinToString("") { x ->
    when {
        x > 5 -> "a"
        else -> "b$x"
    }
}

fun main() {
    val xs = intArrayOf(1, 7, -1)
    println(f(xs) + g(xs))
    println(k(3).toString() + m(2) + n(4) + p(1))
}
