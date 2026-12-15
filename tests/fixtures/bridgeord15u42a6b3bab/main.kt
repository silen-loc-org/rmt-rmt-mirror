interface Holder<T> {
    val key: T
    val value: T
    fun setValue(v: T): T
}

class E : Holder<String> {
    override val key: String = "k"
    override val value: String = "v"
    override fun setValue(v: String): String = v
}

fun main() {
    val e = E()
    println(e.key)
    println(e.value)
    println(e.setValue("x"))
}
