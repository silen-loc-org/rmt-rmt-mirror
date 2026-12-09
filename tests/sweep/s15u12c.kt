fun main() {
    var s: String? = null
    s = s ?: "abc"
    println(s.length)
    var t: String? = "q"
    t = t ?: "z"
    println(t)
    var n: Long? = null
    n = n ?: 7L
    println(n + 1)
    var y: Int? = null
    y = 4
    run { println(y!! + 1) }
}
