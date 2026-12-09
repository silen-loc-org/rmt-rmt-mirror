fun main() {
    var n: Int? = null
    n = 4
    if (n != null) println(n + 1)
    val l: Long? = 5L
    if (l != null) println(l + 1)
    val b: Boolean? = true
    if (b != null) println(!b)
    val k = n ?: 0
    println(k)
    println(n?.plus(1))
}
