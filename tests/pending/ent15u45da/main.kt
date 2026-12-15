fun mk(k: String, v: Int): MutableMap.MutableEntry<String, Int> = object : MutableMap.MutableEntry<String, Int> {
    override val key: String = k
    override val value: Int = v
    override fun setValue(newValue: Int): Int = newValue
}
fun main() { val e = mk("a", 1); println(e.key); println(e.value) }
