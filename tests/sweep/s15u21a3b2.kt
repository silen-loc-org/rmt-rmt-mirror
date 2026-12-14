@JvmInline
value class Id(val raw: Int)

class Registry {
    val byType = LinkedHashMap<String, MutableList<Any>>()

    inline fun <reified T : Any> register(x: T) {
        val key = T::class.simpleName ?: "anon"
        byType.getOrPut(key) { ArrayList() }.add(x)
    }

    fun summary(): Map<String, Int> = byType.mapValues { it.value.size }
}

fun main() {
    val reg = Registry()
    reg.register(Id(10))
    reg.register(Id(11))
    println(reg.summary())
    println(reg.byType["Id"])
}
