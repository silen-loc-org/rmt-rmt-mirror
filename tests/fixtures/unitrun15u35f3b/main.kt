fun v2(n: Int): Any? {
    val u = run {
        val a = n
        println(a)
    }
    return u
}

fun main() {
    println(v2(1))
}
