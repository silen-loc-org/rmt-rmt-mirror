fun v1(n: Int): Any? {
    val u = run {
        for (i in 0..n) println(i)
    }
    return u
}

fun main() {
    println(v1(1))
}
