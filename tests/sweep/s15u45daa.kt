fun mk(k: String, v: Int): MutableMap.MutableEntry<String, Int> = object : MutableMap.MutableEntry<String, Int> {
    override val key: String = k
    override val value: Int = v
    override fun setValue(newValue: Int): Int = newValue
}

fun mkComputed(k: String): MutableMap.MutableEntry<String, Int> = object : MutableMap.MutableEntry<String, Int> {
    override val key: String get() = k + "!"
    override val value: Int get() = k.length
    override fun setValue(newValue: Int): Int = newValue
}

fun main() {
    val e = mk("a", 1)
    println(e.key)
    println(e.value)
    println(e.setValue(5))
    val c = mkComputed("bc")
    println(c.key)
    println(c.value)
    val m: MutableMap.MutableEntry<String, Int> = e
    println(m.value + 1)
}
