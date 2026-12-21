fun h(n: Int): Any? {
    val u: Any? = run {
        val a = n
        println(a)
    }
    return u
}

fun main() {
    println(h(1))
}
