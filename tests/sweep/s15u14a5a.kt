fun main() {
    val s: String? = null
    println(s?.length ?: -1)
    val t: String? = "abc"
    println(t?.length ?: -1)
    val u: String? = "héllo"
    println(u?.length ?: 0)
    val w: String? = null
    println(w?.length ?: "none")
}
