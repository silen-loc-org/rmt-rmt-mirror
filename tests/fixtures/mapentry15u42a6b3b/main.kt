class E : Map.Entry<String, Int> {
    override val key: String get() = "k"
    override val value: Int get() = 7
}

fun main() {
    val e = E()
    println(e.key)
    println(e.value)
}
