fun main() {
    val h: String? = run { null }
    println(h)
    val k = run<String?> { null }
    println(k)
    val w: String? = with("x") { null }
    println(w)
    val i: Int? = run { null }
    println(i)
}
