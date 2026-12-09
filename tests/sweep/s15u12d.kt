fun main() {
    var s: String? = null
    if (s == null) s = "w"
    println(s.length)
    var z: Int? = 5
    z = null
    println(z ?: -1)
}
