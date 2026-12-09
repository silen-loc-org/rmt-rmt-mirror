fun g(n: Int): Int {
    try {
        if (n > 0) return n * 2
        println("body")
    } finally {
        println("fin")
    }
    return 2
}

fun main() {
    println(g(1))
    println(g(0))
}
