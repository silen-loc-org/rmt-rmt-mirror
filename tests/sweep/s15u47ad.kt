fun main() {
    var t: String? = "q"
    t = t ?: "z"
    println(t)
    var s: String? = null
    s = s ?: "abc"
    println(s.length)
    var u: String? = "a"
    u = null
    u = u ?: "m"
    println(u)
    var v: String? = "v"
    v = v ?: "w"
    println(v.length)
}
