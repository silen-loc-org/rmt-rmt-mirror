class E : Map.Entry<String, Int> {
    override val key: String get() = "k"
    override val value: Int get() = 7
}

class F(override val key: String) : Map.Entry<String, Int> {
    override val value: Int = 41
}

fun main() {
    val e = E()
    println(e.key)
    println(e.value + 1)
    val m: Map.Entry<String, Int> = e
    println(m.value * 2)
    val f = F("f")
    println(f.key + f.value)
    val g: Map.Entry<String, Int> = f
    println(g.value)
}
