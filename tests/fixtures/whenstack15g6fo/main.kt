package p

fun f(xs: List<String>): String = xs.run {
    when (size) {
        0 -> "a"
        1 -> "b"
        else -> joinToString()
    }
}

fun g(xs: List<String>): String = when (xs.size) {
    0 -> "a"
    1 -> "b"
    else -> xs.joinToString()
}
