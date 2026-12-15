interface Holder<T> {
    val key: T
    var item: T
    val value: T
    fun setValue(v: T): T
    fun pick(a: T): T
}

class E : Holder<String> {
    override val key: String = "k"
    override var item: String = "i"
    override val value: String = "v"
    override fun setValue(v: String): String = v + "!"
    override fun pick(a: String): String = a + "?"
}

class F : Holder<String> {
    override fun pick(a: String): String = "p" + a
    override fun setValue(v: String): String = "s" + v
    override val key: String = "fk"
    override var item: String = "fi"
    override val value: String = "fv"
}

fun main() {
    val e = E()
    val f = F()
    val hs: List<Holder<String>> = listOf(e, f)
    for (h in hs) {
        println(h.key + " " + h.value + " " + h.item)
        println(h.setValue("x") + " " + h.pick("y"))
    }
    e.item = "changed"
    println(e.item)
}
