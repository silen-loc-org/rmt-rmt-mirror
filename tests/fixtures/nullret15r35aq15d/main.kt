fun f(): Int? {
    val x: Int? = 2
    if (x == null) { return 1 }
    return x + 1
}

fun g(x: Int?): Int {
    if (x == null) { return 1 }
    return x + 1
}

fun main() {
    println(f())
    println(g(null))
}
