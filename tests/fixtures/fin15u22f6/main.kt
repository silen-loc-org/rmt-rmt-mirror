fun q(a: Int): Int {
    try {
        try {
            if (a > 1) throw RuntimeException("x")
            println("ok")
        } catch (e: RuntimeException) {
            return 5
        }
        return 6
    } finally {
        println("fin")
    }
}

fun main() {
    println(q(2))
    println(q(0))
}
