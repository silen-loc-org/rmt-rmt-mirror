class E(val k: String, val v: String) : Map.Entry<String, String> {
    override val key get() = k
    override val value get() = v
}

fun main() {
    val e = E("a", "b")
    println(e.key)
    println(e.value)
}
