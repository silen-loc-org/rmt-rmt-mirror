fun f(n: Int): Int {
    try {
        if (n > 0) return 1
        println("body")
    } finally {
        println("fin")
    }
    return 2
}

fun main() {
    println(f(1))
    println(f(0))
}
