fun c1(p: Int): Int = when (val x = p > 1) {
    else -> 7
}


fun c4(p: Int): Int = when (val x = p > 1) {
    true -> 1
    else -> 2
}

fun c5(c: Boolean): Int = when (c) {
    true, false -> 1
}

fun main() {
    println(c1(2))
    println(c4(2))
    println(c5(true))
}
